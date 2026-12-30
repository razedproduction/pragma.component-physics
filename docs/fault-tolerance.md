# Fault tolerance

Status: **design**. Decisions: [DECISIONS.md](../DECISIONS.md) #36, #37, #46, #52. Applies to the core, every
additional solver ([solvers.md](solvers.md)) and every extension a plugin registers ([plugin-services.md](plugin-services.md)).

Fault tolerance is a **mandatory property of every pragma component** (owner, 2026-12-08). For
physics it means: **no fault in one body, island, solver, task or device stops the world, corrupts
memory or breaks determinism; every fault is contained, recovered or degraded, and reported.** The
rule belongs in pragma.core's ecosystem rules as well; this document is the physics part of it.

## 1. Guarantees

| ID | Guarantee |
|---|---|
| FT1 | **No panic leaves the step.** First line: no panics by construction (lints `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` driven to zero in the step, DECISIONS #12). Second line: a panic inside a task is caught by the executor and becomes `PhysicsError::TaskPanicked` with the step rolled back (§3.3). Public calls return `Result<_, PhysicsError>`. Limits, stated rather than hidden: catching needs `std` and `panic = "unwind"` (with `panic = "abort"` or the `no_std` serial executor only the first line holds); allocation failure inside an infallible API of a dependency aborts in Rust, which the capacities of §3.5 make unlikely but cannot exclude. |
| FT2 | **No undefined behaviour on any input.** Invalid input is an error, never UB or a silent wrong result (audit F3, F5, F6). |
| FT3 | **State stays finite and bounded.** Non-finite values are quarantined (exists today); finite but divergent motion is detected and recovered (§3.2). |
| FT4 | **Containment.** A fault is confined to the smallest unit that holds it: body → island → solver or plugin extension → world. Other islands and solvers step normally. |
| FT5 | **Deterministic recovery where the fault is deterministic.** Faults caused by the inputs (bad input, numerical divergence, a panic that the same inputs reproduce) are detected by thresholds on simulation state only and recover identically on 1 and N workers and on every replay or peer (tier A, DECISIONS #8, #25). Faults local to one machine (allocation failure, time overrun, GPU loss, a panic that is not reproducible) recover locally; in `Strict` worlds they set `desync_risk` so the network layer resyncs from a checkpoint (DECISIONS #46). |
| FT6 | **Graceful degradation instead of failure** for resource faults: time budget, memory, GPU loss (§3.4–§3.6). |
| FT7 | **Everything is reported.** `PhysicsHealth` in `PhysicsFrame` lists every fault, its unit, the recovery taken and counters; `tracing` events carry the details. Nothing is fixed silently. |
| FT8 | **Recoverable state.** The world can be checkpointed and restored, and because the step is deterministic, a checkpoint plus the command log reproduces every input-determined fault exactly in `Strict` and `SameMachine` worlds (§4); machine-local faults and `Local` worlds are reproduced only as far as their recorded `PhysicsHealth` allows. |

## 2. Fault model

| Class | Examples | Where caught |
|---|---|---|
| Bad input | NaN or infinite pose/velocity/force; invalid or stale handle; zero, negative or absurd mass, inertia or scale; degenerate shapes (zero-size, NaN vertices, non-manifold meshes); joint limits with `min > max`; time step ≤ 0 or huge | API boundary (`PhysicsCommands` application in `physics.pre`), asset loading |
| Numerical | non-finite state; energy blow-up of an island; velocities beyond physical sense; joint drift (separated anchors); deep interpenetration; ill-conditioned constraints (mass ratios > 10⁶) | per-island checks at the end of the solve |
| Software | panic in a task, in a user hook or in a solver; broken internal invariant (stale solver id, graph index out of range) | executor, invariant checks |
| Resource | step over its time budget; accumulator "spiral of death"; allocation failure; contact or pair count beyond capacity | pipeline, fixed-step loop, workspaces |
| Device | GPU device lost, readback timeout, shader/pipeline creation failure, out of GPU memory | GPU solver runtime (DECISIONS #24) |
| External | the process dies or a component restarts; a desync is reported by the network layer | checkpoints and command log |

## 3. Mechanisms

### 3.1 Input validation and sanitizing

- Every command is validated when it is applied; an invalid command is **rejected with an error**
  for that command only (the rest of the queue applies). Errors are returned to the caller of a
  direct call and listed in `PhysicsHealth` for queued commands.
- Policies per world (`InputPolicy`): `Reject` (default) or `Sanitize` (clamp mass/inertia/scale
  to a valid range, drop non-finite forces) for games that feed physics from untrusted sources (mods,
  network). Both are deterministic.
- Assets (meshes, convex hulls, heightfields, soft-body meshes, and plugin assets through their registered validators) are validated at
  load: non-finite vertices, degenerate triangles, inverted volumes are repaired where unambiguous,
  otherwise rejected with the reason.

### 3.2 Numerical health per island

At the end of each island's solve, a cheap pass over its bodies (already touched by the advance):

- **non-finite** → the existing quarantine (body, collider, soft body);
- **velocity bounds**: linear and angular speed above per-world limits (`max_linear_speed`,
  default far above any game use) → clamped, counted;
- **energy check**: kinetic energy of the island compared with the previous step plus the work of
  external forces and impulses applied this step; growth beyond a factor (default 2× and an absolute
  floor) on two consecutive steps marks the island **divergent**;
- **joint error**: anchor separation or limit violation beyond a tolerance relative to the body
  size;
- **penetration**: depth beyond a fraction of the smaller shape → depenetration velocity capped
  (exists as `max_corrective_velocity`) and counted.

**Recovery ladder** for a divergent island, each step deterministic and reported:

1. re-solve the island from its start-of-step state with more iterations and one more substep;
2. if still divergent: roll it back to the start-of-step state with velocities damped;
3. if divergent again next step: put the island to sleep and quarantine its worst bodies (largest
   energy contribution), report them; the game can re-enable them.

The start-of-step state of awake bodies is kept anyway (CCD, interpolation, quarantine's "last
valid pose"), so rollback needs no extra copies of sleeping bodies.

### 3.3 The step as a transaction

- A step either completes or is rolled back as a whole: before the solve, the pipeline keeps the
  start-of-step poses and velocities of awake bodies and the generation of every derived structure.
- On `TaskPanicked` (solver, narrow phase, BVH, hook, additional solver): the panic is caught by
  the executor (`JobError::Panicked`), the world returns to the start-of-step state, the faulting
  unit is identified (task → island or solver), disabled for the next step and reported, and the
  step is retried once without it. A second failure returns the error to the caller with the world
  in its start-of-step state.
- **Derived structures are rebuildable** (the fork already has a consistency checker for the
  persistent islands, `IslandManager::assert_consistent`, used in tests; it becomes the model for
  the always-on checks): broad-phase BVH, narrow-phase graphs, islands, solver
  layouts and contact caches are functions of the canonical sets (bodies, colliders, joints). When
  an invariant check fails (always-on, off the hot loops: audit F6), the structure is rebuilt from
  the canonical sets instead of trusting it; the rebuild is deterministic.
- User hooks that panic are disabled for that pair or world and reported (audit F10).

### 3.4 Time budget without breaking determinism

- **`Strict` and `SameMachine` worlds (DECISIONS #46): no wall-clock decisions.** Where the developer switched the automatic ladder on (off by default, DECISIONS #68), quality levels and LOD are
  chosen from **work counts** (awake bodies, pairs, constraints, particles) against fixed limits, or
  set by the game/server and replicated as commands. The same inputs give the same levels on every
  peer.
- **Wall-clock budgets** (DECISIONS #28, #68) drive levels only where the ladder is on, and only in `Local` worlds (no replays) and for
  tier C solvers.
- **Fixed-step loop**: at most `max_steps_per_tick` steps per frame; in `SameMachine` and `Local`
  worlds the remaining time is dropped and counted (architecture §3.3), so a slow frame cannot
  snowball. In `Strict` worlds no time is dropped (DECISIONS #47): the network layer slows the game
  or resyncs.
- A step that exceeds its budget is never aborted half-way (that would break FT5); it is reported,
  and the next steps are degraded only where the ladder is on.

### 3.5 Memory

- All per-step workspaces are pre-sized and reused (audit P4); growth uses `try_reserve`.
  Allocation failure → `PhysicsError::OutOfMemory`, step rolled back (§3.3).
- **Capacities** per world: maximum pairs, contacts per pair and constraints per island. When a
  capacity is reached, the excess is dropped by a deterministic rule (lowest impulse/oldest first),
  reported, and the world keeps running.

### 3.6 GPU faults

- Device lost, readback timeout (more than `k` ticks late), pipeline creation failure or GPU out of
  memory → the solver switches to its **CPU fallback** at the next tick (every GPU solver has one,
  DECISIONS #24), keeps the last valid field meanwhile, and retries the GPU after a back-off.
- Tier A state never depends on the GPU (DECISIONS #25), so a device loss cannot desync a network
  game.
- pragma_rhi has to report device loss and allow re-creating resources (added to the RHI needs list,
  solvers.md §3.4).

### 3.7 Additional solvers and plugin extensions

- Each solver runs isolated as its own frame-graph task: a fault in it disables that solver (level 0)
  and its fields read as "neutral" (no wind, ambient pressure, no water), the core continues.
- Plugin extensions (in-step stages, sections, checkpoint state; DECISIONS #52): a panic, a
  non-finite write or a divergence caused by an extension rolls the step back. Physis disables
  the extension, or only the offending item when the extension reports items, retries the step,
  and reports the fault. The extension's `on_fault` hook takes the plugin's own fallback, for
  example a passive ragdoll or a driveline reset ([plugin-services.md](plugin-services.md) §3).

## 4. Checkpoints, command log, crash notes

- **Checkpoint**: a serialized, versioned world state. The fork already serializes `PhysicsWorld`
  (feature `serde-serialize`), and `tests/snapshot_roundtrip.rs` (2D and 3D) proves that a restored
  world continues **byte-identically**. What is added: a version and a checksum in the format,
  rejection of a corrupted or incompatible checkpoint with an error, and an option to store only the
  canonical sets and rebuild the derived structures on load (§3.3). A checkpoint from outside the
  process (network, disk) is untrusted input: size limits before allocating, validation of every
  handle, shape and value as for commands (§3.1). Cheap enough to take every N seconds in the background from a
  `PhysicsSnapshot` (DECISIONS #10).
- **Command log**: the applied `PhysicsCommands` per tick. Checkpoint + log = exact replay in `Strict` and `SameMachine` worlds (FT8):
  used for crash recovery, network resync and bug reproduction.
- **Crash note**: on a fatal error the facade writes the last checkpoint, the log since it and the
  `PhysicsHealth` history to a directory chosen by the game, so a fault seen by a player can be
  replayed by the developers.
- **Network desync**: the per-tick state hash (already needed for the golden tests) is exposed, so
  the network layer can detect a desync and resync from a checkpoint.

## 5. Reporting

```rust
#[non_exhaustive]
pub struct PhysicsHealth {
    pub faults: Vec<FaultReport>,      // this step: unit, class, recovery taken
    pub quarantined: QuarantineSummary,
    pub clamped_velocities: u32,
    pub rolled_back_islands: u32,
    pub dropped_contacts: u32,
    pub dropped_time: Duration,        // fixed-step loop
    pub degraded: SmallVec<[(SolverId, Level); 8]>,
    pub gpu_fallbacks: SmallVec<[SolverId; 4]>,
    pub desync_risk: bool,             // Strict worlds: a machine-local fault happened (#46)
}
```

Part of `PhysicsFrame`; the same data as `tracing` events and counters for the profiler.

## 6. Verification

Every guarantee has a test that **injects** its fault. A `fault-injection` feature (tests and CI
only, compiled out otherwise) provides injection points:

| Fault | Injection | Must hold |
|---|---|---|
| NaN/inf input | random non-finite fields in commands | FT1–FT3, FT7 |
| Divergence | a joint chain with mass ratio 10⁸, huge impulses | ladder of §3.2 runs, world finite |
| Panic | panic in a chosen task / hook / solver on a chosen step | FT1, rollback, retry, same result on 1 and N workers |
| Broken invariant | corrupted solver id or graph index | rebuild, no silent wrong result |
| Allocation failure | failing allocator after N allocations | `OutOfMemory`, world intact |
| Slow worker | a worker delayed inside a stage | same hash (determinism), no deadlock |
| GPU loss | null backend reporting device lost / timeouts | CPU fallback, tier A unchanged |
| Restart | checkpoint, drop the world, restore, replay the log | bit-identical hash |

Plus: fuzzing of the command queue (exists in the plan, M6) extended with these injections; a
nightly **soak** (hours of random scenes with injected faults, no panic, no leak, bounded memory);
Miri on the serial path; loom on `StageSync`. A fault-injection run is part of every solver's acceptance and of the plugin-services tests
(roadmap; plugin-services.md §6).
