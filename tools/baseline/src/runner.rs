use criterion::{Criterion, SamplingMode};
use engine::{control::KinematicCharacterController, parry::shape::Ball, prelude::*};
use std::time::{Duration, Instant};

const TICKS: u32 = 48;
const CASES: [&str; 8] = [
    "stack",
    "pyramid",
    "chain",
    "ragdoll",
    "pile",
    "ccd",
    "soft",
    "controller",
];

struct Scene {
    world: PhysicsWorld,
    walkers: Vec<(Vector, bool)>,
}

fn link(world: &mut PhysicsWorld, parent: RigidBodyHandle, offset: Vector) -> RigidBodyHandle {
    let center = world
        .bodies
        .get(parent)
        .map_or(Vector::ZERO, |b| b.translation())
        + offset;
    let (child, _) = world.insert(
        RigidBodyBuilder::dynamic().translation(center),
        block(0.18, 0.24),
    );
    world.insert_impulse_joint(
        parent,
        child,
        hinge()
            .local_anchor1(offset * 0.5)
            .local_anchor2(offset * -0.5)
            .contacts_enabled(false),
    );
    child
}

impl Scene {
    fn new(case: &str, loaded: bool) -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = 1.0 / 60.0;
        world.physics_pipeline.counters.enable();
        world.insert(
            RigidBodyBuilder::fixed().translation(xy(0.0, -0.1)),
            block(128.0, 0.1),
        );
        let mut walkers = Vec::new();
        let copies = if loaded { 16 } else { 1 };
        let side = if loaded { 20 } else { 4 };
        let mut seed = 0x50485953_u32;
        for i in 0..copies {
            let x = i as Real * 4.0;
            let body = |dx, y| RigidBodyBuilder::dynamic().translation(xy(x + dx, y));
            match case {
                "stack" => {
                    for j in 0..8 {
                        world.insert(body(0.0, 0.25 + 0.5 * j as Real), block(0.25, 0.25));
                    }
                }
                "chain" => {
                    let mut parent =
                        world.insert_body(RigidBodyBuilder::fixed().translation(xy(x, 6.0)));
                    for _ in 0..10 {
                        parent = link(&mut world, parent, xy(0.14, -0.54));
                    }
                }
                "ragdoll" => {
                    let (torso, _) = world.insert(body(0.0, 1.65), block(0.22, 0.4));
                    link(&mut world, torso, xy(0.0, 0.68));
                    for sign in [-1.0, 1.0] {
                        for offset in [xy(0.52 * sign, 0.18), xy(0.22 * sign, -0.68)] {
                            let upper = link(&mut world, torso, offset);
                            link(&mut world, upper, xy(0.08 * sign, -0.54));
                        }
                    }
                }
                "soft" => {
                    world.insert_soft_body(SoftBodyBuilder::rope(xy(x, 1.0), xy(x + 3.0, 0.4), 24));
                }
                "controller" => {
                    world.insert(
                        RigidBodyBuilder::fixed().translation(xy(x + 1.0, 0.35)),
                        block(0.2, 0.35),
                    );
                    walkers.push((xy(x, 0.35), false));
                }
                "ccd" => {
                    for j in 0..6 {
                        world.insert(
                            body(j as Real * 0.4, 1.0 + j as Real * 3.0)
                                .ccd_enabled(true)
                                .linvel(xy(0.0, -180.0)),
                            ColliderBuilder::ball(0.06),
                        );
                    }
                }
                _ => {}
            }
        }
        for row in 0..side {
            let width = match case {
                "pyramid" => side - row,
                "pile" => side,
                _ => 0,
            };
            for col in 0..width {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed >> 24) as Real / 8192.0;
                let x = (col as Real - width as Real * 0.5) * 0.5;
                let y = 0.25 + row as Real * 0.5;
                let (p, shape) = if case == "pile" {
                    (xy(x + noise, y), ColliderBuilder::ball(0.255))
                } else {
                    (xy(x, y), block(0.25, 0.25))
                };
                world.insert(RigidBodyBuilder::dynamic().translation(p), shape);
            }
        }
        Self { world, walkers }
    }

    fn tick(&mut self) -> [Duration; 6] {
        let start = Instant::now();
        let w = &mut self.world;
        w.step();
        for (p, grounded) in &mut self.walkers {
            let movement = KinematicCharacterController::default().move_shape(
                w.integration_parameters.dt,
                &w.query_pipeline(),
                &Ball::new(0.3),
                &Pose::from_translation(*p),
                xy(0.025, -0.03),
                |_| {},
            );
            *p += movement.translation;
            *grounded = movement.grounded;
        }
        let query = Instant::now();
        for i in 0..32 {
            let ray = Ray::new(xy(i as Real * 0.25 - 4.0, 20.0), -Vector::Y);
            std::hint::black_box(w.cast_ray(&ray, 32.0, true, QueryFilter::default()));
        }
        let rays = query.elapsed();
        let c = &w.physics_pipeline.counters;
        [
            start.elapsed(),
            c.cd.broad_phase_time.time() + c.cd.final_broad_phase_time.time(),
            c.cd.narrow_phase_time.time(),
            c.stages.solver_time.time(),
            c.ccd.toi_computation_time.time(),
            rays,
        ]
    }

    fn hash(&self) -> u64 {
        let w = &self.world;
        let mut hash = StateHash(0xcbf29ce484222325);
        for (id, body) in w.bodies.iter() {
            hash.handle(id.into_raw_parts());
            let (rotation, angular) = rotation_parts(body);
            hash.reals(&rotation);
            hash.reals(&body.translation().to_array());
            // Preserve the original 32-byte Pose3 wire layout without reading padding.
            if DIM == 3 && size_of::<Real>() == 4 {
                hash.bytes(&0u32.to_le_bytes());
            }
            hash.reals(&body.linvel().to_array());
            hash.reals(&angular);
            hash.bytes(&[u8::from(body.is_sleeping())]);
        }
        for (id, joint) in w.impulse_joints.iter() {
            hash.handle(id.into_raw_parts());
            hash.reals(joint.impulses.as_ref());
        }
        for (id, soft) in w.soft_bodies.iter() {
            hash.handle(id.into_raw_parts());
            for p in soft.particles() {
                hash.reals(&p.position().to_array());
                hash.reals(&p.velocity().to_array());
            }
        }
        hash.bytes(&(self.walkers.len() as u64).to_le_bytes());
        for (p, grounded) in &self.walkers {
            hash.reals(&p.to_array());
            hash.bytes(&[u8::from(*grounded)]);
        }
        hash.0
    }
}

