# Physis roadmap

The principle, as in pragma.core and pragma.component-ecs: **measure first, then a vertical slice,
then breadth.** Nothing changes in the engine before the baseline (M0) can prove that it did not
change results, and every later milestone is checked against it.

Legend: ✅ done · 🚧 in progress · 📋 planned

Versions are lockstep for the whole workspace (DECISIONS #4). Vehicles and active characters are
separate plugins with their own repositories and roadmaps (DECISIONS #51); this roadmap carries the
physics services they ask for (PS-*, [plugin-services.md](plugin-services.md) §4), placed in the
milestones below.

| Milestone | Version | Essence | Status |
|---|---|---|---|
| M0 | 0.0.1 | Foundation and baseline: scope cut, toolchain, lints ratchet, golden hashes, benches | 🚧 design |
| M1 | 0.1.0 | On pragma.core: no rayon, executor, alloc-free step, determinism across workers | 📋 |
| M2 | 0.2.0 | Reliability: errors, handles, soundness of the parallel paths, known bugs | 📋 |
| M3 | 0.3.0 | Frame graph and events: fixed step, `PhysicsFrame`, materials — vertical slice with audio | 📋 |
| M4 | 0.4.0 | Queries: batch rays, snapshots, acoustic filter | 📋 |
| M5 | 0.5.0 | Public math on `pragma_math` (after pragma.component-math M3); large worlds | 📋 |
| M6 | 0.6.0 | Performance pass with the bench gate; hardening (fuzz, soak, semver) | 📋 |
| M7 | 1.0.0 | API review, publication | 📋 |
| M8 | 1.1.0 | Solver framework, fields; air and water force models on the CPU | 📋 |
| M9 | 1.2.0 | GPU foundation on pragma_rhi: kernel library, SDF, async coupling | 📋 |
| M10 | 1.3.0 | Water surfaces: ocean, shallow water; weather | 📋 |
| M11 | 1.4.0 | Particle-grid media on the GPU: liquids, gas and smoke, granular | 📋 |
| M12 | 1.5.0 | Heat: thermal, combustion, phase changes | 📋 |
| M13 | 1.6.0 | Destruction: fracture, structural integrity, debris | 📋 |
| M14 | 1.7.0 | Rods, cables, hair | 📋 |
| M15 | 1.8.0 | Terrain, vegetation, dense wind, particles | 📋 |
| M16 | 1.9.0 | Orbital mechanics, modal analysis tool, GPU rigid debris | 📋 |

---

## M0 — Foundation and baseline (0.0.1)

- [x] Audit of the fork ([audit.md](audit.md)), proposed decisions ([DECISIONS.md](../DECISIONS.md)),
      target architecture ([architecture.md](architecture.md))
- [x] **Owner:** 2D needed, f64 kept (DECISIONS #21), bindings removed (DECISIONS #20)
- [x] **Owner:** soft bodies/FEM in scope from M1 (#22), website and testbed removed (#17), no upstream (#23)
- [x] Remove `bindings/` (C, Python, TypeScript, bevy_rapier) with their CI and workspace members
- [x] Remove `website/`, the kiss3d testbed and the example crates with their CI jobs and dependencies (DECISIONS #17)
- [ ] Rename crates (`pragma_physics3d`, …), facade skeleton, `publish = false`; crate descriptions under the
      public name Physis (DECISIONS #50)
- [ ] Today's features mapped to the target set (architecture §2): `control` added, `parallel` on by
      default, `serde-serialize` → `serde`, `profiler` → `puffin`
- [ ] `rust-toolchain.toml` 1.99.0, MSRV 1.88, release profile `lto = "thin"`, `codegen-units = 1`
- [ ] `deny.toml`, `layers.toml`, `tools/audit_workspace.py` from pragma.core; lint ratchet with
      today's counts (DECISIONS #12); `unsafe` budget with today's counts (DECISIONS #13)
- [ ] Exact pins of parry/nalgebra/simba/wide/glamx (DECISIONS #16)
- [ ] **Headless scene suite** + **golden per-step hashes of the current code** on 1 worker
      (DECISIONS #14). Also record the current divergence on 2/4/N workers (audit F1): that is the
      number M1 has to bring to zero
- [ ] In the scene suite: the running gear of a buggy from bodies, joints and springs (DECISIONS #76, [solvers.md](solvers.md) §1.16)
- [ ] In the scene suite: a crane with 20 t, a load under a helicopter, a robot arm, loads 20 and 1000 times heavier than what carries
      them; how far joints drift apart is recorded for today's code (DECISIONS #74)
- [ ] Large scenes (DECISIONS #78): 1,000, 10,000 and 100,000 bodies on 1, 2, 4 and N workers; 100,000 bodies asleep with a few awake;
      soft bodies by count. Time by stage, memory, and the worst step of a run
- [ ] A goal in milliseconds for each scene on named hardware, set from these numbers and approved by the owner
- [ ] **Benches** (criterion) per stage and per scene, run on today's code with `rayon`: the
      numbers M1 and M6 compare against; bench gate in CI
- [ ] Cost of `libm` transcendentals (determinism by default) measured; `native-math` class decided (audit F17)
- [ ] Cost of always-built soft bodies for worlds without them measured, as the baseline for the M2 `soft-bodies` feature (DECISIONS #49, #54)
- [ ] CI: Windows + Linux, fmt, clippy (ratchet), test, doc, MSRV, deny, audit, golden hashes

**Done when:** the repository builds only the pragma crates, CI is green, and the golden hashes
and bench numbers of the unchanged engine are committed.

## M1 — On pragma.core (0.1.0)

- [ ] `StepExecutor` with `Serial` and `pragma_core` implementations (architecture §3.1)
- [ ] Replace the ~30 `rayon` calls (19 files); remove `rayon`, `configure_thread_pool` and friends (audit E1–E4)
- [ ] `StageSync` waits through `wait_until` (help-while-wait, then park) (audit E5, P3)
- [ ] Deferred BVH optimization as a `join` branch; panics → `PhysicsError` (audit F7, P5)
- [ ] Deterministic containers instead of hash-set drains (audit F2, P7)
- [ ] Port `tests/thread_count_determinism.rs` to the executor before removing rayon; extend it to
      the scene suite (2D/3D, f32/f64, soft bodies) on 1/2/4/N workers (audit F1)
- [ ] The step beside other work on the same pool: worst frame of physics and of the other tasks, before and after (DECISIONS #78)
- [ ] Alloc-free warm step, checked by a counting-allocator test (audit P4)
- [ ] `log` → `tracing`, `profiling` → `puffin` feature

**Done when:** no `rayon` in the tree; same hash on any number of workers; zero allocations in a
warm step; no bench slower than the M0 baseline beyond the gate.

## M2 — Reliability (0.2.0)

- [ ] `PhysicsError`; `Result` from public mutating calls; `Index` impls removed (audit F5)
- [ ] Per-slot generations, retired slots (audit F4)
- [ ] Parallel writes through disjoint slices or element pointers; Miri (Tree Borrows) on the serial
      path of the scene suite; loom model of `StageSync` (audit F3)
- [ ] Always-on solver-id validation (audit F6)
- [ ] Disabled bodies propagate to multibody joints (audit F8); min side of coupled-axes limits (F9)
- [ ] Lint ratchet: unwrap/expect/panic counts in the step path down to zero
- [ ] **Fault tolerance** (DECISIONS #36, [fault-tolerance.md](fault-tolerance.md)): input validation and `InputPolicy`;
      per-island health checks and the recovery ladder (audit F13); the step as a transaction with
      rollback on panic (F14); invariant checks and rebuild of derived structures (F15); `try_reserve`
      and capacities (F16); `PhysicsHealth`; `fault-injection` feature with the tests of §6
- [ ] PS-7: joint motor targets, gains and torque limits changeable every step without waking cost
- [ ] `soft-bodies` feature (default on): soft paths of the narrow phase, islands and solver gated, so a
      game can leave soft bodies out; golden hashes of rigid scenes identical with it on and off (DECISIONS #49, #54)

## M3 — Frame graph and events (0.3.0): the vertical slice

- [ ] `pragma_physics_graph`: `physics.pre/step/events` tasks, `PhysicsCommands`, `PhysicsWorld`,
      `PhysicsFrame` resources; fixed step with accumulator and interpolation (architecture §3.3, §4)
- [ ] `PhysicsFrame` events with the fields of audio's contract (architecture §5); `ActiveEvents`
      flags; callback adapter for one release
- [ ] World sync modes `Strict` / `SameMachine` / `Local`; commands stamped with the step index, no
      dropped time in `Strict` (DECISIONS #46, #47); per-step state hash in `PhysicsFrame`
- [ ] The server decides (DECISIONS #69, [solvers.md](solvers.md) §4.1), first part: changed bodies of a step as data, a world that
      takes them, smoothing. Test: a second world follows the first with loss, delay and wrong order of the data
- [ ] `MaterialId` and the optional material-pair table (DECISIONS #15)
- [ ] Material passport (DECISIONS #64, [solvers.md](solvers.md) §1.13): the format with optional, versioned sections and sections from
      outside, the mechanics section with limits in SI units (DECISIONS #79), a material per collider or part, a shipped set with named sources. Tests: a
      soft body answers the same at half and double step within a stated error; a stored
      passport with an unknown or a new section still loads; a missing value is reported once; a change while running gives the same
      result on 1 and N workers, a bad value leaves the old passport (DECISIONS #72). The format is agreed with
      assets, audio, the renderer and the engine before it is fixed
- [ ] Hooks documented as pure, per-pair context (audit F10)
- [ ] Plugin services, first set (DECISIONS #52): the in-step stage point inside the pipeline (PS-1,
      public trait in M8); batched body-state reads (PS-2); contacts per collider and per multibody
      link (PS-5); breakable joints with `JointBroken` and multibody split (PS-9); plugin data on
      materials (PS-11); replicated points of interest (PS-15); step context with a seeded
      per-extension generator (PS-16)
- [ ] **Slice:** an example (L3) — pragma.core pool + frame graph + physics + a stub of audio's
      `audio.physics` reading contact events; its per-tick hash is the same on 1 and N workers

## M4 — Queries (0.4.0)

- [ ] Batch rays (`RayBatch`/`HitBatch`, ≤ 64, deterministic ties); batch shape casts with exclusion sets (DECISIONS #48)
- [ ] `PhysicsSnapshot` (`Send + Sync + 'static`), `geometry_version`
- [ ] `ACOUSTIC` filter flags
- [ ] Goal for batches from the baseline: one ray cost 1 to 6 microseconds there, too much for thousands of rays of sound and AI
- [ ] Benches: batch vs single rays over the scene suite (audit P8)

## M5 — Public math on pragma_math (0.5.0)

Depends on pragma.component-math M3 (`Isometry3`, `DIsometry3`, `Aabb`, `Ray`).

- [ ] Public signatures through `pragma_math` types; boundary conversion once per body per step (DECISIONS #7)
- [ ] Large worlds: `DIsometry3` at the API, `shift_origin` (DECISIONS #18, audit P11)
- [ ] Facade re-exports `pragma_math`

## M6 — Performance and hardening (0.6.0)

- [ ] Profile the scene suite on Windows and Linux; act on the measured hot spots (audit P9, P10
      and whatever M0–M5 benches show)
- [ ] Fuzzing of the command queue (with fault injection) and of the BVH against a linear-scan oracle;
      nightly soak with injected faults
- [ ] The server decides, second part: prediction and correction of a few bodies, late joining from a checkpoint; bytes per step and
      server time measured with 1000 moving bodies
- [ ] Checkpoints, command log, exact replay, crash notes, per-tick state hash for network resync
      (fault-tolerance.md §4)
- [ ] The solve of contacts and joints first, as the largest part of most scenes; then stop at the goals of M0 (DECISIONS #78)
- [ ] Speed-ups P12–P17 behind the bench gate (audit §3)
- [ ] Machines (DECISIONS #74): gear, rack, screw, belt, chain, pulleys, differential, a joint that follows another; play, breaking
- [ ] Exact solve of one mechanism with loops, by choice; force and torque of every joint. Drift and time against the scenes of M0
- [ ] The buggy with exact arms, rack, differential and shafts drives over the washboard and lands a jump
- [ ] `cargo semver-checks` in CI
- [ ] Plugin services, second set: link Jacobians and multibody momentum (PS-6); soft swing-twist
      limits, compliant joints (PS-8); per-multibody self-collision rules (PS-10); multibody
      takeover with velocities (PS-12); plugin checkpoint state in checkpoints and `state_hash`

## M7 — 1.0.0

- [ ] API review, complete rustdoc with "Integrating into an engine", MSRV and versioning policy,
      publication
- [ ] Trademark and name search for "Physis" before the first public release (DECISIONS #50)

---

## Additional solvers (after 1.0)

The catalog, framework, GPU design and determinism tiers are in [solvers.md](solvers.md)
(DECISIONS #24–#30). Solver numbers (S1…S30) refer to its §1. Each milestone is additive (a minor
release), behind its own facade feature, with reference scenes, golden hashes for its tier, benches,
a budget test (the solver stays within its budget at every quality level on the reference
machine) and a fault-injection run (DECISIONS #36).

## M8 — Framework, fields, air and water force models (1.1.0)

- [ ] `pragma_physics_framework` (L1): `Solver` trait (public, DECISIONS #63), `FieldSampler`, force accumulator, body proxies, `StepStage`;
      graph registration (DECISIONS #26, #44, #45)
- [ ] Plugin extension points (DECISIONS #52, [plugin-services.md](plugin-services.md) §3): public `StepStage`
      with substeps (PS-1), force accumulator for plugins (PS-3), fields for plugins (PS-14), `PhysicsFrame`
      sections, asset validators, registration checks (services, tier, accesses), extension isolation
      with `on_fault`; tested with Physis's own minimal extensions and fault injection (§6)
- [ ] Solvers from outside (DECISIONS #63): new fields, one writer per field with a typed error for two, the test harness
      of our solvers as a public crate or feature. Proved before the release by an example **outside of the workspace**, on the public
      API only: one new solver and one in the place of S3 wind, with determinism, checkpoint and fault runs
- [ ] One facade feature per solver and `gpu`; family crates compiled only when one of their solvers is on;
      `solvers.toml` manifest for the engine's settings; CI: minimal, default, `all-solvers` and each feature
      alone, `cargo tree` check of the minimal build, binary size tracked ([solvers.md](solvers.md) §7, DECISIONS #54)
- [ ] Accuracy chosen by the developer (DECISIONS #68): every deciding value open, levels as ready sets, per platform; over budget is
      reported and nothing is lowered; the automatic ladder off by default. A table of measured error and time for each solver,
      here and in every later milestone
- [ ] Budgets, quality levels, spatial LOD regions, `PhysicsCapabilities` (DECISIONS #28); levels in tier A
      worlds from work counts, not wall time (#37); solver isolation on faults (#36)
- [ ] S1 atmosphere, S2 pressure compartments with flooding, S3 wind field (CPU, coarse)
- [ ] Compartments by hand and found between colliders, corrected by hand, doors as openings (DECISIONS #73). Tests: a house with
      stairs, a hull, a leak that is reported; found in the background without a late frame
- [ ] S4 aerodynamics: shape drag/lift, Magnus, surface panels, blade-element rotors, ground effect
- [ ] S6 blast waves; S17 force fields
- [ ] Soft bodies with gas and leaks, solved in a turning frame, held by a rim (PS-13, DECISIONS #77). Tests: pressure against volume, no growth and no
      shaking at high speed, the load a tyre carries against its pressure
- [ ] Detail by distance and rates per solver (DECISIONS #78): the buggy near with soft tyres, farther on cylinders, far away moved along a
      path; no jump in pose or velocity at a change; 100 buggies at mixed distances
- [ ] The buggy on soft tyres; cost and grip beside cylinders
- [ ] The buggy with network driveline, real dampers and hydraulic brakes; cost beside the simple suspension
- [ ] S26 penetration and ricochet (DECISIONS #65)
- [ ] S29 networks (DECISIONS #75, [solvers.md](solvers.md) §1.15): rotation, liquid and gas, electric; a damper against a measured curve of a
      real one; the excavator chain with its balance of energy
- [ ] Couplings of this milestone, each with a scene and a test ([solvers.md](solvers.md) §1.12, DECISIONS #66); the same holds for
      every later milestone
- [ ] S7 hydrodynamics of bodies against a flat or analytic water surface: buoyancy, drag, slamming
- [ ] Recorded simulations, first part (DECISIONS #67, [solvers.md](solvers.md) §5.1): bodies and soft bodies, playback, compression to a set
      error, format agreed with assets
- [ ] Audio contract: `medium_at`, `Atmosphere`, wind (N7, N8)

## M9 — GPU foundation (1.2.0)

Prerequisite: the pragma_rhi additions of solvers.md §3.4.

- [ ] `pragma_physics_gpu`: sort, scan, compaction, grids, fixed-order reductions; CPU reference of every kernel
- [ ] GPU time as a share set by the developer, long work cut into parts; how long graphics wait for the first solver, measured on one queue
      (DECISIONS #71)
- [ ] World and body SDFs; body proxies uploaded once per step
- [ ] Async dispatch/readback coupling one tick late; CPU fallback switch per solver
- [ ] Tier B harness: same-adapter reproducibility test; null-backend golden runs
- [ ] GPU faults: device loss, readback timeout, out of memory → CPU fallback and retry (fault-tolerance.md §3.6)

## M10 — Water surfaces (1.3.0)

- [ ] Data for the renderer (DECISIONS #70, [solvers.md](solvers.md) §3.5), first live test of both sides: a ship on drawn waves, height
      of hull and picture compared; then the layout is fixed
- [ ] S8a ocean (FFT + Gerstner), CPU height query; S8b shallow water (GPU, CPU low res)
- [ ] S7 coupled to S8a/S8b; wakes; S2 flooding fed by S8b
- [ ] S24 surface state: wet, ice, oil, dirt, snow; friction; the water section of the passport
- [ ] Audio N12 fluid events (entry velocity, displaced volume)
- [ ] S22 weather, levels 0–3 ([solvers.md](solvers.md) §1.9, DECISIONS #59): presets, moist-air grid, rain
      and snow, storm cells, gust fronts into S3, lightning events; rain as a source of S8b; cloud map and
      precipitation in `PhysicsFrame`. Tests: water is conserved (vapour + cloud + precipitation), identical
      results on 1, 2 and N workers, snapshot and restore in the middle of a storm, forced weather holds

## M11 — Particle-grid media (1.4.0)

- [ ] Shared particle-grid core (sparse grids, P2G/G2P with fixed-point atomics)
- [ ] S8c liquids (FLIP/APIC, PBF splashes), S5 gas and smoke, S13 granular (MPM)
- [ ] S27 mixtures: gases in compartments and smoke, liquids side by side, viscosity by temperature
- [ ] Two-way coupling with rigid bodies through proxies and the force accumulator
- [ ] Recorded liquids, smoke and fire, streamed in parts (DECISIONS #67)
- [ ] Shared buffers with pragma.component-renderer (surface, density, particles)

## M12 — Heat (1.5.0)

- [ ] S9 thermal (bodies, compartments), combustion and fire spread; fire into S5 and S2
- [ ] S10 phase changes (melt, freeze, boil) as material transitions
- [ ] S25: current through bodies in contact and wet surfaces, lightning as a source; heat of current and oil
- [ ] Heat and electricity sections of the passport (DECISIONS #64)
- [ ] Weather coupling: rain cools and puts out fires, lightning ignites (S22)

## M13 — Destruction (1.6.0)

- [ ] S11 fracture (pre-fractured + runtime), glue joints with break thresholds
- [ ] The buggy breaks: arms, a leaking damper, a torn tyre, a lost wheel
- [ ] A broken wall opens or joins compartments (DECISIONS #73); air and water are conserved
- [ ] S12 structural integrity (support graph, collapse); debris LOD into S16
- [ ] S30 dents in rigid bodies, levels 1 to 4 behind one setting, the tests of [solvers.md](solvers.md) §1.17 (DECISIONS #79)
- [ ] Destruction over the network (DECISIONS #69): breaks as events. Scene: a house comes down on the server, two followers and one
      who joins late see the same ruin; traffic measured
- [ ] Hand-over from a recording to live physics (DECISIONS #67). Scene: a recorded collapse that a live car drives into; same
      result on 1 and N workers, no jump in pose or velocity
- [ ] The chain scene of [solvers.md](solvers.md) §1.12 runs whole: lightning, fire, wind, rain, a charred beam, a falling roof
- [ ] Audio N9 structural events with pieces and energy

## M14 — Rods, cables, hair (1.7.0)

- [ ] S19 Cosserat rods (cables, hair). Active ragdolls and vehicles are plugins (DECISIONS #51)

## M15 — Terrain, vegetation, dense wind, particles (1.8.0)

- [ ] S14 deformable terrain (tracks, craters, digging, snow); snow cover from S22
- [ ] S3 dense GPU wind with obstacle shadows; S19 vegetation in wind
- [ ] S16 GPU particles and debris against the SDF

## M16 — Long tail (1.9.0)

- [ ] S18 orbital mechanics (f64, symplectic integrator)
- [ ] What a game needs for a world of its own shape ([solvers.md](solvers.md) §1.10, DECISIONS #62): an example with gravity from
      the game, a region in a moving frame, and surroundings that the game sets and reads back
- [ ] S28 wear: fatigue, rust, weakening by heat
- [ ] S21 offline FEM modal analysis tool (audio N13)
- [ ] Optional GPU rigid-body mode for massive debris (tier B)

## Requested by plugins, not scheduled

Nothing at present. PS-13 is in M8 since 2026-12-30 (DECISIONS #77).
