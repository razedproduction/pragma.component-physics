# pragma.component-physics roadmap

The principle, as in pragma.core and pragma.component-ecs: **measure first, then a vertical slice,
then breadth.** Nothing changes in the engine before the baseline (M0) can prove that it did not
change results, and every later milestone is checked against it.

Legend: ✅ done · 🚧 in progress · 📋 planned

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

---

## M0 — Foundation and baseline (0.0.1)

- [x] Audit of the fork ([audit.md](audit.md)), proposed decisions ([DECISIONS.md](../DECISIONS.md)),
      target architecture ([architecture.md](architecture.md))
- [x] **Owner:** 2D needed, f64 kept (DECISIONS #21), bindings removed (DECISIONS #20)
- [x] **Owner:** soft bodies/FEM in scope from M1 (#22), website and testbed removed (#17), no upstream (#23)
- [x] Remove `bindings/` (C, Python, TypeScript, bevy_rapier) with their CI and workspace members
- [x] Remove `website/`, the kiss3d testbed and the example crates with their CI jobs and dependencies (DECISIONS #17)
- [ ] Rename crates (`pragma_physics3d`, …), facade skeleton, `publish = false`
- [ ] `rust-toolchain.toml` 1.99.0, MSRV 1.88, release profile `lto = "thin"`, `codegen-units = 1`
- [ ] `deny.toml`, `layers.toml`, `tools/audit_workspace.py` from pragma.core; lint ratchet with
      today's counts (DECISIONS #12); `unsafe` budget with today's counts (DECISIONS #13)
- [ ] Exact pins of parry/nalgebra/simba/wide/glamx (DECISIONS #16)
- [ ] **Headless scene suite** + **golden per-step hashes of the current code** on 1 worker
      (DECISIONS #14). Also record the current divergence on 2/4/N workers (audit F1): that is the
      number M1 has to bring to zero
- [ ] **Benches** (criterion) per stage and per scene, run on today's code with `rayon`: the
      numbers M1 and M6 compare against; bench gate in CI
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

## M3 — Frame graph and events (0.3.0): the vertical slice

- [ ] `pragma_physics_graph`: `physics.pre/step/events` tasks, `PhysicsCommands`, `PhysicsWorld`,
      `PhysicsFrame` resources; fixed step with accumulator and interpolation (architecture §3.3, §4)
- [ ] `PhysicsFrame` events with the fields of audio's contract (architecture §5); `ActiveEvents`
      flags; callback adapter for one release
- [ ] `MaterialId` and the optional material-pair table (DECISIONS #15)
- [ ] Hooks documented as pure, per-pair context (audit F10)
- [ ] **Slice:** an example (L3) — pragma.core pool + frame graph + physics + a stub of audio's
      `audio.physics` reading contact events; its per-tick hash is the same on 1 and N workers

## M4 — Queries (0.4.0)

- [ ] Batch rays (`RayBatch`/`HitBatch`, ≤ 64, deterministic ties)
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
- [ ] Fuzzing of the command queue and of the BVH against a linear-scan oracle; nightly soak
- [ ] `cargo semver-checks` in CI

## M7 — 1.0.0

- [ ] API review, complete rustdoc with "Integrating into an engine", MSRV and versioning policy,
      publication
