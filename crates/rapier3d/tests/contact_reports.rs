//! Contact history at the host boundary.
use rapier3d::prelude::*;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn support(world: &mut PhysicsWorld, x: f32) -> ColliderHandle {
    world.insert_collider(
        ColliderBuilder::cuboid(0.7, 0.1, 0.7)
            .translation(Vector::new(x, -0.1, 0.0))
            .friction(0.8),
        None,
    )
}

fn link_trace(_workers: usize) -> TestResult<Vec<u32>> {
    let mut world = PhysicsWorld::new();
    #[cfg(feature = "parallel")]
    world.configure_thread_pool(_workers)?;
    let base = world.insert_body(RigidBodyBuilder::fixed());
    let left_floor = support(&mut world, -1.0);
    let mut add_link = |x| -> TestResult<_> {
        let center = Vector::new(x, 0.25, 0.0);
        let (body, collider) = world.insert(
            RigidBodyBuilder::dynamic().translation(center),
            ColliderBuilder::ball(0.25).mass(1.0).friction(0.3),
        );
        let joint = world
            .insert_multibody_joint(
                base,
                body,
                PrismaticJointBuilder::new(Vector::Y).local_anchor1(center),
            )
            .ok_or("missing joint")?;
        Ok((joint, collider))
    };
    let (left, toe) = add_link(-1.0)?;
    let (right, heel) = add_link(1.0)?;
    let right_floor = support(&mut world, 1.0);
    let mut reports = ContactReports::default();
    let mut trace = Vec::new();
    let mut previous = [None, None];
    for tick in 0..8 {
        if tick == 3 || tick == 5 {
            let y = if tick == 3 { -1.0 } else { -0.1 };
            world
                .colliders
                .get_mut(left_floor)
                .ok_or("missing support")?
                .set_translation(Vector::new(-1.0, y, 0.0));
        }
        world.step();
        reports.capture(&world, tick)?;
        let (mb, l) = world.multibody_joints.get(left).ok_or("left joint")?;
        let (other, r) = world.multibody_joints.get(right).ok_or("right joint")?;
        assert!(std::ptr::eq(mb, other));
        for ((index, collider, floor, x), last) in
            [(l, toe, left_floor, -1.0), (r, heel, right_floor, 1.0)]
                .into_iter()
                .zip(&mut previous)
        {
            let body = mb.link(index).ok_or("missing link")?.rigid_body_handle();
            let mut rows = reports.for_body(body);
            if floor == left_floor && tick == 4 {
                assert!(rows.next().is_none());
                continue;
            }
            let row = rows.next().ok_or("missing contact")?;
            assert!(rows.next().is_none());
            assert_eq!(row.tick, tick);
            assert_eq!(row.side.collider, collider);
            assert_eq!(row.side.material.friction, 0.3);
            assert_eq!(row.other.collider, floor);
            assert_eq!(row.other.body, None);
            assert_eq!(row.other.material.friction, 0.8);
            assert_eq!(row.previous_normal_impulse, *last);
            let opposite = reports.for_collider(floor).next().ok_or("floor")?;
            assert_eq!(opposite.side, row.other);
            assert_eq!(opposite.other, row.side);
            assert_eq!(opposite.phase, row.phase);
            if floor == left_floor && tick == 3 {
                assert_eq!(row.phase, ContactPhase::End);
                assert_eq!(row.points().len(), 0);
                *last = None;
                continue;
            }
            let begin = tick == 0 || (floor == left_floor && tick == 5);
            assert_eq!(
                row.phase,
                if begin {
                    ContactPhase::Begin
                } else {
                    ContactPhase::Persist
                }
            );
            assert_eq!(row.points().len(), 1);
            let p = row.points().next().ok_or("point")?;
            let q = opposite.points().next().ok_or("opposite point")?;
            assert_eq!(p.normal, Vector::Y);
            assert_eq!(q.normal, -p.normal);
            assert_eq!(p.point, q.other_point);
            assert_eq!(p.other_point, q.point);
            assert!((p.other_point - Vector::X * x).length() < 1e-5);
            let center = world.bodies.get(body).ok_or("body")?.center_of_mass();
            assert!((p.point - (center - Vector::Y * 0.25)).length() < 1e-5);
            assert_eq!(p.solved_impulse, q.solved_impulse);
            let solved = p.solved_impulse.ok_or("unsolved link")?;
            assert!(solved > 0.0);
            *last = Some(solved);
            trace.extend(p.point.to_array().map(f32::to_bits));
            trace.extend(p.other_point.to_array().map(f32::to_bits));
            trace.extend(p.normal.to_array().map(f32::to_bits));
            trace.push(solved.to_bits());
        }
    }
    Ok(trace)
}

#[test]
fn links_gain_and_lose_support_independently() -> TestResult {
    assert_eq!(link_trace(1)?, link_trace(4)?);
    Ok(())
}