struct StateHash(u64);

impl StateHash {
    fn bytes(&mut self, data: &[u8]) {
        for &byte in data {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }

    fn handle(&mut self, (index, generation): (u32, u32)) {
        self.bytes(&index.to_le_bytes());
        self.bytes(&generation.to_le_bytes());
    }

    fn reals(&mut self, data: &[Real]) {
        for value in data {
            self.bytes(&value.to_le_bytes());
        }
    }
}

fn benchmark(c: &mut Criterion, name: &str, case: &str, loaded: bool) {
    // Collect all stages from the same Criterion iterations, including short-lived CCD.
    let mut samples = std::collections::VecDeque::new();
    let mut group = c.benchmark_group(format!(
        "{}-{}",
        env!("CARGO_BIN_NAME"),
        rayon::current_num_threads()
    ));
    group.sampling_mode(SamplingMode::Flat);
    group.bench_function(name, |b| {
        b.iter_custom(|iters| {
            let mut total = [Duration::ZERO; 6];
            for _ in 0..iters {
                let mut scene = Scene::new(case, loaded);
                for _ in 0..TICKS {
                    for (sum, elapsed) in total.iter_mut().zip(scene.tick()) {
                        *sum += elapsed;
                    }
                }
            }
            if samples.len() == 10 {
                samples.pop_front();
            }
            samples.push_back((iters, total));
            let [wall, ..] = total;
            wall
        });
    });
    group.finish();
    for (iters, sample) in samples {
        print!("sample {name} {iters}");
        for time in sample {
            print!(" {}", time.as_nanos());
        }
        println!();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or("expected replay or bench")?;
    let workers: usize = args.next().ok_or("missing worker count")?.parse()?;
    if !(1..=256).contains(&workers) {
        return Err("invalid worker count".into());
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build_global()?;
    let mut criterion = Criterion::default()
        .without_plots()
        .nresamples(10000)
        .sample_size(10)
        .warm_up_time(Duration::from_millis(100))
        .measurement_time(Duration::from_millis(300));
    for case in CASES {
        for (size, loaded) in [("ci", false), ("load", true)] {
            let name = format!("{case}-{size}");
            match mode.as_str() {
                "replay" => {
                    let mut scene = Scene::new(case, loaded);
                    let mut exercised = false;
                    print!("{name}");
                    for _ in 0..TICKS {
                        scene.tick();
                        let w = &scene.world;
                        exercised |= match case {
                            "controller" => scene.walkers.iter().any(|(_, grounded)| *grounded),
                            "soft" => w
                                .soft_bodies()
                                .any(|(_, s)| s.particles().iter().any(|p| p.velocity().y != 0.0)),
                            "chain" | "ragdoll" => !w.impulse_joints.is_empty(),
                            "ccd" => w.physics_pipeline.counters.ccd.num_substeps > 0,
                            _ => w
                                .narrow_phase
                                .contact_pairs()
                                .any(|p| p.has_any_active_contact()),
                        };
                        if !scene.world.quarantine().is_empty() {
                            return Err(format!("quarantine in {name}").into());
                        }
                        print!(" {:016x}", scene.hash());
                    }
                    if !exercised {
                        return Err(format!("inactive workload in {name}").into());
                    }
                    println!();
                }
                "bench" => benchmark(&mut criterion, &name, case, loaded),
                _ => return Err("expected replay or bench".into()),
            }
        }
    }
    Ok(())
}
