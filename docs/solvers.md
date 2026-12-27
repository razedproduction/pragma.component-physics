# Additional solvers and GPU acceleration

Status: **design**. Work on everything here starts **after the core rework** (roadmap M1–M7); the
order is in [roadmap.md](roadmap.md) (M8–M16). Decisions: [DECISIONS.md](../DECISIONS.md) #24–#30.

**Goal.** Plausible real-time simulation of almost everything a game world contains — solids,
liquids, gases, air, heat, destruction, granular matter — fast enough to run beside
rendering, audio and gameplay in one frame. "Plausible" is the contract, not engineering accuracy:
each solver is the cheapest model that looks and sounds right at game scale, with quality levels
that trade resolution for time.

## 1. The solver catalog

The owner's list: aerodynamics, hydrodynamics, atmospheric pressure. Added by this design: the
rest of the table. Legend for **Where**: CPU = runs on the pool, deterministic class A (§4);
GPU = compute on pragma_rhi with a CPU fallback at lower resolution (§3).

### 1.1 Core (already in the engine, reworked in M1–M7)

| Solver | What it covers |
|---|---|
| Rigid bodies, joints, multibodies, CCD | everything solid |
| Soft bodies (XPBD), plasticity, tearing, clusters; FEM | cloth, ropes, jelly, flesh, deformable shells |
| Kinematic character controller | player movement (vehicles and active characters are plugins, [plugin-services.md](plugin-services.md)) |

### 1.2 Air and atmosphere

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S1 | **Atmosphere** (owner) | ISA standard atmosphere: pressure, temperature, density vs altitude; humidity; global or per region; time-varying weather parameters | CPU | aero, buoyancy of gases, audio N8, thermal |
| S2 | **Pressure compartments** (added) | Graph of closed volumes (rooms, hulls, tanks, airlocks) linked by openings; gas mass and pressure per volume, flow through openings by the orifice equation; decompression, vacuum, sealed rooms, blast overpressure inside buildings. The same graph carries **liquid flooding** (ship holds, flooded corridors) | CPU | forces on doors and bodies near openings, audio (whoosh, pressure), gameplay |
| S3 | **Wind field** (added) | Global wind + local volumes (fans, vents, rotor wash, explosions) + spectral turbulence; optional coarse grid pass for wind shadows behind obstacles | CPU (coarse), GPU (dense grid) | aero, cloth, vegetation, particles, audio N8 wind |
| S4 | **Aerodynamics** (owner) | Per-body: drag and lift from shape coefficients, Magnus effect; **surface panels** for wings, sails, fins, control surfaces (lift/drag curves per panel, stall); **blade-element** rotors and propellers; ground effect | CPU | rigid bodies (forces), vehicles, projectiles |
| S5 | **Gas and smoke dynamics** (added) | Sparse Eulerian grid (stable fluids, MacCormack advection, vorticity confinement), density, temperature, buoyancy of hot gas | GPU | fire (S9), visuals, wind (S3) locally |
| S6 | **Blast waves** (added) | Explosions as a pressure front: overpressure and impulse vs distance (Friedlander), occlusion by geometry via the compartment graph (S2) and rays; impulses on bodies, breaks (S11) | CPU | rigid bodies, destruction, audio |
| S22 | **Weather** (owner) | Moist air on a coarse grid: humidity carried by the wind, clouds where the air saturates, rain and snow, convective storms, lightning events, gust fronts (§1.9) | CPU | S1, S3, S8b, S9, S14, S16, renderer clouds, audio, gameplay |
| S23 | **Planet air** (owner) | A very coarse grid over a whole planet: temperature, pressure, prevailing wind, humidity, clouds, snow and ice; day and night, seasons, climate zones; gives S22 its surroundings (§1.10) | CPU | S1, S3, S22, renderer (weather map of the planet), gameplay |

