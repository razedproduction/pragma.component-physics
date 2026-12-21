<p align="center">
<img width="160" height="160" alt="ТорнадоAsset-17@4 1x" src="https://github.com/user-attachments/assets/33538946-f3fd-4b80-94e3-ad11b9aea273" />
</p>

# Physis

[![CI](https://github.com/razedproduction/pragma.component-physics/actions/workflows/rapier-ci-build.yml/badge.svg)](https://github.com/razedproduction/pragma.component-physics/actions/workflows/rapier-ci-build.yml)
![MSRV](https://img.shields.io/badge/MSRV-1.88-orange)
![License](https://img.shields.io/badge/license-Apache--2.0-blue)

**Physis** (repository `pragma.component-physics`) is a pure-Rust 2D and 3D physics engine for game engines and
frameworks built on [pragma.core](https://github.com/razedproduction/pragma.core). It simulates
rigid bodies, joints and articulations, soft bodies and FEM, and (after 1.0) the world around
them: air, water, heat and destruction. Vehicles and active characters are separate
plugins of the pragma engine that work with it and with the other components. It is a reworked fork of
[Rapier](https://github.com/dimforge/rapier) by Dimforge.

It is built to be **fast, deterministic and fault-tolerant**: the same inputs give bit-identical
results on any number of workers and on every supported platform, and no fault in one body,
island or solver stops the world.

## The pragma ecosystem

Physis is the physics component of the **pragma** ecosystem. Every pragma component is
built on top of pragma.core and runs its work as tasks of the core's pool and frame graph, so one
engine has one scheduler. This component owns no threads.

| Component | Crate | What it is |
|---|---|---|
| [pragma.core](https://github.com/razedproduction/pragma.core) | [`pragma_core`](https://crates.io/crates/pragma_core) | Threads, jobs, the frame graph, async tasks |
| [pragma.component-ecs](https://github.com/razedproduction/pragma.component-ecs) | [`pragma_ecs`](https://crates.io/crates/pragma_ecs) | Entity Component System: systems run as frame-graph tasks |
| [pragma.component-rhi](https://github.com/razedproduction/pragma.component-rhi) | [`pragma_rhi`](https://crates.io/crates/pragma_rhi) | Render Hardware Interface (Vulkan, D3D12 via wgpu) |
| [pragma.component-renderer](https://github.com/razedproduction/pragma.component-renderer) | `pragma_renderer` | 3D and 2D renderer |
| [pragma.component-audio](https://github.com/razedproduction/pragma.component-audio) | `pragma_audio` | Spatial, physically based audio, driven by this component's events |
| **Physis** — pragma.component-physics (this repository) | `pragma_physics` | Physics: rigid and soft bodies, solvers, services for plugins |
| **Kinesis** — [pragma.plugins-vehicles](https://github.com/razedproduction/pragma.plugins-vehicles) | `pragma_vehicles` | Vehicles plugin on Physis's services |
| **Soma** — [pragma.plugins-characters](https://github.com/razedproduction/pragma.plugins-characters) | `pragma_characters` | Active characters plugin on Physis's services |

## Status

**0.0.1 — M0, foundation and design.** The audit of the fork, the decisions and the full design
are written, and the repository has been cut down to the engine: the language bindings, the
website, the testbed and the example crates are removed. The engine code itself is still the
fork's, under its `rapier*` crate names; the rework starts with the M0 baseline (golden hashes and
benchmarks of the unchanged engine) and M1 (pragma.core instead of rayon). See the
[roadmap](docs/roadmap.md), the [architecture](docs/architecture.md) and the [audit](docs/audit.md).

## Why a fork, not a dependency

Rapier is a fast, mature engine, and the fork already adds persistent islands, a quarantine for
non-finite state, soft bodies with plasticity and tearing, and an experimental FEM solver. It is
not yet a pragma component. Measured at the fork ([audit](docs/audit.md)):

- **Its own threads.** rayon in 19 files (~30 parallel calls), an own thread pool per pipeline, a
  `broadcast` that wakes every worker, spin barriers that never yield to other work. Inside a pragma
  engine that is two schedulers fighting for the same cores.
- **Panics and unchecked state.** About 140 `unwrap`/`expect`/`panic!` sites in the library, panics on invalid
  user input, a detached task whose panic aborts, one global handle generation that wraps after
  2³² removals, silent fallbacks in the solver's gathers.
- **Callbacks instead of data.** Events through `&dyn EventHandler` and channels, without the
  impulse, slip and material data that physically based audio needs; no batch or background
  queries.
- **Determinism tied to rayon.** A thread-count determinism test exists for one scene; hash-set
  drains and worker-count-dependent splits still reach the schedule.

The fork keeps the numerics, proven by golden per-step hashes of the unchanged engine, and reworks
the rest to the ecosystem's rules, milestone by milestone.

## Design at a glance

### The core (M1–M7)

- **On pragma.core.** Every parallel stage runs through a `StepExecutor` on the pragma.core pool:
  `parallel_for` over fixed blocks, `join`, `scope`, help-while-wait instead of spinning. A serial
  executor runs the same code under Miri.
- **Deterministic.** Bit-identical state on 1, 2 and N workers, debug and release, Windows and
  Linux: work splits from data size only, fixed reduction trees, sorted containers, no FMA
  contraction, `libm` transcendentals. A per-step state hash is checked against golden files in CI
  and exposed for network desync detection. Worlds run in one of three sync modes —
  **Strict** (networked, lockstep or rollback), **SameMachine** (replays on one machine), **Local**.
- **Fault-tolerant.** Typed errors where the caller decides, containment everywhere else:
  non-finite state is quarantined; a diverging island is re-solved, rolled back or put to sleep; the
  step is a transaction rolled back on a panic; derived structures are rebuilt from the canonical
  data when a check fails; time, memory and GPU faults degrade instead of failing; checkpoints plus
  the command log replay any fault exactly ([fault tolerance](docs/fault-tolerance.md)).
- **Data, not callbacks.** Contact, intersection and structural events land in a sorted
  `PhysicsFrame` with impulses, slip and relative velocities, materials and the time inside the
  step — the inputs of pragma.component-audio's contact synthesis. Allocation-free after warm-up.
- **On the frame graph.** `physics.pre` → `physics.step` → `physics.events`; gameplay writes
  through queued commands, and every reader runs in parallel after the step. A fixed step with
  interpolation.
- **Queries for real workloads.** Batch rays and batch shape casts (≤ 64 per batch, deterministic
  ties), query snapshots for background jobs (AI, acoustics), acoustic filter flags.
- **Materials.** A `MaterialId` on every collider, carried by contacts and hits, with an optional
  friction/restitution table per material pair.
- **2D and 3D, f32 and f64.** One source, four engine builds. Large worlds through `DIsometry3`
  poses and origin rebasing, without paying for f64 dynamics.

### Solvers (after 1.0)

Optional, each behind its own feature, each with quality levels 0–3, a time budget and spatial LOD
([solvers](docs/solvers.md)). They share data through fields (wind, pressure, temperature, density,
water) and a force accumulator, never by calling each other:

| Family | Solvers |
|---|---|
| Air | atmosphere (pressure, density, temperature with altitude), pressure compartments with flooding, wind field, aerodynamics (drag, lift, Magnus, panels, rotors), gas and smoke, blast waves |
| Water | hydrodynamics of bodies (buoyancy, drag, slamming), ocean (FFT and Gerstner), shallow water, particle-grid liquids |
| Heat | thermal and combustion, fire spread, phase changes (melt, freeze, boil) |
| Destruction | fracture (pre-fractured and run time), structural integrity and collapse |
| Ground and particles | granular materials, deformable terrain (ruts, craters, digging, snow), particles and debris |
| Special | force fields, orbital mechanics, rods, cables, hair and vegetation, offline modal analysis for audio |

**GPU acceleration** through [pragma_rhi](https://github.com/razedproduction/pragma.component-rhi)
for the data-parallel solvers (grids, particles, height fields), coupled one tick late through async
readback, with a CPU fallback for every GPU solver. The rigid-body core stays on the CPU.

**Only what the game uses is compiled.** Every solver, soft bodies, FEM and the GPU paths can be
switched off in the engine's settings; a switched-off solver is not built into the game, and the
results of everything else stay bit-identical.

### Plugins: vehicles and active characters

Vehicles and active characters are **separate plugins of the pragma engine** in their own
repositories, not part of this engine. They work in a pair with Physis and alongside the other
pragma components: ECS, assets, animation, input, audio, renderer and AI. Plugin loading belongs to
the pragma asset component. On the physics side, Physis gives them what they ask for
([plugin services](docs/plugin-services.md)):

- **in-step stages**, whose forces and motor targets act in the same step, with substeps;
- body state, forces at points, batch rays and shape casts with exclusion sets, contacts per link;
- multibodies with Jacobians, implicit PD motors, soft limits, breakable joints, kinematic takeover;
- materials, fields, replicated points of interest;
- plugin state in checkpoints and the state hash;
- the same determinism and fault containment as built-in code: a faulting plugin is rolled back,
  disabled and reported, and the world keeps running.

A plugin uses only the public API, and a missing service is added in a generic form, so a
third-party plugin can do whatever ours do. Plugins live in `pragma.plugins-<name>` repositories
(Kinesis in `pragma.plugins-vehicles`, Soma in `pragma.plugins-characters`). Physics solvers are not plugins: they live
only in this engine and are added by working on its code.

## Crates

Physis (Greek φύσις, "nature") is the public name; the crates keep the ecosystem's naming
(`pragma_physics*`, [DECISIONS #55](DECISIONS.md)). The target layout ([DECISIONS #44](DECISIONS.md)); today the engine crates still carry their
`rapier*` names, and the rest is design.

| Layer | Crate | What it is | When |
|---|---|---|---|
| 0 | `pragma_physics3d`, `pragma_physics2d`, `pragma_physics3d_f64`, `pragma_physics2d_f64` | The engine (one source, four builds): rigid and soft bodies, joints, CCD, queries, events | M0 rename, M1–M7 |
| 1 | `pragma_physics_framework` | `Solver`, fields, force accumulator, body proxies, in-step stages, plugin extension points | M8 |
| 1 | `pragma_physics_gpu` | GPU kernel library and SDFs on `pragma_rhi` | M9 |
| 2 | `pragma_physics_air`, `_water`, `_media`, `_thermal`, `_destruct`, `_fx`, `_fields` | Additional solvers | M8–M16 |
| 3 | `pragma_physics_graph` | Frame-graph tasks, `PhysicsWorld`, `PhysicsFrame`, fixed step | M3 |
| 4 | `pragma_physics` | Facade: features per family, re-exports `pragma_core` and `pragma_math` | M3 |
| 5 | scene runner, benches, tools | Golden hashes, benchmarks, tuning tools (`publish = false`) | M0 |

The URDF, MJCF and mesh loaders stay in the workspace as separate crates, unpublished for now.

## Building

```bash
cargo test --workspace
```

Soft bodies are always built today; the experimental FEM solver is behind a feature:

```bash
cargo test -p rapier3d --features fem
```

The target minimum supported Rust version is 1.88, the same as the rest of the ecosystem, with
the toolchain pinned to 1.99.0. Both arrive with M0; the manifest still declares 1.86. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Reliability

The rules of pragma.core, introduced with a ratchet (today's counts may only go down) and checked
in CI from M0:

> **Status.** M0 is in progress ([roadmap](docs/roadmap.md)). These rules are its target, not yet
> enforced: the workspace has no `layers.toml`, `[unsafe_budget]` or audit script, and the
> inherited Rapier code keeps its unbudgeted `unsafe` until M0 records the baseline.

- **Pure Rust.** No C/C++ compiled into the dependency tree (`cargo deny`, `tools/audit_workspace.py`).
- **No panics in the library.** `unwrap`/`expect`/`panic!`/unchecked indexing are denied by lints,
  driven to zero in the step path by M2; failures are typed `#[non_exhaustive]` errors or reported
  recoveries.
- **Budgeted `unsafe`.** Only in the engine crates and only in listed files, with exact counts, a
  `SAFETY` comment on every block, Miri on the serial path and a loom model of the solver's stage
  synchronization.
- **Golden hashes before changes.** Every change to the engine is checked against the per-step
  hashes of the unchanged engine; a change of results is a reviewed change of the golden files.
- **Bench gate.** Per-stage and per-scene benchmarks; a change slower than the gate fails CI.
- **Fault injection.** Every fault-tolerance guarantee has a test that injects its fault.
- **Layered.** Crates depend only on lower layers (`layers.toml`).

## Platforms

Windows and Linux (x86_64), tested in CI. GPU solvers run on Vulkan and D3D12 through `pragma_rhi`.

## Documentation

- [Audit of the fork](docs/audit.md): conflicts, fixes, speed-ups
- [Architecture](docs/architecture.md)
- [Fault tolerance](docs/fault-tolerance.md)
- [Solvers and GPU acceleration](docs/solvers.md)
- [Physics services for plugins](docs/plugin-services.md): what vehicles, characters and other plugins can ask for
- [Roadmap](docs/roadmap.md)
- [Decision log](DECISIONS.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)

## License

[Apache-2.0](LICENSE) © 2026 razed.production. A reworked fork of [Rapier](https://github.com/dimforge/rapier)
© Dimforge (Apache-2.0); see [NOTICE](NOTICE). Not affiliated with or endorsed by Dimforge.
