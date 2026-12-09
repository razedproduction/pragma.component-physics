# Audit of the Rapier fork (design input, no code changed)

Status: **design input for M0**. Surveyed on 2026-12-08 at `475caa3` (bevy_rapier 0.37.0,
rapier 0.36.1). Each finding has a place in the code, why it matters for the pragma ecosystem,
the proposed direction and the milestone that takes it ([roadmap](roadmap.md)). Nothing here has
been measured yet: the performance items are hypotheses ranked by expected effect, and M0 builds
the baseline that confirms or drops each of them (DECISIONS #14).

## 0. What the fork is

- ~80 k lines of engine code in `src/` (2D/3D × f32/f64 from one source through the `crates/*`
  build crates), plus (at the audit's commit) `src_testbed/`, examples, 4 language bindings
  (`bindings/c`, `python`, `typescript`, `bevy_rapier`), the website, URDF/MJCF/mesh loaders —
  about 2 000 files. The bindings, website, testbed and examples have since been removed
  (DECISIONS #17, #20).
- Far ahead of upstream Rapier: a single **staged island solver**
  (`src/dynamics/solver/staged_island_solver/`) with completion-gated stages and work stealing,
  persistent islands, a quarantine for non-finite state, soft bodies (plasticity, tearing,
  clusters, an experimental FEM solver).
- Parallelism: `rayon` behind the `parallel` feature — 47 lines in 19 files mention it (~30
  parallel calls: `par_iter`, `par_chunks`, `broadcast`, `in_place_scope`, `spawn`), an own
  `rayon::ThreadPool` per pipeline (`configure_thread_pool`).
- 312 lines with `unsafe` (85 in `staged_island_solver/worker.rs`, 44 in
  `staged_island_solver/solve.rs`, 26 in `narrow_phase/solver_graph.rs`); 104 lines with
  `unwrap()`, 13 with `.expect(`, 21 with `panic!`/`unreachable!` — counted by `grep` over
  non-comment lines of non-test files (re-checked 2026-12-08; 104 after the ray-cast vehicle left, #51). The exact baseline of the lint
  ratchet is recorded with clippy in M0 (DECISIONS #12).
- Dependencies are pure Rust (`parry`, `nalgebra`, `simba`, `wide`, `glamx`, `rayon`): no C/C++ in
  the engine itself. The testbed (`kiss3d`, `egui`), the C bindings (CMake) and Python (`pyo3`)
  were what a `cargo deny` with the ecosystem's rules would need to look at.

## 1. Conflicts with the ecosystem (must change)

| # | Finding | Where | Rule it breaks | Direction |
|---|---|---|---|---|
| E1 | Own thread pool: `rayon` global pool or `configure_thread_pool` | `pipeline/physics_pipeline/mod.rs:85-90, 222-300`; `physics_world.rs:972-1000` | "components own no threads" (pragma.core README, architecture §1) | Remove `rayon`; all parallel work through a `StepExecutor` implemented on `pragma_core::ThreadPool` (DECISIONS #5) |
| E2 | Inside a pragma frame graph, `rayon::current_num_threads()` sees the *rayon* pool: N pragma workers + N rayon workers compete for the same cores | `solve.rs:91, 382`; every `par_iter` | one scheduler per engine | E1; worker count comes from the executor |
| E3 | Detached `rayon::spawn` of the deferred BVH optimization, joined through an `mpsc` channel | `solve.rs:83-104`, `mod.rs:136-147` | no detached frame work; panics are errors | a `join` branch inside the step's scope (P5) |
| E4 | `rayon::broadcast` wakes **every** pool thread for the narrow phase and waits for all of them | `narrow_phase/contacts.rs:246` | the pool is shared with ECS, audio, rendering: a worker busy with a long `Background` task stalls physics | `parallel_for` over fixed blocks (P2) |
| E5 | Spin barrier between solver stages: 10 000 `spin_loop` then `yield_now`, never parks, never helps | `staged_island_solver/sync.rs:116-128` | help-while-wait (pragma.core architecture §3.1) | wait = run other pool work, then park (P3) |
| E6 | Worker-count determinism exists but is tied to rayon: `crates/rapier3d/tests/thread_count_determinism.rs` asserts bit-identical bodies, soft bodies, event order and broad/narrow-phase layout on 1, 2 and 8 rayon threads, with solver layouts calibrated on a fixed `LAYOUT_REF_WORKERS` instead of the pool size. It covers one scene, 3D only, one platform per run; the staged-solver unit tests (`physics_pipeline/test_staged.rs:64-77`) only compare with a 5 cm tolerance | `tests/thread_count_determinism.rs`; `staged_island_solver/init.rs:308`, `joints.rs:125` | pragma.core: the same per-tick hash on 1, 2 and N workers, every scene, every platform, in CI | F1 |
| E7 | Callback events (`&dyn EventHandler`) fed into `std::sync::mpsc`; no persist phase; no impulse, point, slip velocity or material in `CollisionEvent` | `pipeline/event_handler.rs:97-240`; `geometry/mod.rs:143` | audio's physics contract (audio `docs/physics.md` N5) | per-step event buffers as a graph resource (DECISIONS #9) |
| E8 | No batch ray queries and no query snapshot; `QueryPipeline` borrows the live broad phase | `pipeline/query_pipeline.rs:44-560` | audio N1 (batches of 64 rays), N2 (background snapshot), N3 (acoustic filter) | DECISIONS #10 |
| E9 | Public math is `glamx`/`nalgebra` (`Pose`, `Vector`) | `src/lib.rs` `math` module | pragma.component-math DECISIONS #20, #27 (`Isometry3` at public APIs) | DECISIONS #7, after `pragma_math` M3 |
| E10 | Apache-2.0 code, MSRV 1.86, edition 2024, no pinned toolchain, no strict lints, `log`/`profiling` instead of `tracing`/`puffin` | `Cargo.toml` | ecosystem toolchain and lint set | DECISIONS #2, #3, #12 |

## 2. What to fix

Ordered by severity. "Bug" is a wrong result or a crash a user can hit; "risk" is unsoundness or a
time bomb that has not been seen to fire.

| # | Kind | Finding | Where | Direction | Milestone |
|---|---|---|---|---|---|
| F1 | risk (contract) | The worker-count determinism of E6 must survive the move off rayon, and it is proven on one scene only. Places where the worker count still reaches the schedule: stage batch sizes from `num_workers` (`staged_island_solver/mod.rs:57-58`), the worker clamp (`init.rs:273`), the claim order of the stealing cursors (`sync.rs`). The existing test says they do not change results today; the new executor changes all of them | `staged_island_solver/*`; `tests/thread_count_determinism.rs` | Port `thread_count_determinism` to the executor first (M1, before the rayon removal is merged); extend it to the whole scene suite, 2D and 3D, f32 and f64, soft bodies included, as golden hashes on 1/2/4/N workers in CI. Make `test_staged` bit-exact instead of 5 cm | M1 |
| F2 | risk (determinism) | Without `enhanced-determinism`, wake-ups and island joins are drained from `hashbrown` sets with a fixed hasher (`foldhash::fast::FixedState`): the order is reproducible run-to-run in one binary, but changes with the insertion history and with any `hashbrown`/`foldhash` update | `physics_pipeline/substep.rs:331-343, 400-412`; `impulse_joint_set.rs:51-53`; `multibody_joint_set.rs:62-64` | `Vec` + `sort_unstable` + `dedup` (deterministic and cheaper than `IndexSet`, P7); determinism stops being a feature | M1 |
| F3 | risk (soundness) | Parallel chunks each create `&mut RigidBodySet` to the **whole** set from a raw pointer (`unsafe { &mut *bodies_ptr.load(..) }`), relying on disjoint handles. Several live `&mut` to one container is not guaranteed sound by the Rust aliasing rules even when the touched elements are disjoint. CI runs Miri only on the serial path (`tests/miri_scenes.rs`, `miri` job); per the workflow's own comment, the `parallel` path passes Miri only manually, under Tree Borrows. The same pattern (`&mut *ctx.velocity_solver`, `&mut *awake.ptr`) recurs in the solver and soft-body writeback | `physics_pipeline/solve.rs:270-292`; `staged_island_solver/worker.rs:64, 282, 320, 387, 409`; `soft_constraint_writeback.rs`; `soft_contact_assembly*.rs` | Disjoint `&mut [T]` from `chunks_mut`/`split_at_mut`, or element-level raw pointers that never materialize a reference to the container. Each site gets a `SAFETY` proof and a budget line (DECISIONS #13); the serial path runs under Miri in CI | M2 |
| F4 | risk (handles) | The arena has **one** generation counter for all slots, `self.generation += 1` on every removal: overflow panics in debug and wraps in release after 2^32 removals (a projectile game removing 10 k colliders/s reaches it in ~5 days of uptime); after the wrap, a stale handle can address a reused slot | `src/data/arena.rs:366` | Per-slot generation; a slot whose generation is exhausted is retired, never reused (the rule of `pragma_base::HandlePool` and `pragma_ecs`) | M2 |
| F5 | bug (panics on user input) | Invalid input panics instead of returning an error: `insert_with_parent` with a removed parent (`expect("Parent rigid body not found.")`), `Index` impls on the sets, 14 `unwrap` in `multibody_joint_set.rs`, 7 in `multibody.rs` | `geometry/collider_set.rs:226-236`; `dynamics/joint/multibody_joint/*` | `#[non_exhaustive] PhysicsError` from every public mutating call; `Index` impls removed in favour of `get`; internal invariants become `debug_assert` + a quarantine path | M2 |
| F6 | risk (silent wrong result) | A stale solver-body id (a solver-graph maintenance bug) is **silently** replaced: the SIMD gathers fall back to a zero/identity body for an out-of-range lane and the scatters drop the write (`aos!`/`scatter!` in `solver_body.rs:11-31`), so a body stops receiving impulses with no error. The validation that would catch it is opt-in (`solver-bounds-checks`), and the feature's comment in `crates/*/Cargo.toml` still describes `get_unchecked` gathers that no longer exist | `dynamics/solver/solver_body.rs:11-31, 64-79`; `crates/rapier3d/Cargo.toml` | Validate once per constraint generation **always** (off the per-iteration loop: one pass over the ids); an invalid id quarantines the constraint and is reported in `PhysicsFrame`; fix the stale comment | M2 |
| F7 | risk (abort) | A panic inside the detached BVH task goes to rayon's panic handler (abort by default); the join side then `expect`s "the deferred BVH optimization task died" | `solve.rs:92-97`; `mod.rs:138-140` | E3: a `join` branch; a panic is `JobError::Panicked` → `PhysicsError::TaskPanicked` and the old tree is kept | M1 |
| F8 | bug | Disabling a rigid body does not propagate to the multibody joints attached to it (two FIXMEs) | `pipeline/user_changes.rs:51, 165` | Propagate in `handle_user_changes_to_rigid_bodies`, with a regression test (disabled link inside an articulated chain) | M2 |
| F9 | bug (silent) | The coupled-axes (distance) limit ignores its **min** limit: a rope/spring joint with a minimum length behaves as if it had none | `solver/joint_constraint/joint_constraint_helper.rs:244` | Implement the min side (one more unilateral row), or reject `min > 0` with an error until then | M2 |
| F10 | risk (determinism) | User hooks (`PhysicsHooks`) run on worker threads during the parallel narrow phase; a hook with side effects becomes order-dependent | `narrow_phase/contacts.rs:186-265` | Document hooks as pure; give them a deterministic, per-pair context; the `unsync-callbacks` path (hooks on the calling thread) stays as the option for hooks that are not | M3 |
| F11 | risk (perf cliff) | The solver waits for stages by spinning (E5): on a machine where the pool is busy with other components, spinning workers take the cores the straggler needs | `sync.rs:116-128` | P3 | M1 |
| F12 | debt | `simd8` and `enhanced-determinism` change results; `fast-math`-style FMA contraction is kept off only by a comment in `Cargo.toml` (`glam` note) | root `Cargo.toml` | Determinism classes are explicit (DECISIONS #8); a CI job builds with `target-cpu=native` and compares the golden hashes | M1 |
| F13 | gap (fault tolerance) | The quarantine catches only **non-finite** state. Finite divergence (an island whose energy explodes, joint anchors drifting apart, velocities of 10⁶ m/s) is not detected; nothing limits how far it spreads before it turns into NaN | `pipeline/physics_pipeline/quarantine.rs`; `substep.rs` advance | Per-island health checks and the recovery ladder of `docs/fault-tolerance.md` §3.2 (DECISIONS #36) | M2 |
| F14 | gap (fault tolerance) | The step is not transactional: a panic in the middle (solver, narrow phase, hook) leaves bodies, graphs and islands half-updated, and the caller cannot get back to a consistent world | `physics_pipeline/mod.rs` `step`; `solve.rs` | Start-of-step state of awake bodies kept; caught panic → rollback, faulting unit disabled, one retry (`fault-tolerance.md` §3.3) | M2 |
| F15 | gap (fault tolerance) | Derived structures (BVH, contact/intersection graphs, islands, solver layout) are trusted unconditionally in release builds; a maintenance bug stays forever (cf. F6). A checker exists for the islands only, in tests (`island_manager/persistent.rs:804` `assert_consistent`) | `geometry/broad_phase_bvh`, `narrow_phase`, `island_manager` | Always-on invariant checks off the hot loops; rebuild from the canonical sets when one fails (`fault-tolerance.md` §3.3) | M2 |
| F16 | gap (fault tolerance) | Growth paths allocate infallibly (`Vec::push`, `HashMap` inserts in the step); no capacity limits for pairs or contacts, so a pathological scene (10⁵ objects piled in one place) can exhaust memory or time | step workspaces; narrow phase | `try_reserve` + capacities with deterministic dropping, reported (`fault-tolerance.md` §3.5) | M2 |
| F17 | risk (speed vs determinism) | Determinism by default (DECISIONS #8) means the `enhanced-determinism` route always on: `simba/libm_force` and `parry3d/enhanced-determinism` (`crates/rapier3d/Cargo.toml:76`) replace the platform's transcendentals with `libm` everywhere, which is slower; the cost has never been measured, and `glamx` needs the same treatment | `Cargo.toml` features; parry, simba, glamx | Measure in M0 (benches with and without); if the cost matters, keep a `native-math` class with its own golden files (same machine only, like `simd8`) for games that do not need cross-platform identity | M0 |

## 3. What to speed up (without losing functionality)

Ranked by the expected effect in an engine where physics shares the pool with ECS, audio and
rendering. "Alloc-free step" is a measurable goal: a counting global allocator in a test, as
`pragma_graph/tests/alloc.rs` does, must see zero allocations in a warm step of a steady scene.

| # | What | Where | Why it should be faster | Expected effect |
|---|---|---|---|---|
| P1 | **One pool** (E1/E2) | all `rayon` sites | No oversubscription: today an engine on pragma.core runs 2×N threads on N cores during the physics step. Removing the second pool removes context switches and cache thrash | Largest, in a real engine; zero in an isolated benchmark |
| P2 | `rayon::broadcast` → `parallel_for` over 64-pair blocks | `narrow_phase/contacts.rs:240-265` | Physics no longer waits for workers busy elsewhere; idle workers join via stealing. The per-thread `Vec` of dirty edges becomes a pre-sized workspace | Removes step-time spikes under load |
| P3 | Stage waits: help-while-wait, then park | `staged_island_solver/sync.rs:107-130` | A waiting worker runs other pool tasks (audio, ECS) instead of spinning; with the completion-gated design, a non-scheduled worker's share is already stolen, so this cannot deadlock | Frees cores for other components during the solve |
| P4 | **Alloc-free steady-state step** | `init.rs:618` (`StageSync::new` builds a `Vec` of cursors every step); `contacts.rs:100, 218, 247, 260, 266, 295` (channel + per-thread `Vec`s + `collect` every step); `solve.rs:83-104` (channel + spawn every step); `solve.rs:278-292` (`observations` per chunk + `collect`); `substep.rs:185-222` | Reuse workspaces owned by the pipeline; reset in place | A few µs per step and no allocator contention between components |
| P5 | Deferred BVH optimization as a `join` branch | `solve.rs:83-104` | Same overlap with the narrow phase and the solver, without a detached task, a channel and an allocation | Small; mostly F7 |
| P6 | Events into flat per-step buffers | `event_handler.rs`, `contacts.rs` `apply_pair_transitions`, `emit_contact_force_events` | One `push` per event into a pre-sized `Vec`, sorted once; no virtual call and no channel send per event | Matters with many contacts (audio needs persist events for every touching pair) |
| P7 | Deterministic sets without `IndexSet` | F2 sites | `Vec` + sort + dedup over a few hundred handles beats hashing and gives a fixed order | Makes determinism free |
| P8 | Batch ray queries: packets of ≤ 64 coherent rays, BVH traversal shared per packet, chunks over `parallel_for` | new, `query_pipeline.rs` | Audio casts ~256 emitters × 1–64 rays per tick; one traversal per packet instead of per ray | Several × for audio's occlusion (measure in M4) |
| P9 | Broad-phase pair set | `broad_phase_bvh/mod.rs:34` (`HashMap<(ColliderHandle, ColliderHandle), u32>`), `update.rs:359, 418, 591` | `pair_adjacency` already lists the pairs of each collider; a lookup in a short sorted per-collider list may beat a hash of two handles | To measure; keep only if the bench shows it |
| P10 | Release profile `lto = "thin"`, `codegen-units = 1` | root `Cargo.toml` (commented out today) | The ecosystem's release profile; the solver is one hot crate | Typically 5–15 % on a solver-bound scene |
| P11 | Large worlds without the f64 build | `crates/*-f64` | f64 halves the SIMD lanes. Most games need large coordinates, not f64 dynamics: f32 simulation in regions + origin rebasing, exposed as `DIsometry3` at the API (`relative_to`) | Up to 2× for large-world games that use f64 today; f64 stays for robotics |
| P12 | Per-step hash maps in the soft-body contact path | `narrow_phase/soft_contacts/soft_contacts_classify.rs:140, 247, 349` (a `HashMap<u32, bool>` built per soft/rigid pair per step); `soft_contact_assembly_body_contacts.rs:212, 220` (two `HashMap`s and a `Vec` allocated **per manifold**) | The keys are dense vertex/feature indices of one mesh: a reusable dense array with a per-step stamp (or a sorted `Vec`) gives the same lookups without hashing or allocating; the maps are used as lookups, so results are unchanged (to be confirmed by the golden hashes) | Scales with soft contacts; also part of P4 (alloc-free) |
| P13 | Remap hash maps on collider removal | `narrow_phase/pair_management.rs:36-37` (the code's own `TODO: avoid these hash-maps`) | Two `HashMap`s per removal batch to follow the graphs' swap-remove; a pre-sized remap workspace or removal in descending index order needs none | Spikes when many colliders are removed at once (projectiles, debris) |
| P14 | Static dispatch of the default contact dispatcher | `geometry/narrow_phase/mod.rs:333` (`Arc<dyn PersistentQueryDispatcher>`) | One virtual call per pair per step and no inlining across it; a generic parameter with the default dispatcher (dyn kept as an option for custom dispatchers) lets the shape-pair match inline | Small per pair; measurable with many cheap pairs (spheres, boxes). Keep only if the bench shows it |
| P15 | Profile-guided optimization (PGO) of release builds | build | The scene suite of M0 is a ready training set; PGO changes code layout and inlining, not semantics (no fast-math), so the golden hashes must stay identical | Typically 5–15 % on branchy code (narrow phase, BVH) on top of P10 |
| P16 | Skip work nobody reads | event and force computations; `contact_force_events`, debug data | Contact-force totals, persist events and per-contact data are computed only for pairs and worlds whose `ActiveEvents` ask for them (already partly so); audio's subscriptions become flags, not "compute everything" | Proportional to the number of pairs without listeners |
| P17 | Cheaper fault checks | `fault-tolerance.md` §3.2 | The new health checks run inside the existing advance pass over awake bodies (data already in cache), energy per island summed in the same loop; invariant checks once per structure rebuild, not per iteration | Keeps fault tolerance under ~1 % of the step (bench gate) |

P12–P17 were added on the second review (2026-12-08); like the others, each is accepted only if
the bench shows the gain and the golden hashes stay identical.

What is **not** proposed: rewriting the solver, the BVH or parry. The staged solver is already
the fork's strongest part; it is adapted (executor, determinism, soundness), not replaced.

## 4. Scope: keep, move, drop

| Part | Proposal | Why |
|---|---|---|
| Rigid bodies, colliders, joints, multibodies, CCD, islands, quarantine | **Keep** (core) | The base set audio's contract and any game needs |
| Kinematic character controller, PD/PID controllers (`src/control`) | **Keep**, feature `control` | Games need them; no extra dependency |
| Ray-cast vehicle (`src/control`) | **Removed** (DECISIONS #51); vehicles are a plugin | Domain code; kept in the history as the vehicles plugin's starting point |
| Soft bodies, plasticity, tearing, clusters | **Keep**, in scope from M1 (DECISIONS #22); always built today, a `soft-bodies` feature (default on) in M2 so games can leave them out (#49, #54) | Audio's "advanced solvers enabled only where needed" (audio DECISIONS #41) |
| FEM solver | Keep behind `fem`, marked experimental | As today |
| `debug-render` | Keep the line/point output (no renderer dependency); drawing goes to pragma.component-renderer | Renderer-agnostic already |
| URDF / MJCF / mesh loaders | **Move** to their own crates in the workspace at a higher layer, publish later | Robotics, not games; they pull `roxmltree`, `urdf-rs`, `mesh-loader` |
| `src_testbed` (kiss3d + egui) and `examples*` | **Removed** (DECISIONS #17); a headless scene runner replaces them for tests and benches; a visual testbed later on pragma.component-renderer | `kiss3d` is not an ecosystem dependency; the examples build only on the testbed |
| `bindings/c`, `python`, `typescript`, `bevy_rapier` | **Removed** (DECISIONS #20) | Not part of the pragma engine; each had its own toolchain and CI |
| `website` | **Removed** (DECISIONS #17) | Rapier's user guide; its non-Rust pages pointed at the removed bindings |
| 2D and 3D, f32 and f64 | **Keep** all four builds (DECISIONS #21) | The owner's decision |
| `serde-serialize` | Keep, it is how snapshots and replays work | Audio N2, network replays |
