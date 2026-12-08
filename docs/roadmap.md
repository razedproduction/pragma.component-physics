# Continuum roadmap

The principle, as in pragma.core and pragma.component-ecs: **measure first, then a vertical slice,
then breadth.** Nothing changes in the engine before the baseline (M0) can prove that it did not
change results, and every later milestone is checked against it.

Legend: ✅ done · 🚧 in progress · 📋 planned

Versions are lockstep for the whole workspace (DECISIONS #4). The vehicle (V) and character (C)
tracks run in parallel with M8–M16 and have no versions of their own: each track milestone ships in
the next workspace minor release after it is done.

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
| M10 | 1.3.0 | Water surfaces: ocean, shallow water | 📋 |
| M11 | 1.4.0 | Particle-grid media on the GPU: liquids, gas and smoke, granular | 📋 |
| M12 | 1.5.0 | Heat: thermal, combustion, phase changes | 📋 |
| M13 | 1.6.0 | Destruction: fracture, structural integrity, debris | 📋 |
| M14 | 1.7.0 | Rods, cables, hair | 📋 |
| M15 | 1.8.0 | Terrain, vegetation, dense wind, particles | 📋 |
| M16 | 1.9.0 | Orbital mechanics, modal analysis tool, GPU rigid debris | 📋 |
| V1 | track | Vehicles: chassis, wheel contact, suspension, semi-arcade tyres, engine curve, auto gearbox, open/locked diffs, assists, Arcade/Semi-arcade templates | 📋 |
| V2 | track | Vehicles: flexible-ring deformable tyres, richer models (brush/Magic Formula, clutch, manual/sequential/DCT, LSD/viscous/Torsen, ABS/TCS/ESC), motorcycles, trailers, telemetry, audio outputs | 📋 |
| V3 | track | Vehicles: full soft-body tyres, suspension linkages, tracked, off-road, boats and aircraft (with S7/S4), damage, LOD, tuning tool, 2D | 📋 |
| V4 | track | Vehicles: simulator-grade components (tyre fitting, track surface, aero maps, chassis flex, thermal, fuel, 1 kHz loop, telemetry export) | 📋 |
| C1 | track | Characters: body, muscles, balance and stepping, pose tracking, reference harness | 📋 |
| C2 | track | Characters: falling, protective reach, brace, grab and hang, stairs, vehicles | 📋 |
| C3 | track | Characters: full behaviour set, get-up, LOD, budgets, 2D body | 📋 |

---

## M0 — Foundation and baseline (0.0.1)

- [x] Audit of the fork ([audit.md](audit.md)), proposed decisions ([DECISIONS.md](../DECISIONS.md)),
      target architecture ([architecture.md](architecture.md))
- [x] **Owner:** 2D needed, f64 kept (DECISIONS #21), bindings removed (DECISIONS #20)
- [x] **Owner:** soft bodies/FEM in scope from M1 (#22), website and testbed removed (#17), no upstream (#23)
- [x] Remove `bindings/` (C, Python, TypeScript, bevy_rapier) with their CI and workspace members
- [x] Remove `website/`, the kiss3d testbed and the example crates with their CI jobs and dependencies (DECISIONS #17)
- [ ] Rename crates (`pragma_physics3d`, …), facade skeleton, `publish = false`; crate descriptions under the
      public name Continuum (DECISIONS #50)
- [ ] `rust-toolchain.toml` 1.99.0, MSRV 1.88, release profile `lto = "thin"`, `codegen-units = 1`
- [ ] `deny.toml`, `layers.toml`, `tools/audit_workspace.py` from pragma.core; lint ratchet with
      today's counts (DECISIONS #12); `unsafe` budget with today's counts (DECISIONS #13)
- [ ] Exact pins of parry/nalgebra/simba/wide/glamx (DECISIONS #16)
- [ ] **Headless scene suite** + **golden per-step hashes of the current code** on 1 worker
      (DECISIONS #14). Also record the current divergence on 2/4/N workers (audit F1): that is the
      number M1 has to bring to zero
- [ ] **Benches** (criterion) per stage and per scene, run on today's code with `rayon`: the
      numbers M1 and M6 compare against; bench gate in CI
- [ ] Cost of `libm` transcendentals (determinism by default) measured; `native-math` class decided (audit F17)
- [ ] Cost of always-built soft bodies for worlds without them measured; `soft-bodies` feature decided (DECISIONS #49)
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

## M3 — Frame graph and events (0.3.0): the vertical slice

- [ ] `pragma_physics_graph`: `physics.pre/step/events` tasks, `PhysicsCommands`, `PhysicsWorld`,
      `PhysicsFrame` resources; fixed step with accumulator and interpolation (architecture §3.3, §4)
- [ ] `PhysicsFrame` events with the fields of audio's contract (architecture §5); `ActiveEvents`
      flags; callback adapter for one release
- [ ] World sync modes `Strict` / `SameMachine` / `Local`; commands stamped with the step index, no
      dropped time in `Strict` (DECISIONS #46, #47); per-step state hash in `PhysicsFrame`
- [ ] `MaterialId` and the optional material-pair table (DECISIONS #15)
- [ ] Hooks documented as pure, per-pair context (audit F10)
- [ ] **Slice:** an example (L3) — pragma.core pool + frame graph + physics + a stub of audio's
      `audio.physics` reading contact events; its per-tick hash is the same on 1 and N workers

## M4 — Queries (0.4.0)

- [ ] Batch rays (`RayBatch`/`HitBatch`, ≤ 64, deterministic ties); batch shape casts with exclusion sets (DECISIONS #48)
- [ ] `PhysicsSnapshot` (`Send + Sync + 'static`), `geometry_version`
- [ ] `ACOUSTIC` filter flags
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
- [ ] Checkpoints, command log, exact replay, crash notes, per-tick state hash for network resync
      (fault-tolerance.md §4)
- [ ] Speed-ups P12–P17 behind the bench gate (audit §3)
- [ ] `cargo semver-checks` in CI

## M7 — 1.0.0

- [ ] API review, complete rustdoc with "Integrating into an engine", MSRV and versioning policy,
      publication
- [ ] Trademark and name search for "Continuum" before the first public release (DECISIONS #50)

---

## Additional solvers (after 1.0)

The catalog, framework, GPU design and determinism tiers are in [solvers.md](solvers.md)
(DECISIONS #24–#30). Solver numbers (S1…S21) refer to its §1. Each milestone is additive (a minor
release), behind its own facade feature, with reference scenes, golden hashes for its tier, benches,
a budget test (the solver stays within its budget at every quality level on the reference
machine) and a fault-injection run (DECISIONS #36).

## M8 — Framework, fields, air and water force models (1.1.0)

- [ ] `pragma_physics_framework` (L1): `Solver` trait, `FieldSampler`, force accumulator, body proxies, `StepStage`;
      graph registration (DECISIONS #26, #44, #45)
- [ ] Budgets, quality levels, spatial LOD regions, `PhysicsCapabilities` (DECISIONS #28); levels in tier A
      worlds from work counts, not wall time (#37); solver isolation on faults (#36)
- [ ] S1 atmosphere, S2 pressure compartments with flooding, S3 wind field (CPU, coarse)
- [ ] S4 aerodynamics: shape drag/lift, Magnus, surface panels, blade-element rotors, ground effect
- [ ] S6 blast waves; S17 force fields
- [ ] S7 hydrodynamics of bodies against a flat or analytic water surface: buoyancy, drag, slamming
- [ ] Audio contract: `medium_at`, `Atmosphere`, wind (N7, N8)

## M9 — GPU foundation (1.2.0)

Prerequisite: the pragma_rhi additions of solvers.md §3.4.

- [ ] `pragma_physics_gpu`: sort, scan, compaction, grids, fixed-order reductions; CPU reference of every kernel
- [ ] World and body SDFs; body proxies uploaded once per step
- [ ] Async dispatch/readback coupling one tick late; CPU fallback switch per solver
- [ ] Tier B harness: same-adapter reproducibility test; null-backend golden runs
- [ ] GPU faults: device loss, readback timeout, out of memory → CPU fallback and retry (fault-tolerance.md §3.6)

## M10 — Water surfaces (1.3.0)

- [ ] S8a ocean (FFT + Gerstner), CPU height query; S8b shallow water (GPU, CPU low res)
- [ ] S7 coupled to S8a/S8b; wakes; S2 flooding fed by S8b
- [ ] Audio N12 fluid events (entry velocity, displaced volume)

## M11 — Particle-grid media (1.4.0)

- [ ] Shared particle-grid core (sparse grids, P2G/G2P with fixed-point atomics)
- [ ] S8c liquids (FLIP/APIC, PBF splashes), S5 gas and smoke, S13 granular (MPM)
- [ ] Two-way coupling with rigid bodies through proxies and the force accumulator
- [ ] Shared buffers with pragma.component-renderer (surface, density, particles)

## M12 — Heat (1.5.0)

- [ ] S9 thermal (bodies, compartments), combustion and fire spread; fire into S5 and S2
- [ ] S10 phase changes (melt, freeze, boil) as material transitions

## M13 — Destruction (1.6.0)

- [ ] S11 fracture (pre-fractured + runtime), glue joints with break thresholds
- [ ] S12 structural integrity (support graph, collapse); debris LOD into S16
- [ ] Audio N9 structural events with pieces and energy

## M14 — Rods, cables, hair (1.7.0)

- [ ] S19 Cosserat rods (cables, hair). Active ragdolls moved to the character track (C1–C3), vehicles
      to the vehicle track (V1–V3)

## M15 — Terrain, vegetation, dense wind, particles (1.8.0)

- [ ] S14 deformable terrain (tracks, craters, digging, snow)
- [ ] S3 dense GPU wind with obstacle shadows; S19 vegetation in wind
- [ ] S16 GPU particles and debris against the SDF

## M16 — Long tail (1.9.0)

- [ ] S18 orbital mechanics (f64, symplectic integrator)
- [ ] S21 offline FEM modal analysis tool (audio N13)
- [ ] Optional GPU rigid-body mode for massive debris (tier B)

---

## Vehicle track (after 1.0, parallel to M8–M16)

Design: [vehicles.md](vehicles.md) (DECISIONS #38–#43). A vehicle is composed per entity from
optional components with interchangeable models; presets are optional, editable templates. Prerequisites in the core: batch queries (M4), multibody joints
with motors, breakable joints, `MaterialId` pairs (M3), an in-step stage before the solver.

## V1 — Semi-arcade and arcade

- [ ] `pragma_physics_vehicles`; component model with model traits, driveline graph assembled and validated from the
      present components, run-time swaps; `VehicleProfile` and editable `VehiclePreset` assets with validation;
      in-step stage with substeps; `DynamicRayCastVehicleController` moved in as the simplest models
- [ ] Wheel contact (ray, sphere/cylinder casts in batches); spring-damper suspension, bump stops, anti-roll bars
- [ ] Slip-based tyres with friction ellipse and load sensitivity; surfaces per `MaterialId`
- [ ] Engine torque curve, rev limiter, engine braking; automatic gearbox; open/locked/simple LSD diffs; brakes with bias, handbrake
- [ ] Implicit driveline solve
- [ ] Assists (§2) as components; built-in Arcade and Semi-arcade templates
- [ ] Reference scenes and metrics (acceleration, top speed, braking, skid pad, lane change, jump); bench: 200 vehicles ≤ 1 ms; fault injection

## V2 — Sim-lite and simulation

- [ ] Brush model with relaxation, Magic Formula with combined slip; camber thrust; self-aligning torque, force feedback
- [ ] Engine inertia, losses, idle, stall, turbo; clutch with slip, torque converter, manual/sequential/automatic/DCT
- [ ] Clutch-pack LSD, viscous, Torsen, centre diffs, AWD; ABS/TCS/ESC as controllers
- [ ] Kinematic suspension geometry (camber/toe curves, roll centres)
- [ ] Tyre pressure as a state at every level; **Visual** tyre deformation; **flexible-ring** deformable tyres (punctures, run-flat, obstacles)
- [ ] Motorcycles and bicycles (balance assist), trailers; telemetry; audio outputs (engine, tyres, suspension)

## V3 — Full range

- [ ] Suspension linkages as multibodies (double wishbone, MacPherson, multi-link, solid axle)
- [ ] Tracked vehicles, off-road (low range, winches), rail
- [ ] Boats (S7) and aircraft/helicopters (S4) on the same engine and driveline
- [ ] Damage (breakable wheels/suspension, alignment), LOD down to kinematic paths
- [ ] Handling-target tuning tool, test-track example; 2D vehicles
- [ ] Tyre temperature and wear (optional)
- [ ] **Full soft-body tyres** (bursts, rolling off the rim); core prerequisites: gas-pressure law with leak for closed soft
      bodies, soft-body solve in a moving frame, attachments to fast-rotating bodies

## V4 — Simulator-grade components

- [ ] Tyre data fitting tool (Magic Formula, flexible ring)
- [ ] Track surface data: bumps along the track, grip areas, rubber, wetness, temperature
- [ ] Aero maps (ride height, pitch, roll, yaw), wake through S3
- [ ] Chassis flex; thermal models (engine, brakes, tyres); fuel mass
- [ ] 360–1000 Hz loop for tyres, driveline, steering; force feedback at that rate; telemetry export

---

## Character track (after 1.0, parallel to M8–M16)

Design: [characters.md](characters.md) (DECISIONS #31–#35). Reference: delirium-physics (§0, §10);
where we do better: §11. Each milestone ends with a capture round against the reference and
the owner's side-by-side review.

Prerequisites in the core (M1–M7): motor gains and torque limits changeable every step without wake
cost; soft swing-twist limits; breakable joints with events; per-link contact events; shape casts
with per-character filters.

## C1 — Body, muscles, balance

- [ ] `pragma_physics_character` crate; `CharacterProfile` (links, masses, limits, strength); humanoid profile
- [ ] Muscles: implicit PD motors, per-region tone; sensing (COM, support polygon, capture point, contacts, ground probes)
- [ ] Balance (ankle/hip strategy), capture-point stepping, stagger; impaired balance; teeter
- [ ] Pose tracking of animation clips (`PoseSource`/`PoseSink`), partial ragdoll masks
- [ ] Typed requests, arbitration by masks and priorities, reflex layer (§11 R4–R7)
- [ ] Skeleton import, rig check, takeover without snap, hand-back blend (§11 R9)
- [ ] Scenario specs CHR-PUSH, CHR-EDGE, CHR-IMPAIR, CHR-TRACK; metric extractor; first capture round, `TOL-*` set
- [ ] Bench: 50 active characters, budget 2 ms per step

## C2 — Falling and hands

- [ ] Ballistic prediction; catch fall, smart/high fall, roll on landing, curl on stairs and slopes
- [ ] Brace, flinch, shot and melee reactions by body part; vehicle impacts
- [ ] Grab (IK reach, breakable grip), hang, pull up, let go
- [ ] CHR-SHOT, CHR-FALL, CHR-STAIRS, CHR-VEHICLE, CHR-GRAB captured and passing

## C3 — Full set

- [ ] Writhe, electrocution, protect head, hold wound; procedural patterns
- [ ] Get-up selection and blend back to animation
- [ ] LOD (active / passive / animated), sleeping, budgets and levels (DECISIONS #28)
- [ ] 2D body with the same behaviours; non-humanoid profile example
- [ ] All CHR-* scenarios within `TOL-*`; owner's review passed
- [ ] Fault injection: behaviour panic and divergence → passive ragdoll, others unaffected
