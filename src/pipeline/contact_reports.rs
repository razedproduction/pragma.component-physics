use super::PhysicsWorld;
use crate::alloc_prelude::*;
use crate::dynamics::RigidBodyHandle;
use crate::geometry::{ColliderHandle, ColliderMaterial, ContactPair};
use crate::math::{Real, Vector};
use core::ops::Range;

/// Lifetime of a collider pair with active solver contacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactPhase {
    /// First observation of this pair.
    Begin,
    /// The pair also had contacts at the preceding tick.
    Persist,
    /// The pair lost its last contact or an endpoint was removed.
    End,
}

/// One side of a contact, retained even if the collider goes away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactSide {
    /// Full handle, including the generation.
    pub collider: ColliderHandle,
    /// Parent body or multibody link, if attached.
    pub body: Option<RigidBodyHandle>,
    /// Collider coefficients before pair combination.
    pub material: ColliderMaterial,
}

/// One active solver contact, oriented toward the requested collider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint {
    /// World-space solver anchor on the requested side.
    pub point: Vector,
    /// Matching world-space anchor on the other side.
    pub other_point: Vector,
    /// World-space unit normal pointing from the other side toward this side.
    pub normal: Vector,
    /// Normal impulse magnitude from the completed solve, in N·s.
    /// Absent when the solver skipped the manifold, e.g. during sleep.
    pub solved_impulse: Option<Real>,
}

impl ContactPoint {
    fn oriented(self, reverse: bool) -> Self {
        if reverse {
            Self {
                point: self.other_point,
                other_point: self.point,
                normal: -self.normal,
                ..self
            }
        } else {
            self
        }
    }
}

/// A pair seen from one collider or link after a completed step.
#[derive(Clone, Copy, Debug)]
pub struct ContactReport<'a> {
    /// Host tick of the completed step.
    pub tick: u64,
    /// Transition since the previous capture.
    pub phase: ContactPhase,
    /// Side selected by the query.
    pub side: ContactSide,
    /// Opposing side.
    pub other: ContactSide,
    /// Sum of normal impulse magnitudes at tick minus one, if solved then.
    /// Point indices have no identity across steps.
    pub previous_normal_impulse: Option<Real>,
    points: &'a [ContactPoint],
    reverse: bool,
}

impl ContactReport<'_> {
    /// Active points in solver order. An end report has no points.
    pub fn points(&self) -> impl ExactSizeIterator<Item = ContactPoint> + '_ {
        self.points.iter().map(|p| p.oriented(self.reverse))
    }
}

#[derive(Debug)]
struct Pair {
    sides: [ContactSide; 2],
    phase: ContactPhase,
    points: Range<usize>,
    impulse: Option<Real>,
    previous: Option<Real>,
}

impl Pair {
    fn key(&self) -> impl Ord + use<> {
        (
            self.sides.map(|s| s.collider.into_raw_parts()),
            self.sides
                .map(|s| s.body.map(RigidBodyHandle::into_raw_parts)),
        )
    }

    fn collect(
        world: &PhysicsWorld,
        pair: &ContactPair,
        points: &mut Vec<ContactPoint>,
    ) -> Option<Self> {
        let side = |handle| {
            let collider = world.colliders.get(handle)?;
            Some(ContactSide {
                collider: handle,
                body: collider.parent(),
                material: *collider.material(),
            })
        };
        let a = side(pair.collider1)?;
        let b = side(pair.collider2)?;
        let reverse = a.collider.into_raw_parts() > b.collider.into_raw_parts();
        let start = points.len();
        let mut impulse = None;
        for manifold in pair.solver_manifolds() {
            let data = &manifold.data;
            for contact in &data.solver_contacts {
                let (point, other_point) = data.solver_contact_world_points(contact, &world.bodies);
                // A zero-length step updates the graph but skips writeback.
                let [index] = contact.contact_indices();
                let solved_impulse =
                    if world.integration_parameters.dt > 0.0 && data.graph_pos.is_some() {
                        manifold.points.get(index as usize).map(|p| p.data.impulse)
                    } else {
                        None
                    };
                if let Some(value) = solved_impulse {
                    *impulse.get_or_insert(0.0) += value;
                }
                points.push(
                    ContactPoint {
                        point,
                        other_point,
                        normal: -data.normal,
                        solved_impulse,
                    }
                    .oriented(reverse),
                );
            }
        }
        (start != points.len()).then_some(Self {
            sides: if reverse { [b, a] } else { [a, b] },
            phase: ContactPhase::Begin,
            points: start..points.len(),
            impulse,
            previous: None,
        })
    }
}