### 1.3 Water and liquids

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S7 | **Hydrodynamics of bodies** (owner) | **Buoyancy** from the submerged volume (per-triangle clipping against the water surface, or a voxel proxy), hydrodynamic drag and lift per triangle (pressure and viscous terms), slamming, planing hulls, added mass | CPU | rigid and soft bodies, vehicles (boats), audio N12 splashes |
| S8a | **Ocean** (added) | Spectral FFT waves (Phillips/JONSWAP) + Gerstner detail; a height/velocity query for S7; wakes as local height perturbations | GPU, CPU query copy | S7, renderer |
| S8b | **Shallow water** (added) | Height-field (SWE) solver on a grid: rivers, floods, dam breaks, pools filling and draining, waves hitting shores; interacts with terrain and bodies | GPU (CPU at low res) | S7, terrain, S2 flooding |
| S8c | **Particle-grid liquids** (added) | FLIP/APIC (and PBF for small splashes): pouring, splashing, filling containers, liquid in vehicles; sparse grids, narrow-band around the surface | GPU | S7 coupling, renderer (surface), audio N12 |

### 1.4 Heat, fire, phase changes (added)

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S9 | **Thermal and combustion** | Temperature per body/collider and per compartment; conduction between touching bodies, convection to air, radiation approximated; ignition temperature, fuel, burn rate, fire spread across surfaces and materials; heat source into gas (S5) and pressure (S2) | CPU (coarse), GPU (fire grid via S5) | materials, gameplay, audio |
| S10 | **Phase changes** | Melting, freezing, boiling, evaporation as material transitions: a body becomes a liquid emitter (S8c), water freezes into a static collider, a soft body hardens | CPU (rules), GPU (S8c) | all |

### 1.5 Destruction and structure (added)

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S11 | **Fracture** | Pre-fractured Voronoi pieces (authored or baked) + runtime fracture by impact energy; glue joints between pieces with break thresholds; debris LOD (small pieces become particles) | CPU, debris on GPU (S16) | audio N9, renderer |
| S12 | **Structural integrity** | Support graph of a building (pieces, connections, loads); load propagation to the ground; collapse when a support is lost | CPU | S11 |

### 1.6 Granular matter and terrain (added)

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S13 | **Granular materials** | MPM (Drucker–Prager) for sand, snow, mud, gravel in volume — the same particle-grid core as S8c | GPU | bodies (coupling), renderer |
| S14 | **Deformable terrain** | Height-field deformation: tracks, craters, digging, snow compaction; material layers; erosion by water from S8b optional | CPU/GPU | vehicles, S8b |

### 1.7 Vehicles (moved out)

