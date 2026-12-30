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

### 1.10 Worlds that a game makes itself

There is no solver for a whole planet (DECISIONS #62). A game that wants one, or a world of any other shape, builds it
from parts that exist for their own sake:

- **Its own gravity:** S17 takes a field from the game, a point as well as any function of the place, so "up" can differ from
  place to place.
- **Regions in frames:** the detailed solvers work in flat boxes with a frame of their own. A game may open, move and close them.
- **Its own surroundings:** what lies around a region of S22, S1 and S3 (temperature, pressure, wind, humidity, clouds) comes from
  settings or from values that the game sets each step. When a region closes, the game can read its means and keep them.

### 1.11 Surface state, electricity, penetration, mixtures, wear (DECISIONS #65)

| # | Solver | Model | Where | Feeds |
|---|---|---|---|---|
| S24 | **Surface state** | Amount of water, ice, oil, dirt and snow on a body or a part of it: soaking and drying by the passport, washing off, freezing. Changes friction of a contact | CPU | contacts, S9, S25, renderer (wet look), audio |
| S25 | **Electricity**, the electric part of S29 (DECISIONS #75) | Network of conducting bodies in contact, wires and wet surfaces: sources, resistance, current, breakers, short circuits; heat from current; discharge over a short gap; lightning as a source. No field equations | CPU | S9 (ignition), gameplay, audio, renderer (sparks) |
| S26 | **Penetration and ricochet** | A fast body or a ray with mass and speed loses energy by material, thickness and angle: stops, passes through or bounces; several layers in one step | CPU | S11, fluids and gas leaking through the hole (S2), audio, gameplay |
| S27 | **Mixtures** | Shares of a few named substances. Gases in compartments and smoke: oxygen, poisonous and burning gas. Liquids: oil on water, viscosity by temperature as in lava. One substance costs nothing extra | CPU (S2), GPU (S5, S8c) | S9 (needs oxygen, burns gas), S6, gameplay |
| S28 | **Wear** | Fatigue from repeated load, rust from wetness and time, weakening by heat, as a factor on the strength in the passport | CPU | joints, S11, S12, renderer |
| S29 | **Networks** | Shafts, pipes and wires as one network (§1.15) | CPU | joints, bodies, S9, audio, gameplay |
| S30 | **Dents** | A hit above the limit of springing back presses a rigid body in, by energy, thickness and shape; mass stays, inertia and collider follow (§1.17, DECISIONS #79) | CPU | contacts, S12, S29 (a bent pipe), renderer, audio |

Oxygen, wetness or wear are never needed to use another solver: without S27 fire always has air, without S24 all is dry.

### 1.12 Couplings (DECISIONS #66)

The couplings make multiphysics of these solvers. Each has a small scene and a test, and comes with the later of its two sides.

| From | To | What happens | Milestone |
|---|---|---|---|
| S1 air | S4 aero, S7 | thin air carries less | M8 |
| S3 wind | S4 aero, cloth | sails fill, flags move | M8 |
| S6 blast | rigid and soft bodies, S2 | bodies thrown, doors pressed | M8 |
| S29 networks | joints, bodies | an engine turns wheels, a cylinder lifts, a damper slows | M8 |
| S26 penetration | S2 compartments | a hole lets out air or lets in water | M8 |
| S8a, S8b water | S7 bodies | ships ride waves, currents carry | M10 |
| S8b shallow water | S2 | a flood fills rooms, a hull sinks | M10 |
| S22 weather | S3, S8b | gusts, puddles and rivers from rain | M10 |
| S22, S8 | S24 surface | rain and water make wet; wind and warmth dry | M10 |
| S24 surface | contacts | wet, icy and oily ground is slippery | M10 |
| bodies | S8c, S13 | splashes, sand gives way, and both push back | M11 |
| S27 mixtures | S2, S5 | gas spreads through rooms | M11 |
| S9 fire | S5, S2, S3 | smoke, pressure, rising hot air | M12 |
| S27 mixtures | S9, S6 | no oxygen, no fire; gas and a spark explode | M12 |
| S22, S24 | S9 | rain puts fire out, wet wood does not catch | M12 |
| S22 lightning | S25, S9 | a strike runs through conductors and ignites | M12 |
| S25 electricity | S9, S24 | wires grow hot; current passes through water | M12 |
| S9, S10 | S8c, bodies | ice melts to water, lava turns to stone | M12 |
| S29 networks | S9 | oil and wires grow warm; warm oil damps less | M12 |
| S26, S11 | S29 | a hit pipe leaks, a cut wire is dead | M13 |
| S9 heat | S30, soft bodies | hot steel bends, cold rubber is stiff | M13 |
| S9 heat | S11, S12 | a charred beam and hot steel carry less | M13 |
| contacts, S6 | S30 | a hit or a blast dents doors, barrels, armour | M13 |
| S6, S26 | S11 | glass breaks, walls get holes | M13 |
| S11, S12 | S2, S8b | a broken wall opens a room, a broken dam floods | M13 |
| S22, S8b | S14 terrain | snow lies, rain makes mud, water washes away | M15 |
| S3 wind | S16, S19 | leaves, trees and dust move | M15 |
| S24, S9, load | S28 wear | rust, fatigue, weakening | M16 |

**The chain scene:** lightning strikes a tree, it burns, wind drives the fire to a hut, rain slows it, a charred beam breaks and the
roof comes down. It grows with the milestones and runs whole from M13. Whatever is left out, the rest goes on.

### 1.13 The material passport (DECISIONS #64)

| Section | Values | Owner | Comes |
|---|---|---|---|
| Mechanics | density, friction, rebound, stiffness, limits of springing back and of breaking (tension and compression), stretch at break, loss of energy, hardness; by choice direction of fibres and speed of the load (DECISIONS #79) | Physis | M3 |
| Water | soaking, drying, permeability | Physis | M10 (S24) |
| Heat | conductivity, capacity, temperatures of ignition, melting and boiling, fuel | Physis | M12 (S9) |
| Electricity | conductivity dry and wet, breakdown | Physis | M12 (S25) |
| Sound | impact, scraping, absorption | pragma.component-audio | with audio |
| Look | render material, wet and charred look | pragma.component-renderer | with the engine |
| Own sections | anything a game or a solver from outside needs | their author | any time |

- **Joined by the engine.** The passport is an asset; each component gets its own section only.
- **Nothing has to be filled in.** A value that an active solver misses is a documented default, reported once per material.
- **Passport and state are apart.** All oak shares one passport. Temperature, wetness, charring and wear are stored for a body,
  and only while a solver that uses them is on.
- **Per collider or per part** of a compound, mesh or height field: an axe is wood and steel, a terrain has layers.
- **Changed while running** (DECISIONS #72): between two steps, all or nothing. Values carry name, unit and range for tools.
- **Free to change.** The shipped set names the source of each value, and can be edited, copied or left out.

### 1.14 Compartments: where they come from (DECISIONS #73)

- **By hand:** volumes and openings, for a game that wants few and exact ones.
- **Found:** a search over a grid of a chosen cell size, offline in the editor or in the background while running. Each closed space becomes
  a compartment, each narrow passage an opening. A leak is shown with its place.
- **After a break** only the surroundings of the broken wall are searched again. The amount of air and water is the same before and after.
- **Price:** the search costs, the running solver hardly: a compartment is a few numbers. Water in it is level; waves and splashes need S8c.

### 1.15 Networks (S29, DECISIONS #75)

| Domain | Pushes | Flows | Parts |
|---|---|---|---|
| Rotation | torque | turning speed | shaft, flywheel, clutch, brake, gear, differential |
| Liquid and gas | pressure | volume per second | pipe, orifice, valve, pump, tank, accumulator, cylinder |
| Electric | voltage | current | wire, switch, breaker, battery, resistor, motor |

**A damper** is a cylinder with two chambers, orifices for slow movement, a valve that opens on a hard hit, and a gas cushion. From these come its
curve of force over speed, fading when hot, and failure when it leaks.

**Levels:** 1 a curve or a ratio, no network; 2 the network; 3 with warming, leaks and gas that foams in the oil.

**The chain scene of machines:** generator, wire, motor, gear, pump, oil, cylinder, bucket of an excavator. Energy that goes in equals
work, heat and what is stored, within the tolerance of the test.

### 1.16 The buggy (DECISIONS #76)

| Part | Computed by | From |
|---|---|---|
| Frame, arms (double wishbone in front, trailing arms behind), hubs, wheels as cylinders | bodies and joints, loops solved exactly | M0 as it is today, exact in M6 |
| Tyres | cylinders, then soft bodies with gas on the rim (DECISIONS #77) | M0, M8 |
| Steering: wheel, rack, rods | rack transmission and joints | M6 |
| Springs, dampers | springs, then dampers with chambers and valves | M6, M8 |
| Engine, clutch, gears, differential, half shafts with their joints | transmissions, then the network of rotation | M6, M8 |
| Brakes | hydraulic network | M8 |
| Broken arm, leaking damper, bent rod, torn tyre | loads of joints, S11, S29 | M13 |

**Runs:** standing still for a minute, washboard, a jump, a landing on one wheel, full lock on a slope, a rollover, 100 of them at once.
Tyres also: half the pressure on sand, a stone at speed, wheels turning at 200 km/h on a stand without shaking.
**Measured:** drift of every joint, travel and force of each damper, energy, time for one buggy, equal results on 1 and N workers. A view
colours the parts by load. The same buggy with a simple suspension stands beside it, to show the price of the full one.

### 1.17 From load to dent and break (DECISIONS #79)

| Level | What happens | Cost | Comes |
|---|---|---|---|
| 1 | whole or broken, by the strength of a hit | next to nothing | M13 |
| 2 | dents in a rigid body | only at a hit | M13 |
| 3 | soft body: bends, stays bent, tears | high, while awake | exists; values of the passport from M3 |
| 4 | FEM | very high, for few parts | exists as an experiment |

- **Thickness** of shells is given, since a collider does not tell a sheet from a block.
- **Dents** have a limit in depth and in detail per body. They are part of checkpoints, and go over the network as hits, not as shapes.
- **Tests against formulas and tables:** a beam bends, a rod is stretched until it breaks, a cube is pressed, a ball falls on a sheet. For
  level 3 and 4 the same result within the stated error at half and double step and iterations.

## 2. One framework for all solvers (DECISIONS #26)

Every additional solver plugs in the same way. The solvers of this catalog are crates of this workspace. The
`Solver` trait is public (DECISIONS #63), so a game or a plugin can add a solver of its own, or replace one of
ours, without a change here:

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

**A solver from outside** has the same rights and the same rules as ours:

- It reads and writes the channels below, may declare new fields of its own, and has budgets, levels and checkpoint state.
- A field has one writer in a world. To replace a solver of ours, leave it out and register your own writer of its fields.
  Two writers without a declared order are a typed error at registration.
- Physis checks accesses and written values, isolates faults and names the solver in `PhysicsHealth`. The author answers
  for the physics and the declared tier (§4), and can check them with the harness that tests our own solvers.
- It needs no Cargo feature of ours (§7): it is compiled because the project depends on it. Who adds none pays nothing.

Shared data between solvers goes through three channels, never by direct calls:

| Channel | What | Who writes | Who reads |
|---|---|---|---|
| **Fields** (`FieldSampler`) | scalar and vector fields at a point or over a batch: wind velocity, air pressure, temperature, density, medium (air/water/vacuum), water height and velocity, precipitation | S1, S2, S3, S5, S8, S9, S22 | S4, S7, S16, S19, audio N7/N8 (`medium_at`) |
| **Force accumulator** | forces, impulses and torques on rigid/soft bodies, written once per tick from the previous tick's state and applied in every substep of the next tick (DECISIONS #45) | S4, S6, S7, S8c, S13, S17 (plugins with in-step stages apply their forces inside the step) | the core step |
| **Body proxies** | poses, velocities, shapes and an SDF of the bodies other solvers collide with, uploaded once per step | the core step | S8, S13, S16 (GPU), S7 |

Tick order (each arrow is a frame-graph edge, so conflicts fail at `build()`):

```
fields (S1,S2,S3,S22) ─► force models (S4,S6,S7,S17) ─► core step (rigid, soft, joints; plugin in-step stages)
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

- Through **pragma_rhi** compute pipelines (Slang, compiled to SPIR-V; DECISIONS #71), recorded as frame-graph tasks;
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

### 3.5 What the renderer gets (DECISIONS #70)

| Data | From | Form | Without Physis the renderer uses |
|---|---|---|---|
| Long waves, those that move bodies | S8a | list on the CPU: direction, length, height, phase; and the time | the same list from settings |
| Rivers, puddles, floods | S8b | grid: height, velocity, depth | flat water or a grid of the game |
| Splashes, poured liquids | S8c | particles on the GPU: place, velocity, substance | ordinary particles |
| Smoke and fire | S5, S9 | sparse volume on the GPU: density, temperature | an authored effect |
| Clouds | S22 | map on the CPU: coverage, type, density, base, top | a map from settings |
| Wind | S3 | grid of velocity with one value for far away | one wind for all |
| Surface state | S24, S9 | per body or part: wet, ice, snow, soot | values set by hand |
| Changed ground | S14 | changed tiles of height and layers | the ground as it is |

- **One wave.** The formula of the long waves is documented here and computed alike by S7 (also on a server without a GPU) and the
  renderer; both test against the same table of heights. Short waves and foam are looks only and move no body.
- **Two states and the time between them**, since steps and frames differ in rate.
- **One wind** for sails, trees, smoke and rain.
- **A place in `f64`** with every grid and volume, so that nothing trembles far away.
- **What is not there costs nothing.** Every input is optional, and the source of each can be the game or a solver from outside.

## 4. Determinism tiers (DECISIONS #25)

| Tier | Guarantee | Who | Use |
|---|---|---|---|
| **A — authoritative** | bit-identical across worker counts, platforms, builds (DECISIONS #8) | core, CPU solvers (S1–S4, S6, S7, S9 coarse, S11, S12, S15, S17, S18, S20, S22, S24–S26, S27 in compartments, S28, S29, S30), CPU fallbacks | gameplay, network rollback, replays |
| **B — reproducible per adapter** | identical on the same GPU + driver + build: fixed-point integer atomics instead of float atomics, sorts by key, reductions in a fixed tree | GPU media solvers (S5, S8, S13), GPU debris | single-player gameplay, replays on one machine |
| **C — visual** | none beyond plausibility | particles (S16), vegetation, debris LOD | presentation only |

Rule: tier C never writes the force accumulator; tier B writes it only in `SameMachine` and `Local`
worlds (DECISIONS #46) — a `Strict` (networked) world couples gameplay through the tier A fallback of
the same solver, and runs the GPU version for presentation.

### 4.1 Networked games: the server decides (DECISIONS #69)

| Part | On the server | On a player's machine |
|---|---|---|
| Bodies, joints, destruction, water levels, fire | computed, without a GPU | taken over, smoothed between two states |
| What the player controls | computed from the inputs, decides | predicted at once, corrected when the server differs |
| Small debris, splashes, smoke, cloth without effect on play | not computed | computed locally, at the player's own quality |

- **Changes only.** After a step the server gets the bodies that changed, with pose and velocity to a chosen precision. Sleeping bodies cost
  nothing. The network layer picks what each player needs.
- **Destruction as events.** A break is sent as which joints broke and with what impulse; pieces are known to both sides from the
  asset. Pieces made at run time are built again from the same input and seed (tier A), or sent.
- **Correction.** A body can be set back to an earlier step and computed again with the later inputs, for a few bodies and not the
  whole world.
- **Contacts for sound and looks.** The follower finds contacts itself, so that things sound and spark; they change nothing.
- **Joining late.** A checkpoint holds the whole state, already broken buildings too.

The other model stays: in a `Strict` world only inputs are sent and each machine computes the same.

## 5. Real time: budgets, levels, LOD (DECISIONS #28, #68)

- **The developer chooses the accuracy** for the hardware of the project: step and substeps, iterations, grid and particle sizes,
  distances and rate of each solver are open, and can differ per target platform. Nothing is lowered by itself.
- **We provide accuracy and speed.** Each solver has a table of its settings with the measured error against a reference (an exact
  solution, an experiment or a much finer run) and the time on named hardware.
- **Budgets.** Each solver has a CPU and a GPU time budget per tick (from timestamp queries and pool
  stats). A solver over budget is reported with its time and goes on as chosen. **Off by default:** an automatic
  ladder that drops a level over budget and climbs back later, between limits the developer sets.
  **In `Strict` and `SameMachine` worlds the ladder never follows wall time** (DECISIONS #37, #46): levels follow work counts or
  are set by the game and replicated; wall-clock budgets apply only to `Local` worlds (DECISIONS
  #46) and to tier C solvers.
- **Faults.** A solver that panics, diverges or loses its GPU is isolated: GPU → CPU fallback,
  otherwise level 0 with neutral fields; the core keeps stepping ([fault-tolerance.md](fault-tolerance.md), DECISIONS #36).
- **Levels.** Ready sets of the values above, free to change. Each solver defines levels 0 (off) … 3, as audio's physical sound levels do (audio
  `docs/physics.md` §1.1). Example S8: 0 none, 1 flat water plane + buoyancy, 2 FFT ocean + SWE at
  low res, 3 SWE high res + FLIP splashes.
- **One world, one choice.** In a `Strict` world (not where the server decides, §4.1) the settings that change its state are the same for all peers, for the weakest
  hardware the project supports. What is only seen (tier C, GPU versions for presentation) may differ from player to player.
- **Spatial LOD.** Its distances are settings too, and it can be switched off. Simulation regions around points of interest (player, camera, active events):
  full resolution near, coarse far, frozen (analytic or sleeping) beyond. Sparse grids allocate
  only where something happens. In `Strict` and `SameMachine` worlds the points of interest are replicated game state,
  never a peer's own camera (DECISIONS #37).
- **Capabilities.** The engine reports which solvers and levels are active in `PhysicsFrame`
  (`PhysicsCapabilities`), which is what audio's contract expects (MEDIA, ATMOSPHERE, WIND_FIELD,
  FLUID_EVENTS, FRACTURE, SOFT_BODIES, MODAL_MODELS).

### 5.1 Recorded simulations (DECISIONS #67)

- **Recording.** The same solvers run without budgets, with finer grids, more particles and smaller steps than a game could use,
  as long as it takes. It can be cancelled, and goes on from its last checkpoint.
- **What is stored.** Motion of bodies and pieces, shapes of soft bodies, surfaces of liquids, volumes of smoke and fire, and the
  events for audio and gameplay. Compressed to an error that the developer sets, cut in time so that parts can be streamed.
- **Playback.** Forward, backward, slower, from any time. Recorded bodies are kinematic: live bodies collide with them.
- **Hand-over.** A touched or broken piece leaves the recording with its pose, velocity and state and becomes a live body. What it
  held up follows through the support graph (S12). Smoke and liquids stay recorded; live bodies do not change them.
- **Determinism.** Playback and hand-over are tier A, also when the recording was made on a GPU: all peers read the same file.
- **Limits.** Not the quality of film tools: the models are those of §1. Long recordings of liquids and smoke are large.

## 6. Crates and layers (DECISIONS #4, #44)

```
L4  pragma_physics            facade: one feature per solver (§7)
L3  pragma_physics_graph      frame-graph tasks for the core and every enabled solver
L2  pragma_physics_air        S1 atmosphere, S2 compartments, S3 wind, S4 aero, S6 blast, S22 weather
    pragma_physics_water      S7 hydrodynamics, S8a ocean, S8b shallow water
    pragma_physics_media      S5 gas/smoke, S8c liquids, S13 granular (particle-grid core)
    pragma_physics_thermal    S9 thermal and combustion, S10 phase changes
    pragma_physics_destruct   S11 fracture, S12 structural integrity, S26 penetration, S28 wear, S30 dents
    pragma_physics_fx         S16 particles, S19 vegetation
    pragma_physics_fields     S17 force fields, S18 orbital, S24 surface state, S29 networks with S25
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
| `surface-state` | S24 | `pragma_physics_fields` | — |
| `networks` | S29 with S25 | `pragma_physics_fields` | — |
| `penetration` | S26 | `pragma_physics_destruct` | — |
| `wear` | S28 | `pragma_physics_destruct` | — |
| `dents` | S30 | `pragma_physics_destruct` | — |
| `gpu` | GPU paths of the solvers above | `pragma_physics_gpu` | — |

S27 has no feature of its own: mixtures are a setting of `compartments`, `gas` and `liquids`.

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
