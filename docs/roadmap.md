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
| M10 | 1.3.0 | Water surfaces: ocean, shallow water | 📋 |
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

### PS-7 preparation, 2026-12-18

Changes since `3ac070a6` add [`ImpulseJointSet::motor_mut`](plugin-services.md#motor-updates-between-steps)
and exercise the existing multibody setters. The new method leaves island links alone.
It still invalidates staged builders because they copy motor parameters. No solver,
snapshot format or golden file changed.

On Windows x64, `cargo test -p rapier3d --lib motor_` passed with default features
and with `--features parallel,enhanced-determinism`. The latter compares the bits of
the link pose and generalized velocities on one and four workers. Cases cover a sleeping
joint, explicit wake, unsaturated gains, separate force and torque caps, reversal and
zero effort. The impulse joint test also checks the wake and island refresh queues.

On Rust 1.99.0, `./run-ci-checks.sh` and `cargo test -p rapier3d --features fem`
passed, including native parity, snapshot and SIMD goldens. The script skipped
WebAssembly because `wasm32-wasip1` was absent. Linux and hosted CI remain unverified.
The separate `cargo +1.88 check --locked -p rapier3d --lib` stopped at dependency
selection. The local resolution includes nalgebra 0.35.0 (Rust 1.89), ordered-float
5.5.1 and wide 1.8.0 (Rust 1.90). The fork does not track Cargo.lock.

PS-7 remains unreleased. Test same-step delivery through PS-1 when the stage exists.

## M3 — Frame graph and events (0.3.0): the vertical slice

- [ ] `pragma_physics_graph`: `physics.pre/step/events` tasks, `PhysicsCommands`, `PhysicsWorld`,
      `PhysicsFrame` resources; fixed step with accumulator and interpolation (architecture §3.3, §4)
- [ ] `PhysicsFrame` events with the fields of audio's contract (architecture §5); `ActiveEvents`
      flags; callback adapter for one release
- [ ] World sync modes `Strict` / `SameMachine` / `Local`; commands stamped with the step index, no
      dropped time in `Strict` (DECISIONS #46, #47); per-step state hash in `PhysicsFrame`
- [ ] `MaterialId` and the optional material-pair table (DECISIONS #15)
- [ ] Hooks documented as pure, per-pair context (audit F10)
- [ ] Plugin services, first set (DECISIONS #52): the in-step stage point inside the pipeline (PS-1,
      public trait in M8); batched body-state reads (PS-2); contacts per collider and per multibody
      link (PS-5); breakable joints with `JointBroken` and multibody split (PS-9); plugin data on
      materials (PS-11); replicated points of interest (PS-15); step context with a seeded
      per-extension generator (PS-16)
- [ ] **Slice:** an example (L3) — pragma.core pool + frame graph + physics + a stub of audio's
      `audio.physics` reading contact events; its per-tick hash is the same on 1 and N workers

### PS-2 preparation, 2026-12-18

At `8e78249c` a driven hinge reached 0.050000004 rad/s. The link reported zero
with one solver substep and 0.0375 with four. The staged solver skipped the last
link refresh and copied only the generalized rates after stabilization. It now
updates the centres of mass at the final pose and derives the world velocities
from those final rates. The link reports 0.050000004 in both cases.

Run `cargo test -p rapier3d --lib final_` for the hinge and a moving, rotating base
with an offset link centre. Run `cargo test -p rapier3d --lib get_many` for the
[batch contract](plugin-services.md#body-reads-between-steps). PS-2 remains
unreleased. Soft-body node batches and PS-1 stage access are still open.

**Snapshot review.** The previous builds reproduced both original portability
digests. Comparing the serialized worlds after each of the 60 steps found changes
only in `RigidBody::vels` and the cached `MultibodyLink::joint_velocity` of the
six moving links. Poses, generalized rates and the snapshot layout stayed the same.
The new digests agree on Windows x64 and `wasm32-wasip1` under Node 26.13.0.

| Scene | Size in bytes | Changed bytes at step 60 | Previous FNV-1a | New FNV-1a |
|---|---:|---:|---|---|
| 2D | 90,574 | 81 | `3019f8f067c5e643` | `fd73eacc4ba40007` |
| 3D | 488,334 | 184 | `3f5eac53ad075243` | `a7d746b012519af0` |

On Windows x64 with Rust 1.99.0, `./run-ci-checks.sh` and
`cargo test -p rapier3d --features fem` passed. The script asks Node for its
working directory so the WASI runner also works under Git Bash. Parallel path
and SIMD goldens stayed unchanged. Cargo still warns that two dependencies
write documentation to `xml/index.html`.

`cargo test -p rapier3d --lib --features parallel,enhanced-determinism`
passed all 89 tests, including PS-7. The moving-base test compares eight steps
bit for bit on one and four workers with one and four solver substeps.
Linux and hosted CI remain unverified.

### PS-5 preparation, 2026-12-18

Since `c4f7b4d9`, the host can read [contact reports](plugin-services.md#contact-reports-between-steps)
by collider or link. `ContactReports` reuses the solver's selected manifolds, point
indices and world anchor conversion. Capture owns its history and runs only on request.
It changes neither the solver nor the snapshot format.

Run `cargo test -p rapier3d --test contact_reports --features parallel,enhanced-determinism`.
Two links slide independently on a fixed base. Lowering one support and returning it
tests loss and reacquisition while the other link stays loaded. The test compares
point, normal and impulse bits on one and four workers. Other cases cover slot reuse,
reparenting, tick errors, sleeping contacts, solver filters and a zero-length step.

On Windows x64 with Rust 1.99.0, all five contact tests and 89 library tests
passed with `parallel,enhanced-determinism`, including the PS-2 and PS-7 regressions.
`./run-ci-checks.sh` and `cargo test -p rapier3d --features fem` passed. The native
and WASI snapshot digests, parallel path and SIMD goldens stayed unchanged.
Linux and hosted CI remain unverified.

PS-5 remains unreleased. The stage still needs current geometry before the solve
(PS-1), material IDs (PS-11) and the step clock (PS-16). The frame needs its own
event collection across substeps.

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
(DECISIONS #24–#30). Solver numbers (S1…S21) refer to its §1. Each milestone is additive (a minor
release), behind its own facade feature, with reference scenes, golden hashes for its tier, benches,
a budget test (the solver stays within its budget at every quality level on the reference
machine) and a fault-injection run (DECISIONS #36).

## M8 — Framework, fields, air and water force models (1.1.0)

- [ ] `pragma_physics_framework` (L1): `Solver` trait (sealed, DECISIONS #53), `FieldSampler`, force accumulator, body proxies, `StepStage`;
      graph registration (DECISIONS #26, #44, #45)
- [ ] Plugin extension points (DECISIONS #52, [plugin-services.md](plugin-services.md) §3): public `StepStage`
      with substeps (PS-1), force accumulator for plugins (PS-3), fields for plugins (PS-14), `PhysicsFrame`
      sections, asset validators, registration checks (services, tier, accesses), extension isolation
      with `on_fault`; tested with Physis's own minimal extensions and fault injection (§6)
- [ ] One facade feature per solver and `gpu`; family crates compiled only when one of their solvers is on;
      `solvers.toml` manifest for the engine's settings; CI: minimal, default, `all-solvers` and each feature
      alone, `cargo tree` check of the minimal build, binary size tracked ([solvers.md](solvers.md) §7, DECISIONS #54)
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

- [ ] S19 Cosserat rods (cables, hair). Active ragdolls and vehicles are plugins (DECISIONS #51)

## M15 — Terrain, vegetation, dense wind, particles (1.8.0)

- [ ] S14 deformable terrain (tracks, craters, digging, snow)
- [ ] S3 dense GPU wind with obstacle shadows; S19 vegetation in wind
- [ ] S16 GPU particles and debris against the SDF

## M16 — Long tail (1.9.0)

- [ ] S18 orbital mechanics (f64, symplectic integrator)
- [ ] S21 offline FEM modal analysis tool (audio N13)
- [ ] Optional GPU rigid-body mode for massive debris (tier B)

## Requested by plugins, not scheduled

- [ ] PS-13 soft-body extensions: gas-pressure law with leak rate for closed soft bodies, solve in a
      co-rotating frame, attachments to fast-rotating rigid bodies. Scheduled when the vehicles plugin
      starts deformable tyres