/// A gap or duplicate would make contact phases and previous impulses ambiguous.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
#[error("contact tick {received} does not follow {last}")]
pub struct ContactTickError {
    /// Tick of the last successful capture.
    pub last: u64,
    /// Tick supplied by the host.
    pub received: u64,
}

/// Reusable contact history for one world. Start a fresh history after a rewind.
///
/// Capture once immediately after each [`PhysicsWorld::step`], before editing the world.
/// This reads the final CCD substep's solver contacts at the completed poses.
/// Predictive points count. Sensor intersections and soft contact candidates do not.
/// The history lives outside the simulation and its snapshots.
#[derive(Default, Debug)]
pub struct ContactReports {
    tick: Option<u64>,
    points: Vec<ContactPoint>,
    pairs: Vec<Pair>,
    scratch: Vec<Pair>,
}

impl ContactReports {
    /// Record one completed tick. The first tick is arbitrary. A nonconsecutive
    /// tick leaves the last successful reports intact.
    pub fn capture(&mut self, world: &PhysicsWorld, tick: u64) -> Result<(), ContactTickError> {
        if let Some(last) = self.tick {
            if last.checked_add(1) != Some(tick) {
                return Err(ContactTickError {
                    last,
                    received: tick,
                });
            }
        }
        self.tick = Some(tick);
        self.points.clear();
        self.scratch.clear();
        for pair in world.contact_pairs() {
            if let Some(current) = Pair::collect(world, pair, &mut self.points) {
                self.scratch.push(current);
            }
        }
        self.scratch.sort_unstable_by_key(Pair::key);
        let active = self.scratch.len();
        for old in self
            .pairs
            .drain(..)
            .filter(|p| p.phase != ContactPhase::End)
        {
            let current = self.scratch.get_mut(..active).and_then(|pairs| {
                let index = pairs.binary_search_by_key(&old.key(), Pair::key).ok()?;
                pairs.get_mut(index)
            });
            if let Some(current) = current {
                current.phase = ContactPhase::Persist;
                current.previous = old.impulse;
            } else {
                self.scratch.push(Pair {
                    phase: ContactPhase::End,
                    previous: old.impulse,
                    impulse: None,
                    points: 0..0,
                    sides: old.sides,
                });
            }
        }
        if active != self.scratch.len() {
            self.scratch.sort_unstable_by_key(Pair::key);
        }
        core::mem::swap(&mut self.pairs, &mut self.scratch);
        Ok(())
    }

    /// Reports for this exact collider generation, including a final end on removal.
    pub fn for_collider(
        &self,
        collider: ColliderHandle,
    ) -> impl Iterator<Item = ContactReport<'_>> {
        self.select(move |s| s.collider == collider)
    }

    /// Reports for all colliders attached to a link or body. Pass the link's
    /// [`rigid_body_handle`](crate::dynamics::MultibodyLink::rigid_body_handle).
    pub fn for_body(&self, body: RigidBodyHandle) -> impl Iterator<Item = ContactReport<'_>> {
        self.select(move |s| s.body == Some(body))
    }

    fn select(
        &self,
        matches: impl Fn(ContactSide) -> bool,
    ) -> impl Iterator<Item = ContactReport<'_>> {
        self.pairs.iter().filter_map(move |pair| {
            let [a, b] = pair.sides;
            let (side, other, reverse) = if matches(a) {
                (a, b, false)
            } else if matches(b) {
                (b, a, true)
            } else {
                return None;
            };
            Some(ContactReport {
                tick: self.tick?,
                phase: pair.phase,
                side,
                other,
                previous_normal_impulse: pair.previous,
                points: self.points.get(pair.points.clone())?,
                reverse,
            })
        })
    }
}