| # | Solver | Model | Where |
|---|---|---|---|
| S15 | **Vehicle dynamics** | **Moved out**: a separate plugin on the physics services (DECISIONS #51, [plugin-services.md](plugin-services.md)) | — |

### 1.8 Effects, fields, special cases (added)

| # | Solver | Model | Where |
|---|---|---|---|
| S16 | **Particles and debris** | Millions of particles colliding with the world through a signed distance field (§3.3) and depth; one-way coupled; wind (S3), drag, buoyancy | GPU |
| S17 | **Force fields** | Point and planetary gravity, custom fields (vortex, attractor, magnets as dipoles), per-region gravity | CPU |
| S18 | **Orbital mechanics** | N-body gravity with a symplectic integrator, patched conics for many bodies, f64 (DECISIONS #21) | CPU |
| S19 | **Rods, hair, vegetation** | Cosserat rods (stretch, bend, twist) for cables and hair; reduced-order trees and grass bending in wind (S3) | CPU (rods), GPU (vegetation) |
| S20 | **Active ragdolls and muscles** | **Moved out**: a separate plugin on the physics services (DECISIONS #51, [plugin-services.md](plugin-services.md)) | — |
| S21 | **Modal analysis (offline)** | FEM modal analysis of shapes in the asset pipeline (audio N13) | CPU, offline tool |

### 1.9 Weather (S22, DECISIONS #59)

S1 describes the air and S3 moves it. S22 decides what the weather is: where clouds form, where it
rains, when a storm breaks. It aims at believable weather a player can fly through or shelter from,
not at a forecast.

**Model.** A horizontal grid of coarse cells (kilometres) with a few vertical layers per region.
Each step carries humidity, temperature and cloud water with the wind, condenses water where the
air is saturated, evaporates it where it is not, and lets grown clouds rain out. The air temperature
decides between rain and snow. Warm moist air under cold air starts a storm cell with an updraft,
heavy rain, a gust front and lightning. Pressure systems and fronts are inputs, authored or
generated from a seed. Storm cells are parametrized: the grid does not resolve single clouds.

**Levels** (§5):

| Level | What runs |
|---|---|
| 0 | off: S1 and S3 keep their configured values |
| 1 | authored weather: presets (clear, broken clouds, overcast, rain, snow, storm) and timed transitions, no grid |
| 2 | the grid: clouds form, drift, rain out and dissolve |
| 3 | level 2 with storm cells, lightning, gust fronts and the heat released by condensation |

The game can force the weather at any level, for a whole region or a part of it: a scripted storm
must not depend on the simulation's mood.

**Rate and determinism.** Weather changes over seconds and minutes, so the grid steps once every
fixed number of ticks, with the cells split over the ticks between. Tier A: the CPU, a seeded
generator, no wall clock. The state is part of the snapshot.

**Outputs:**

| Output | Reader |
|---|---|
| Weather parameters of a region (temperature, humidity, pressure offset) | S1, which stays the only writer of the air fields |
| Large-scale wind changes, updrafts and gust fronts | S3, which stays the only writer of the wind field |
| Precipitation field: rate and kind (rain, snow) | S8b (water source), S9 (cooling, putting fires out), S14 (snow cover), S16, audio, gameplay |
| Cloud map per region: coverage, type, density, base and top height | the renderer, as data in `PhysicsFrame`; no GPU buffer is needed at this size |
| Lightning events: time, path end points, energy | renderer, audio (thunder after the travel time of sound), S9 (ignition), gameplay |

S1 and S3 read S22's result of the previous weather step, so there is no cycle inside a tick. Every
coupling except S1 is soft: without `wind` clouds stay in place, without `shallow-water` rain leaves
no puddles, and without a renderer that draws clouds the fields still work. The renderer also draws
clouds without S22, from its own settings.

**Limits.** Fog is a cloud whose base is at the ground. Drops and flakes the player sees are
particles (S16 or the renderer), not S22. Tornadoes and hurricanes are authored volumes in S3 that
S22 can place. Smoke and gas near the player are S5. 2D games use level 1.

### 1.10 A whole planet (S23, DECISIONS #60)

Nobody can compute a planet in detail, so there are two scales. S23 keeps a rough state of all of it, and
the regions near the players have the detailed solvers. A storm can rage on one side while the other
is clear, and the storm is still there when the player comes back.

**Model.** A cube sphere with cells of some 100 km on a planet like the Earth and one to three layers: some
25,000 cells for the first version, to be set by measurement. The state is temperature, pressure, wind,
humidity, cloud water, and snow and ice on the ground. What drives it is the sun by latitude, hour and
season (from S18, or from a given orbit and tilt), the turning of the planet, the height of the ground
and where there is sea. Climate zones and trade winds may come out of that or be given as a map: the game
decides, and a given map always wins.

**Levels** (§5):

| Level | What runs |
|---|---|
| 0 | off: regions take their surroundings from settings, as in §1.9 |
| 1 | a given climate map with day, night and seasons, no grid |
| 2 | the grid |

**From the planet to a region and back.** When a region of S22 opens, it starts from the cells of S23 below it,
and S23 is its surroundings at the edges for as long as it lives: this replaces the authored pressure
systems and fronts of §1.9. While it is open, its mean values go back into those cells. When it closes, they
stay as the last of it. What a region loses in detail is lost; water and heat are not.

**The other solvers on a sphere.** Detailed regions stay flat boxes in a frame of their own on the surface, with
"up" from the planet (S17). They are small beside its radius, and a new one opens before the player leaves the old one. A region larger than
its flatness allows is an error, not a wrong result. Ocean (S8a) and shallow water (S8b) work in the same frames.

**Rate and determinism.** One step for many ticks, spread over them. Tier A: the CPU, a seeded generator, no
wall clock. The state is part of the snapshot. Time can be sped up for a planet that nobody is near.

**Outputs:** the surroundings of S22, S1 and S3; the weather map of the planet (coverage, type and density of clouds, snow and
ice) in `PhysicsFrame`, which the renderer shows from orbit and on the ground; averages for gameplay.

**Not here:** the shape of the land. Plate tectonics and erosion over ages are a generator that runs before the
game, outside Physis. S14 and S8b change the ground while playing, near the player. No forecast and no climate
science: it has to look right and stay stable for years of game time.

Out of scope: weather forecasting and scientific climate models, engineering CFD and FEA accuracy, electromagnetism beyond magnets, chemistry beyond
combustion, molecular or relativistic physics.

## 2. One framework for all solvers (DECISIONS #26)

Every additional solver is a crate **of this workspace** on top of the engine and plugs in the same
way. Solvers live only in the physics engine (DECISIONS #53): the `Solver` trait is sealed, so a
new solver is added by working on Physis's code, never by a plugin:

```rust
// Sketch.
pub trait Solver: Send + Sync {
    fn name(&self) -> &'static str;
    fn tier(&self) -> DeterminismTier;                 // §4
    fn declare(&self, access: &mut SolverAccess);      // fields and bodies it reads and writes
    fn step(&mut self, ctx: &mut SolverContext<'_>) -> Result<(), PhysicsError>;
    fn budget(&self) -> &Budget;                       // §5
}
```

Shared data between solvers goes through three channels, never by direct calls:

| Channel | What | Who writes | Who reads |
|---|---|---|---|
| **Fields** (`FieldSampler`) | scalar and vector fields at a point or over a batch: wind velocity, air pressure, temperature, density, medium (air/water/vacuum), water height and velocity, precipitation | S1, S2, S3, S5, S8, S9, S22 | S4, S7, S16, S19, audio N7/N8 (`medium_at`) |
| **Force accumulator** | forces, impulses and torques on rigid/soft bodies, written once per tick from the previous tick's state and applied in every substep of the next tick (DECISIONS #45) | S4, S6, S7, S8c, S13, S17 (plugins with in-step stages apply their forces inside the step) | the core step |
| **Body proxies** | poses, velocities, shapes and an SDF of the bodies other solvers collide with, uploaded once per step | the core step | S8, S13, S16 (GPU), S7 |

Tick order (each arrow is a frame-graph edge, so conflicts fail at `build()`):

```
fields (S1,S2,S3,S22,S23) ─► force models (S4,S6,S7,S17) ─► core step (rigid, soft, joints; plugin in-step stages)
     ─► GPU media (S5,S8,S13,S16: dispatched, read back next tick) ─► thermal/destruction (S9–S12)
     ─► events (PhysicsFrame: fluid, structural, media) ─► audio / renderer / gameplay
```

Coupling with GPU solvers is **one tick late** by design: their forces on rigid bodies are read
back asynchronously and applied in the next tick. At 60 Hz this is invisible and it keeps the CPU
step from ever waiting on the GPU.

## 3. GPU acceleration (DECISIONS #24, #25)

### 3.1 What runs on the GPU

Data-parallel, high-count, locally-coupled work: grids and particles (S5, S8, S13, S16, S3 dense,
S19 vegetation, S11 debris). **Not** the rigid-body core by default: islands of a few thousand
contacts are latency-bound, gameplay needs their result in the same tick, and their determinism
contract (class A) cannot be held across GPU vendors. A GPU rigid-body mode for massive debris
(tens of thousands of bodies, class B) is an option for M16, not the base.

### 3.2 How it runs

- Through **pragma_rhi** compute pipelines (WGSL validated by naga), recorded as frame-graph tasks;
  physics owns no device, queue or thread of its own.
- **Async:** dispatch in tick N, read back in tick N+1 (rhi's asynchronous readback); results the
  renderer needs (water surface, smoke density, particles) stay on the GPU and are shared with
  pragma.component-renderer as buffers, never read back.
- **CPU fallback** for every GPU solver: the same algorithm on the pool at reduced resolution, so a
  server, a headless test or a machine without compute still simulates (and class A gameplay can
  rely on the fallback, §4).
- A shared kernel library `pragma_physics_gpu`: radix sort, prefix scan, compaction, uniform and
  sparse grids (neighbor search, P2G/G2P), SDF generation and sampling, reductions in a fixed
  order. FLIP, MPM, SPH, smoke and SWE are built from it.

### 3.3 Collision for GPU solvers

A world **signed distance field** (sparse bricks around static geometry, rebuilt on
`geometry_version` changes) plus per-body local SDFs of dynamic proxies; particles and grid cells
collide against it. Built on the GPU from the colliders; the CPU fallback uses parry queries.

### 3.4 What pragma_rhi needs (to be added there)

| Need | Why |
|---|---|
| Large storage buffers, buffer sub-allocation, buffer aliasing between passes | grids and particle pools of 10⁶–10⁷ elements |
| Integer atomics on storage buffers (`atomicAdd`, `atomicMin/Max`, compare-exchange) | P2G scatter with fixed-point accumulation (deterministic, §4), sorting, compaction |
| Indirect dispatch | particle counts known only on the GPU |
| Async compute (a compute queue overlapping graphics, where the backend has one) | physics GPU work beside rendering |
| Timestamp queries | per-solver GPU budgets (§5) |
| Subgroup operations (optional, with fallback) | faster scans and reductions |
| Shared buffers with the renderer, without readback | water, smoke, particles drawn directly |
| Persistent readback ring with bounded latency | one-tick-late coupling |
| Shader specialization constants / pipeline variants by quality level | quality tiers without recompiling |
| Null-backend execution of compute (CPU reference) | tests and goldens without a GPU |
| Device-loss reporting, re-creation of resources, readback timeouts, fault injection in the null backend | CPU fallback on GPU faults (fault-tolerance.md §3.6) |

## 4. Determinism tiers (DECISIONS #25)

| Tier | Guarantee | Who | Use |
|---|---|---|---|
| **A — authoritative** | bit-identical across worker counts, platforms, builds (DECISIONS #8) | core, CPU solvers (S1–S4, S6, S7, S9 coarse, S11, S12, S15, S17, S18, S20, S22, S23), CPU fallbacks | gameplay, network rollback, replays |
| **B — reproducible per adapter** | identical on the same GPU + driver + build: fixed-point integer atomics instead of float atomics, sorts by key, reductions in a fixed tree | GPU media solvers (S5, S8, S13), GPU debris | single-player gameplay, replays on one machine |
| **C — visual** | none beyond plausibility | particles (S16), vegetation, debris LOD | presentation only |

Rule: tier C never writes the force accumulator; tier B writes it only in `SameMachine` and `Local`
worlds (DECISIONS #46) — a `Strict` (networked) world couples gameplay through the tier A fallback of
the same solver, and runs the GPU version for presentation.

## 5. Real time: budgets, levels, LOD (DECISIONS #28)

"Almost everything, fast" holds only with explicit budgets:

- **Budgets.** Each solver has a CPU and a GPU time budget per tick (from timestamp queries and pool
  stats). A solver over budget drops to its next quality level the next tick; under budget for a
  while, it climbs back. Same mechanism as audio's quality ladder (audio DECISIONS #19).
  **In `Strict` and `SameMachine` worlds levels never follow wall time** (DECISIONS #37, #46): they follow work counts or
  are set by the game and replicated; wall-clock budgets apply only to `Local` worlds (DECISIONS
  #46) and to tier C solvers.
- **Faults.** A solver that panics, diverges or loses its GPU is isolated: GPU → CPU fallback,
  otherwise level 0 with neutral fields; the core keeps stepping ([fault-tolerance.md](fault-tolerance.md), DECISIONS #36).
- **Levels.** Each solver defines levels 0 (off) … 3, as audio's physical sound levels do (audio
  `docs/physics.md` §1.1). Example S8: 0 none, 1 flat water plane + buoyancy, 2 FFT ocean + SWE at
  low res, 3 SWE high res + FLIP splashes.
- **Spatial LOD.** Simulation regions around points of interest (player, camera, active events):
  full resolution near, coarse far, frozen (analytic or sleeping) beyond. Sparse grids allocate
  only where something happens. In `Strict` and `SameMachine` worlds the points of interest are replicated game state,
  never a peer's own camera (DECISIONS #37).
- **Capabilities.** The engine reports which solvers and levels are active in `PhysicsFrame`
  (`PhysicsCapabilities`), which is what audio's contract expects (MEDIA, ATMOSPHERE, WIND_FIELD,
  FLUID_EVENTS, FRACTURE, SOFT_BODIES, MODAL_MODELS).

## 6. Crates and layers (DECISIONS #4, #44)

```
L4  pragma_physics            facade: one feature per solver (§7)
L3  pragma_physics_graph      frame-graph tasks for the core and every enabled solver
L2  pragma_physics_air        S1 atmosphere, S2 compartments, S3 wind, S4 aero, S6 blast, S22 weather, S23 planet air
    pragma_physics_water      S7 hydrodynamics, S8a ocean, S8b shallow water
    pragma_physics_media      S5 gas/smoke, S8c liquids, S13 granular (particle-grid core)
    pragma_physics_thermal    S9 thermal and combustion, S10 phase changes
    pragma_physics_destruct   S11 fracture, S12 structural integrity
    pragma_physics_fx         S16 particles, S19 vegetation
    pragma_physics_fields     S17 force fields, S18 orbital
L1  pragma_physics_framework  Solver, FieldSampler, force accumulator, body proxies, StepStage, plugin services
    pragma_physics_gpu        GPU kernel library on pragma_rhi; SDF
L0  pragma_physics{2d,3d}[_f64]  core engine
```

S14 (terrain) lives with S8b in `water` or its own crate once its scope is clear; S19 rods extend the core (joints and multibodies); S15 and S20 are plugins
(DECISIONS #51). S21 is a tool (`physics_tools`, unpublished).
Each solver is behind its own facade feature, and an L2 crate is compiled only when one of its solvers is on (§7); a game compiles only what it uses. L2 crates never depend
on each other: they meet through the framework (fields, force accumulator), DECISIONS #44.

## 7. Choosing solvers at build time (DECISIONS #54)

A game compiles only the solvers it uses. Every solver that is not part of the rigid-body core can
be switched off in the engine's settings, and a switched-off solver is **not compiled**: its code,
its dependencies and its GPU kernels are absent from the game's binary.

### 7.1 One Cargo feature per solver

The mechanism is Cargo features. The facade `pragma_physics` has one feature per solver and
forwards it to the crate that holds the solver. A family crate (L2) is compiled only when at least
one of its solvers is on.

| Feature | Solver | Crate | Implies |
|---|---|---|---|
| `soft-bodies` | soft bodies (XPBD), plasticity, tearing, clusters | engine (L0) | — |
| `fem` | FEM, experimental | engine (L0) | — |
| `atmosphere` | S1 | `pragma_physics_air` | — |
| `compartments` | S2 | `pragma_physics_air` | — |
| `wind` | S3 | `pragma_physics_air` | — |
| `aero` | S4 | `pragma_physics_air` | — |
| `gas` | S5 | `pragma_physics_media` | — |
| `blast` | S6 | `pragma_physics_air` | — |
| `weather` | S22 | `pragma_physics_air` | `atmosphere` |
| `planet-air` | S23 | `pragma_physics_air` | `weather` |
| `hydro` | S7 | `pragma_physics_water` | — |
| `ocean` | S8a | `pragma_physics_water` | — |
| `shallow-water` | S8b | `pragma_physics_water` | — |
| `liquids` | S8c | `pragma_physics_media` | — |
| `thermal` | S9 | `pragma_physics_thermal` | — |
| `phase-change` | S10 | `pragma_physics_thermal` | `thermal` |
| `fracture` | S11 | `pragma_physics_destruct` | — |
| `structural` | S12 | `pragma_physics_destruct` | `fracture` |
| `granular` | S13 | `pragma_physics_media` | — |
| `terrain` | S14 | its crate (§6) | — |
| `particles` | S16 | `pragma_physics_fx` | — |
| `force-fields` | S17 | `pragma_physics_fields` | — |
| `orbital` | S18 | `pragma_physics_fields` | — |
| `rods` | S19 rods, cables, hair | engine (L0) | — |
| `vegetation` | S19 vegetation | `pragma_physics_fx` | `wind` |
| `gpu` | GPU paths of the solvers above | `pragma_physics_gpu` | — |

Rules:

- **Always compiled:** the rigid-body core (bodies, colliders, joints, multibodies, CCD, islands,
  queries, events), the framework (L1) and the plugin services. Plugins rely on them.
- **"Implies" is only for hard dependencies**, where a solver cannot run without another (phase
  changes need temperatures). Couplings through fields stay soft. Without `wind`, `aero` sees still
  air; without `hydro`, `ocean` is only a surface to render and query. An absent field reads as
  neutral, as with a solver disabled at run time (fault-tolerance §3.7).
- **GPU is its own switch.** Without `gpu`, every solver builds only its CPU path: every GPU solver
  has a CPU fallback at lower resolution (DECISIONS #24). Neither `pragma_physics_gpu` nor
  `pragma_rhi` is compiled.
- **Defaults:** `std`, `parallel`, `control`, `soft-bodies`, so an existing user of the fork keeps
  what they have. Every additional solver is off by default. `all-solvers` turns them all on for
  tools and the editor.
- **S21** (offline modal analysis) is a tool, not a game feature (`physics_tools`).

### 7.2 Engine settings

Physis ships a machine-readable manifest, `solvers.toml`. It lists for every solver its ID,
name, feature, crate, implied features, the fields it reads and writes, whether it has a GPU path,
its determinism tier, the plugin services (PS-*) and audio capabilities it backs, and its 2D
support. The engine's project settings (editor, build configuration) read the manifest, show the
solvers to the developer, and turn the selection into the facade's features when the game is
built. The settings UI belongs to the engine; Physis provides the manifest and the features. CI
checks that the manifest matches the facade's `Cargo.toml`.

### 7.3 At run time

- `PhysicsCapabilities` lists the solvers compiled in and, for each, whether it is active in this
  world. A solver that is compiled in can still be switched off per world (level 0, §5).
- A plugin registration that needs a service backed by a solver that is not compiled in fails with a
  typed error naming the missing feature (plugin-services.md §3). An example is PS-14 for wind.
- Audio and gameplay read capabilities, never feature flags, so the same code works with any build.

### 7.4 Guarantees and checks

- **Switching solvers does not change results that do not use them.** The golden hashes of the core
  scene suite are identical for the minimal build and the `all-solvers` build. A solver that is
  compiled in but not added to a world costs nothing per step.
- CI builds and tests the minimal build, the default build and `all-solvers`, and builds each
  solver feature alone (`cargo hack --each-feature` on the facade), in 2D and 3D.
- `cargo tree` checks that the minimal build pulls in no family crate, no `pragma_physics_gpu` and
  no `pragma_rhi`.
- The release binary size of the minimal and the `all-solvers` scene runner is tracked as a
  benchmark.