#[test]
fn reused_slots_do_not_inherit_contacts() -> TestResult {
    let mut world = PhysicsWorld::new();
    let floor = support(&mut world, 0.0);
    let insert = |world: &mut PhysicsWorld, friction| {
        world.insert(
            RigidBodyBuilder::dynamic().translation(Vector::Y * 0.25),
            ColliderBuilder::ball(0.25).friction(friction),
        )
    };
    let (old_body, old) = insert(&mut world, 0.2);
    let mut reports = ContactReports::default();
    world.step();
    reports.capture(&world, 17)?;
    world.remove_body(old_body).ok_or("remove")?;
    let (body, new) = insert(&mut world, 0.9);
    assert_eq!(old_body.into_raw_parts().0, body.into_raw_parts().0);
    assert_eq!(old.into_raw_parts().0, new.into_raw_parts().0);
    assert_ne!(old, new);
    assert_ne!(old_body, body);
    world.step();
    for invalid in [17, 19] {
        assert!(reports.capture(&world, invalid).is_err());
        assert_eq!(
            reports
                .for_body(old_body)
                .next()
                .ok_or("lost history")?
                .tick,
            17
        );
    }
    reports.capture(&world, 18)?;
    let ended = reports.for_body(old_body).next().ok_or("missing end")?;
    assert_eq!(ended.phase, ContactPhase::End);
    assert_eq!(ended.side.material.friction, 0.2);
    assert_eq!(ended.points().len(), 0);
    let started = reports.for_body(body).next().ok_or("missing begin")?;
    assert_eq!(started.phase, ContactPhase::Begin);
    assert_eq!(started.side.material.friction, 0.9);
    assert_eq!(started.previous_normal_impulse, None);
    assert!(
        reports
            .for_collider(floor)
            .map(|p| p.other.collider)
            .eq([old, new])
    );
    world.step();
    reports.capture(&world, 19)?;
    assert_eq!(reports.for_collider(old).count(), 0);
    assert_eq!(reports.for_body(old_body).count(), 0);
    Ok(())
}

#[test]
fn sleeping_contacts_keep_geometry_without_replaying_impulses() -> TestResult {
    let mut world = PhysicsWorld::new();
    support(&mut world, 0.0);
    let (body, _) = world.insert(
        RigidBodyBuilder::dynamic().translation(Vector::Y * 0.25),
        ColliderBuilder::ball(0.25),
    );
    let mut reports = ContactReports::default();
    for tick in 0..180 {
        world.step();
        reports.capture(&world, tick)?;
    }
    assert!(world.bodies.get(body).ok_or("body")?.is_sleeping());
    let row = reports.for_body(body).next().ok_or("missing contact")?;
    assert_eq!(row.phase, ContactPhase::Persist);
    assert_eq!(row.previous_normal_impulse, None);
    assert_eq!(row.points().next().ok_or("point")?.solved_impulse, None);
    Ok(())
}

#[test]
fn previous_impulse_sums_only_solved_points() -> TestResult {
    let mut world = PhysicsWorld::new();
    let floor = support(&mut world, 0.0);
    let (body, block) = world.insert(
        RigidBodyBuilder::dynamic().translation(Vector::Y * 0.25),
        ColliderBuilder::cuboid(0.25, 0.25, 0.25).mass(1.0),
    );
    let sensor = world.insert_collider(ColliderBuilder::ball(1.0).sensor(true), None);
    let mut reports = ContactReports::default();
    world.step();
    reports.capture(&world, 0)?;
    assert_eq!(reports.for_collider(sensor).count(), 0);
    let row = reports.for_body(body).next().ok_or("block")?;
    assert_eq!(row.points().len(), 4);
    let total = row
        .points()
        .map(|p| p.solved_impulse)
        .sum::<Option<f32>>()
        .ok_or("unsolved")?;
    assert!(total > 0.0);
    assert!(
        (world
            .contact_pair(floor, block)
            .ok_or("pair")?
            .total_impulse_magnitude()
            - total)
            .abs()
            < 1e-5
    );

    let dt = world.integration_parameters.dt;
    world.integration_parameters.dt = 0.0;
    world.step();
    reports.capture(&world, 1)?;
    let paused = reports.for_collider(block).next().ok_or("paused")?;
    assert_eq!(paused.previous_normal_impulse, Some(total));
    assert!(paused.points().all(|p| p.solved_impulse.is_none()));

    world.integration_parameters.dt = dt;
    world
        .colliders
        .get_mut(block)
        .ok_or("block")?
        .set_solver_groups(InteractionGroups::none());
    world.step();
    reports.capture(&world, 2)?;
    let filtered = reports.for_body(body).next().ok_or("filtered")?;
    assert_eq!(filtered.phase, ContactPhase::Persist);
    assert_eq!(filtered.previous_normal_impulse, None);
    assert!(filtered.points().all(|p| p.solved_impulse.is_none()));
    Ok(())
}

#[test]
fn moving_a_collider_to_another_body_ends_the_old_report() -> TestResult {
    let mut world = PhysicsWorld::new();
    support(&mut world, 0.0);
    let at_rest = || RigidBodyBuilder::dynamic().translation(Vector::Y * 0.25);
    let (old, collider) = world.insert(at_rest(), ColliderBuilder::ball(0.25));
    let mut reports = ContactReports::default();
    world.step();
    reports.capture(&world, 8)?;
    let new = world.insert_body(at_rest());
    world
        .colliders
        .set_parent(collider, Some(new), &mut world.bodies);
    world.step();
    reports.capture(&world, 9)?;
    assert_eq!(reports.for_collider(collider).count(), 2);
    let end = reports.for_body(old).next().ok_or("lost old parent")?;
    let begin = reports.for_body(new).next().ok_or("lost new parent")?;
    assert_eq!(end.phase, ContactPhase::End);
    assert_eq!(begin.phase, ContactPhase::Begin);
    assert_eq!(end.side.collider, begin.side.collider);
    assert!(end.previous_normal_impulse.is_some());
    assert_eq!(begin.previous_normal_impulse, None);
    Ok(())
}
