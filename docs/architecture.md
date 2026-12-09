# Continuum architecture

Status: **design (M0)**. Nothing here is implemented; the code in `src/` is still the Rapier fork
at `475caa3`. This document covers the core (M0–M7); GPU acceleration and the additional solvers
(aerodynamics, hydrodynamics, atmosphere and the rest) are in [solvers.md](solvers.md).
The reasons are in [DECISIONS.md](../DECISIONS.md) (proposed), the findings that
drive them in [audit.md](audit.md), the order of work in [roadmap.md](roadmap.md).

## 1. Place in the stack

```
game / engine            fixed-step loop, gameplay, ECS systems
pragma_physics_graph     physics tasks and resources on the frame graph      <- this repository
pragma_physics3d/2d      the engine (the Rapier fork, adapted)               <- this repository
parry                    shapes, collision algorithms, BVH (external, pinned)
pragma_core (1.x)        thread pool, frame graph            pragma_math   vectors, rotations, poses
```

Physics owns no threads (DECISIONS #5). The engine creates the `pragma_core::ThreadPool`; physics
runs its step as tasks of that pool, inside the frame graph. Audio, AI and the renderer read the
physics world and its per-step events through graph resources, after the step, never during it.

## 2. Workspace and layers (DECISIONS #4, #44)

```
L5  physics_scenes, benches, tools                headless runner, golden hashes   (publish = false)
L4  pragma_physics        facade: re-exports, one feature per solver, pragma_core, pragma_math; prelude
L3  pragma_physics_graph  FrameGraph tasks, PhysicsWorld / PhysicsFrame resources, fixed step
L2  solver crates                                  (solvers.md §6)
L1  pragma_physics_framework  Solver, FieldSampler, force accumulator, body proxies, StepStage,
                              plugin services (plugin-services.md)
    pragma_physics_gpu        kernels on pragma_rhi
L0  pragma_physics3d      engine, dim3 + f32      ┐
    pragma_physics2d      engine, dim2 + f32      ├ one source: src/, built per dimension/precision
    pragma_physics3d_f64  engine, dim3 + f64      │
    pragma_physics2d_f64  engine, dim2 + f64      ┘
```

`layers.toml` lists the layers, the `unsafe` budget (L0 only, per file) and the lint ratchet
(DECISIONS #12, #13); `tools/audit_workspace.py` checks them, as in pragma.core.

Features of the engine crates (the **target** set; today's features differ, see below):

| Feature | Default | Enables |
|---|---|---|
| `std` | ✅ | std (the pool executor needs it); without it: `alloc` + the serial executor |
| `parallel` | ✅ | the `pragma_core` executor (otherwise only `Serial`) |
| `control` | ✅ | kinematic character controller, PD/PID controllers (the ray-cast vehicle is removed: vehicles are a plugin, DECISIONS #51) |
| `soft-bodies` | ✅ | soft bodies, plasticity, tearing, clusters — **not a feature today** (always built); made a feature in M2 so a game can leave them out (DECISIONS #49, #54) |
| one per solver | — | `atmosphere`, `wind`, `aero`, `hydro`, … and `gpu`, on the facade; a switched-off solver is not compiled ([solvers.md](solvers.md) §7, DECISIONS #54) |
| `fem` | — | experimental FEM solver (exists today) |
| `serde` | — | snapshots and replays (named `serde-serialize` today; renamed in M0) |
| `debug-render` | — | line/point output for a debug renderer |
| `simd8` | — | 8-lane solver: a separate determinism class (DECISIONS #8) |
| `puffin` | — | profiler scopes (as pragma.core) |

`enhanced-determinism` is gone: determinism is the default (DECISIONS #8).

Today's features, mapped to the target set in M0 together with the crate rename:

- `control` does not exist yet: the `control` module is always built.
- `parallel` exists but is off by default (`default = ["dim3", "f32", "std"]`).
- `serde-serialize` becomes `serde`; `profiler` (internal timings through `web-time`) becomes
  `puffin`.
- `block-solver` (an experimental 2×2 block contact solve, off) stays opt-in and is its own
  determinism class, like `simd8`.
- `unsync-callbacks` stays: it runs hooks on the calling thread, for hooks that are not pure (audit F10).
- `bytemuck` stays opt-in: `NoUninit` derives on plain data types such as `InteractionGroups`.
- Development switches (`debug-disable-legitimate-fe-exceptions`, `dev-remove-slow-accessors`,
  `solver-bounds-checks`) stay unpublished: they are not part of the public feature set.

## 3. The step

### 3.1 Executor (DECISIONS #5)

```rust
// Crate-private. Generic, monomorphized: no virtual call in the solver's loops.
pub(crate) trait StepExecutor: Sync {
    fn num_workers(&self) -> usize;
    fn join<A, B>(&self, a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> Result<(A, B), PhysicsError>;
    fn parallel_for(&self, len: usize, grain: Grain, f: impl Fn(Range<usize>) + Sync) -> Result<(), PhysicsError>;
    fn parallel_reduce<T: Send>(&self, len: usize, grain: Grain, map: impl Fn(Range<usize>) -> T + Sync,
                                reduce: impl Fn(T, T) -> T + Sync) -> Result<T, PhysicsError>;
    fn scope<R>(&self, f: impl FnOnce(&Scope<'_>) -> R) -> Result<R, PhysicsError>;
    fn wait_until(&self, done: impl Fn() -> bool);   // help-while-wait, then park
}
```

- `Serial`: every call runs inline; `wait_until` checks the condition and reports a broken invariant as an error (`debug_assert` in tests), never a panic, (a single worker never
  waits on another). This is the path Miri runs.
- `Pool<'a>(&'a pragma_core::ThreadPool)`: `parallel_for`/`parallel_reduce` map to pragma.core's
  (its `Grain::Auto` split depends on the length only, so reductions are reproducible); `join` and
  `scope` are pragma.core's (panics → `JobError::Panicked` → `PhysicsError::TaskPanicked`);
  `wait_until` spins briefly, then runs other pool jobs, then parks.
- **Work splits never use `num_workers`.** It only decides how many solver workers to start;
  stage batch sizes, chunking and the reduction tree come from the data (audit F1).

The ~30 `rayon` calls (19 files) map onto five executor calls: `par_iter`/`par_chunks` → `parallel_for` or
`parallel_reduce`; `broadcast` → `parallel_for` over 64-element blocks; `in_place_scope` + `spawn`
(staged solver workers) → `scope`; `rayon::spawn` + channel (deferred BVH) → `join`.

### 3.2 Stages of one step

```
 user commands ─► user changes ─► broad phase ─┬─► narrow phase ─► islands ─► staged solver ─► CCD ─► advance ─► events
 (queued, pre)   (quarantine)    (BVH update)  └─► BVH optimize (join branch, until the solver ends) ─────────┘
```

Unchanged from the fork in content; what changes is how each stage runs. Plugins (vehicles,
active characters) can add an in-step stage (`StepStage`, DECISIONS #45, #52) before the solver, substepped where needed,
so their forces act in the same step ([plugin services](plugin-services.md) §3):

| Stage | Today | Target |
|---|---|---|
| User changes | wake-ups and joins drained from hash sets | sorted `Vec` + dedup (DECISIONS #8) |
| Broad phase | parallel refit/traversal via `parry/parallel` (rayon) | parry's serial traversal split into subtrees by the executor, or parry's parallel feature on top of the same executor (to be decided by the M1 bench) |
| BVH optimize | detached `rayon::spawn`, channel | `join` branch next to narrow phase + solver |
| Narrow phase | `rayon::broadcast`, channel of transitions | `parallel_for` over 64-pair blocks; per-block transition buffers merged and sorted |
| Solver | `in_place_scope` + spinning `StageSync` | `scope` + `StageSync` waiting through `wait_until` |
| Events | callbacks + `mpsc` | per-block buffers → sorted `PhysicsFrame` (§5) |

**Allocation-free steady state.** Every per-step buffer (stage cursors, transitions, dirty edges,
sleep observations, event buffers) is a workspace owned by the pipeline and reset in place. A
counting allocator test asserts zero allocations in a warm step of a steady scene (audit P4).

### 3.3 Fixed step and interpolation (`pragma_physics_graph`)

The game tick and the physics step are decoupled: `physics.step` keeps an accumulator and runs
`n = floor(acc / dt)` steps (bounded by `max_steps_per_tick`; in `SameMachine` and `Local` worlds
the rest is dropped with a counter in `PhysicsFrame`). In `Strict` worlds (DECISIONS #46, #47)
nothing is dropped: the step index is the clock, every command carries the step it applies to, and
catching up or slowing down is the network layer's decision. After the last step it keeps the previous and current poses of bodies flagged
`INTERPOLATE`, so rendering and audio interpolate with `alpha = acc / dt` (`Isometry3::interpolate`
from pragma_math).

## 4. On the frame graph (DECISIONS #6)

```
physics.pre ─► physics.step ─► physics.events ─┬─► audio.physics ─► …
(commands)     (PhysicsWorld)  (PhysicsFrame)  ├─► ecs.physics_writeback (poses → transforms)
                                               └─► gameplay systems that read events / query
```

| Resource | Written by | Read by |
|---|---|---|
| `PhysicsCommands` | gameplay systems (queue: spawn, despawn, forces, impulses, kinematic targets) | `physics.pre` |
| `PhysicsWorld` | `physics.pre`, `physics.step` | any task after `physics.events` (queries are `&self`) |
| `PhysicsFrame` | `physics.events` | audio, gameplay, network |
| `PhysicsSnapshot` | `physics.events`, on request (`snapshot_period`) | background jobs (audio reflections, AI) |

Queries during the read phase are `&PhysicsWorld`, so the graph runs every reader in parallel.
Writes from gameplay go through `PhysicsCommands` and are applied at the next `physics.pre`: no
task writes `PhysicsWorld` except physics itself, so the graph has no ambiguity to report.

## 5. Events (DECISIONS #9)

```rust
pub struct PhysicsFrame {
    pub step_index: u64,
    pub steps: u32,                         // steps run this tick
    pub contacts: Vec<ContactEvent>,        // sorted by (collider1, collider2), then phase
    pub intersections: Vec<IntersectionEvent>,
    pub structural: Vec<StructuralEvent>,   // joint broken / load, soft-body tear
    pub geometry_version: u64,              // bumps on static geometry changes (audio N10)
    pub bodies: Vec<BodyState>,             // INTERPOLATE / tracked bodies: prev + current pose, velocities
    pub quarantined: Vec<QuarantineEntry>,  // non-finite state neutralized this tick
    pub health: PhysicsHealth,              // faults, recoveries, desync_risk (fault-tolerance.md §5)
    pub capabilities: PhysicsCapabilities,  // active solvers and levels (solvers.md §5)
    pub state_hash: u64,                    // per-step hash: golden tests, network desync detection
    // + sections registered by plugins: their events and telemetry (plugin-services.md §3)
}

pub struct ContactEvent {
    pub phase: ContactPhase,                // Begin | Persist | End
    pub colliders: [ColliderHandle; 2],
    pub bodies: [Option<RigidBodyHandle>; 2],
    pub materials: [MaterialId; 2],
    pub points: ArrayVec<ContactPoint, 4>,  // world space, per point: position, depth, impulse
    pub normal: Vector,                     // from collider 0 to collider 1
    pub normal_impulse: Real,               // summed over the tick's steps
    pub normal_velocity: Real,              // approach speed at Begin
    pub slip_velocity: Vector,
    pub relative_angular_velocity: Vector,
    pub time_in_tick: Real,                 // sub-step time of Begin (audio N5 "time inside the step")
}
```

Recorded only for colliders whose `ActiveEvents` ask for it (contact `BEGIN_END`, `PERSIST`,
`FORCES`), so a world that asks for nothing pays nothing. Workers write into per-block buffers;
`physics.events` concatenates them in block order and sorts — the order is the same on any number
of workers. The old `EventHandler` trait survives one release as an adapter that replays a
`PhysicsFrame`.

## 6. Queries (DECISIONS #10)

- **Single queries** as today (`cast_ray`, `cast_shape`, `intersect_*`, `project_point`), on
  `&PhysicsWorld` with a `QueryFilter`.
- **Batches:** `cast_rays(&RayBatch, &QueryFilter, &mut HitBatch)` — ≤ 64 rays, one BVH traversal
  per batch with a per-ray active mask; ties broken by collider handle, then sub-shape index. The
  caller parallelizes over batches with its own `parallel_for`.
- **Snapshots:** `PhysicsWorld::snapshot() -> PhysicsSnapshot` — `Arc`-shared static BVH and
  shapes (rebuilt only when `geometry_version` changes) plus the dynamic colliders' poses and
  AABBs copied into a small BVH. `PhysicsSnapshot: Send + Sync + 'static`, same query API.
- **Batch shape casts** (DECISIONS #48): spheres, capsules, cylinders, ≤ 64 per batch, with an
  exclusion set for the caster's own colliders (e.g. a vehicle plugin's wheels, a character plugin's probes).
- **Filter flags:** `ACOUSTIC` (and `ACOUSTIC_PARTIAL` for thin shapes) on colliders; a query
  filter selects them (audio N3).

## 7. Determinism (DECISIONS #8)

| Source of divergence | Rule |
|---|---|
| Work split | from data size only; `num_workers` never changes a chunk boundary |
| Reductions | fixed tree over chunks in index order |
| Containers | no iteration over hash maps/sets in the step; sorted `Vec`s or index order |
| Events | sorted by handles before they leave the step |
| Floating point | no FMA contraction (no `fast-math` anywhere in the graph), `libm` transcendentals, exact parry/nalgebra/glamx pins |
| Hooks | documented pure; called with per-pair context; side effects are the user's responsibility (or `unsync-callbacks`) |

CI: the scene suite hashes the world state every step; the hashes must equal the golden file on
1, 2, 4 and N workers, Windows and Linux, debug and release, with and without
`target-cpu=native`. `simd8` has its own golden file.

## 8. Reliability

Fault tolerance is mandatory (DECISIONS #36); the full design is in
[fault-tolerance.md](fault-tolerance.md): guarantees FT1–FT8, divergence detection and recovery,
the step as a transaction, deterministic degradation (#37), GPU fallbacks, checkpoints and replay.

- **Errors:** `PhysicsError` (`#[non_exhaustive]`): `InvalidHandle`, `InvalidParent`,
  `OutOfMemory`, `TaskPanicked`, `InvalidJointLimits`, … Public mutating calls return `Result`.
- **Handles:** per-slot generation, exhausted slots retired (audit F4).
- **Non-finite state:** the fork's `Quarantine` stays and is reported in `PhysicsFrame`.
- **`unsafe`:** budgeted per file; Miri on the serial path; loom model of `StageSync`; always-on
  solver-id validation (audit F3, F6).
- **Tests:** unit, property tests against simple oracles (broad phase vs brute force, BVH vs
  linear scan, event phases vs a naive contact tracker), golden hashes, fuzzing of the command
  queue (random spawn/despawn/joint/force sequences must never panic, never produce non-finite
  state outside the quarantine).
