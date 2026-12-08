# Vehicles

Status: **design**. Implementation is the vehicle track V1–V3, after the core rework (M7) and in
parallel with the solver milestones ([roadmap](roadmap.md)). Decisions:
[DECISIONS.md](../DECISIONS.md) #38–#43. This document supersedes S15 of [solvers.md](solvers.md).

## 0. Goal

The owner's request (2026-12-08): vehicles must **plausibly simulate** the suspension, the engine,
the wheels and the transmission with its components, **but with a choice**: most developers want
pleasant **semi-arcade** handling, not a simulator. And the choice is made **per vehicle entity,
point by point** (owner): the developer picks which components the vehicle has and which model each
of them uses; presets are optional and editable. One vehicle system covers everything from an
arcade kart to a full driving simulator, on the same API and the same audio and gameplay outputs.

## 1. Composition: the vehicle is what its entity contains (DECISIONS #42)

A vehicle is an entity with **components** (through the ECS bridge, DECISIONS #6, or the plain
Rust API). Every component is **optional** except the chassis, and every component has
**interchangeable models**. The developer adds only what the game needs and pays only for that:

- no `Engine` → the throttle is a torque (or a target speed) at the driven wheels;
- no `Gearbox` → a fixed ratio; no `Clutch` → an ideal coupling; no `Differential` → a fixed split;
- `Wheel`s can each have their own contact, suspension and tyre models (e.g. a simulated front axle
  for steering feel, simple rear wheels on a trailer);
- assists (§2) are components too, each added and tuned on its own;
- the driveline is **assembled from whatever components are present** into one graph (engine →
  clutch → gearbox → transfer case → differentials → wheels, any topology: AWD, twin motors, one
  motor per wheel, tracks), validated when built (a manual gearbox without a clutch gets an
  automatic clutch or is rejected with the reason);
- models are **traits** (`TyreModel`, `SuspensionModel`, `EngineModel`, `DifferentialModel`, …):
  the built-in ones below, or the game's own; a custom model gets the same inputs and must return
  the same outputs, so the rest of the vehicle does not change;
- components and models can be **swapped at run time** without re-creating the vehicle (LOD,
  damage, an upgrade bought in a garage); the state carries over (speeds, temperatures, pressures).

Built-in models per component, from the simplest to the richest (any column can be combined with
any other in another row):

| Component | Simplest | | | Richest |
|---|---|---|---|---|
| Wheel contact | one ray per wheel | sphere/cylinder cast per wheel | cylinder cast + several contact samples on rough ground | the same, plus a full wheel collider for kerbs, rocks and side impacts |
| Suspension | spring + damper along a fixed axis | spring + damper with progressive rate, bump stops, anti-roll bars | kinematic geometry: camber/toe change with travel (curves), roll centres | linkage geometry as joints (double wishbone, MacPherson, multi-link, solid axle, de Dion), bushings as compliant joints |
| Tyres | grip curve (lateral/longitudinal), no slip state | slip-based model with saturation and a friction ellipse for combined slip, load sensitivity | brush model with relaxation length (tyre lag), camber thrust | Magic Formula (Pacejka) with combined slip, relaxation, rolling resistance; optional pressure, temperature and wear; optional **deformable tyre** (§1.1) |
| Engine | force at the wheels from throttle and a top speed | torque curve × throttle, rpm from wheel speed through the gear, rev limiter, engine braking | engine inertia, friction and pumping losses, idle control, stall | torque map (rpm × throttle), turbo/supercharger with lag and wastegate, fuel cut, optional electric motor and hybrid |
| Clutch / coupling | none | ideal (rpm matched) | slipping clutch with a torque capacity | clutch with engagement curve, torque converter (lock-up) for automatics, dual clutch |
| Gearbox | none or a speed-based "gear" for sound | automatic with shift points; manual optional | manual, sequential, automatic with shift time and torque interruption | same, with gear ratios' inertia and efficiency, shift logic per mode (eco/sport) |
| Differentials | torque split by fixed ratio | open / locked / simple limited-slip | open, locked, clutch-pack LSD (preload, ramp), viscous, Torsen (bias ratio); centre diff for AWD | the same plus active diffs and torque vectoring |
| Brakes | deceleration force | brake torque per axle with bias, handbrake | brake torque with lock-up and ABS | ABS, TCS, ESC as controllers on the driveline and brakes; brake fade optional |
| Steering | direct wheel angle | angle with speed-sensitive limit, Ackermann | Ackermann, steering ratio, self-aligning torque (for force feedback) | the same plus caster/kingpin effects, steering rack compliance |
| Aerodynamics | none or simple downforce | drag + downforce coefficients | drag, lift per axle, ground effect (S4) | S4 panels, wind field (S3) |
| Damage | none | deformation is visual only | wheels/suspension can break off (breakable joints) | damage changes alignment, engine and gearbox (game rules) |

### 1.1 Deformable tyres (soft-body physics, DECISIONS #41)

A tyre can be a **deformable body** instead of a rigid wheel with a force formula. Then it
envelops kerbs, stones and potholes, flattens under load, bulges at the sidewall, runs flat when
punctured, rolls off the rim and can burst. Three options, chosen per tyre like every other
subsystem:

| Option | Model | Cost (per tyre per 60 Hz step, target) | Use |
|---|---|---|---|
| **Visual** (any vehicle) | no physics: the deflection, contact patch and pressure of the active tyre model drive the render mesh (sidewall bulge, flattening, flat tyre look) | ~0 | every game that wants tyres to *look* soft |
| **Flexible ring** | a reduced model in the vehicles crate: the belt as a ring of 32–96 nodes with bending, radial and tangential sidewall stiffness and damping, lateral belt deflection, inflation pressure; the tread as brush elements on the contact nodes, so grip keeps the slip-based/Magic Formula behaviour while the patch shape and pressure distribution come from the deformation | ~5–15 µs | obstacles, kerbs, potholes, low and changing pressure, run-flat, rough off-road |
| **Full soft body** (hero vehicles) | the tyre is a **soft body of the core** (DECISIONS #22): a volumetric or shell mesh with tread and sidewall materials, bead particles attached to the rim body, the enclosed air as a gas-pressure law, contacts through the soft-contact path, tearing for punctures and bursts, plasticity for a damaged carcass | ~100–300 µs, to be measured | close-up and hero vehicles, monster trucks, low-pressure off-road, cinematics, destruction |

Design points:

- **Co-rotating frame.** A tyre spins at up to ~2 000 rpm; the deformable state is solved in the
  rim's rotating frame with centrifugal and Coriolis terms, so the solver sees small relative
  velocities instead of fast particles, and stays stable at the tyre substep rate.
- **Air.** Inflation pressure is a state of every tyre with every tyre model (it changes stiffness, rolling
  radius and grip); with deformable tyres it follows the enclosed volume (gas law), and a puncture
  is a leak rate. A burst is a tear of the full soft body or an instant pressure loss of the ring.
- **Same outputs.** Hub force and torque, slip, load and telemetry are the same as for rigid
  tyres, so assists, the driveline, audio and gameplay do not care which tyre model runs.
- **LOD and faults.** Full soft body → flexible ring → rigid tyre with distance (tier A: from
  replicated points of interest, DECISIONS #37). A deformable tyre that diverges falls back to the
  rigid tyre model for that vehicle and is reported (DECISIONS #36).
- **Core additions** needed by the full soft-body option: a gas-pressure law with leak rate for
  closed soft bodies (today: a volume-preservation constraint), soft-body solve in a moving frame,
  attachments to a fast-rotating rigid body. Planned before V3.

### 1.2 Presets: optional and editable (DECISIONS #42)

A **preset** is only a template that fills in components and models; nothing requires one.

- Built-in templates as starting points: **Arcade**, **Semi-arcade**, **Sim-lite**, **Simulation**
  (the four columns above, with matching assist sets).
- Every preset is an **editable asset** (`VehiclePreset`): the developer changes any component, model,
  parameter or assist, saves it under their own name, and makes their own presets (a studio's "house
  handling"). A preset can inherit from another and override single entries.
- Applying a preset to an entity copies its components; after that the entity is edited directly,
  per vehicle, like any other.
- The vehicle description (`VehicleProfile`: geometry, masses, curves, ratios, tyre data) is
  separate from the preset (which models to use): the same car can be driven with any preset, and
  data needed only by richer models is ignored by simpler ones.

### 1.3 Simulator-grade components (optional)

For full driving simulators, added as components like everything else (V4):

| Component | What it adds |
|---|---|
| Tyre data fitting | a tool that fits Magic Formula / flexible-ring parameters to measured tyre test data |
| Track surface | surface as data: scanned bumps (height map along the track), grip per area, rubber build-up on the racing line, wetness and drying, asphalt temperature |
| Aero maps | downforce, drag and balance as maps of ride height, pitch, roll and yaw; wake of the car ahead (slipstream and dirty air) through the wind field (S3) |
| Chassis flex | torsional stiffness of the body as a compliant joint between front and rear halves |
| Thermal | engine coolant and oil, brake disc and pad, tyre carcass and surface temperatures with their effects (fade, grip window, overheating) |
| Fuel and mass | fuel load and consumption moving the mass and centre of mass |
| High-rate loop | tyres, driveline and steering at 360–1000 Hz for direct-drive wheels; force feedback output at that rate |
| Telemetry export | channels at full rate to standard formats (CSV and common data-logger formats) |

## 2. Assists: the "feel" layer, separate from physics (DECISIONS #39)

Semi-arcade handling comes from **assists on top of a physically consistent model**, not from fake
physics. Every assist is a controller that writes ordinary inputs, forces or torques, can be tuned
or turned off, and is reported in telemetry:

- **Steering:** speed-sensitive steering, counter-steer assist, steering toward the velocity
  direction (yaw stability), input smoothing.
- **Grip and stability:** traction control, stability control (ESC), ABS, a "grip helper" that
  raises lateral grip at low slip angles, a "drift helper" that holds a chosen slip angle.
- **Airborne and crashes:** anti-flip / self-righting torque, air control (pitch/roll in the air),
  landing stabilisation, anti-roll limit.
- **Speed and gear:** automatic gearbox, launch control, cruise control, speed limiter.
- **Arcade extras:** extra downforce at speed, boost/nitro as an engine torque multiplier, a
  collision softener for vehicle–vehicle impacts.

Assists are components: each vehicle has exactly the ones added to it. The built-in templates
(§1.2) carry typical sets: **Arcade** (everything on, strong), **Semi-arcade** (stability, ABS, TCS,
mild steering assist, auto gearbox), **Sim-lite** (ABS/TCS as the car has them), **Simulation**
(only the real car's systems); all editable.

## 3. Structure

```
 inputs (throttle, brake, steer, clutch, gear, handbrake) ─► assists ─┐
                                                                      ▼
   engine ─► clutch / converter ─► gearbox ─► (centre diff) ─► axle diffs ─► wheels
     ▲                                                                       │ wheel torque, spin
     └──────────────── driveline solved as one rotational system ◄───────────┘
                                                                             ▼
   suspension (springs, dampers, anti-roll, geometry) ◄── wheel contact ──► tyre forces
                                                                             ▼
                                           chassis rigid body (core solver, same step)
```

- **The chassis** is an ordinary rigid body (or a multibody in simulation suspension), in the same
  world and solver as everything else: two-way contacts, joints, CCD.
- **The driveline** is a small 1D rotational system (engine, clutch, gear stages, differentials,
  axles, wheels) solved **implicitly** as one system, so a locked diff, a stiff clutch or a heavy
  flywheel stays stable at any ratio.
- **Tyres and driveline run substepped inside the physics step** (default 4× at 60 Hz, up to 16×
  for simulation), with the chassis state frozen for the substeps and the resulting forces applied
  in the same step. Tyre forces one tick late would oscillate at high speed, so vehicles are a stage
  of the step, not a field solver coupled through the force accumulator one tick late (solvers.md §2).
- **Wheel contact** queries use the batch rays and batch shape casts of M4 (DECISIONS #48), all
  wheels of all vehicles in batches, each excluding its own vehicle's colliders.
- **Surfaces**: tyre parameters per `MaterialId` pair (asphalt, gravel, sand, mud, grass, snow, ice,
  wet). Deformable ground comes from S14 (ruts, sinking), water depth from S7/S8.

## 4. Vehicle types

| Type | Notes |
|---|---|
| Cars, trucks, buses | 2–5 axles, steered rear axles, twin tyres |
| Trailers | hitch as a joint (ball, fifth wheel), braked or not; road trains |
| Motorcycles, bicycles | the same tyres with camber thrust; lean from steering geometry and gyroscopic effects in simulation; a balance assist (counter-steer controller) for semi-arcade and arcade; rider as a character (characters.md) |
| Tracked vehicles | tracks as road wheels + a track force model (semi-arcade) or a segmented track (simulation, multibody chain); skid steering; turret as a powered joint |
| Off-road | high travel, solid axles, locking diffs, low range, winches (rope joints) |
| Boats | S7 hydrodynamics + propeller/jet thrust from the same engine and gearbox |
| Aircraft, helicopters | S4 aerodynamics; propellers and rotors (blade elements) driven by the same engine model; landing gear as vehicle suspension |
| Rail | wheel–rail contact on a track spline (flange as a constraint), bogies as multibodies |

## 5. Outputs

- **Telemetry per vehicle per step**: rpm, gear, throttle/brake/clutch, torque at each stage, wheel
  speeds, slip ratio and angle, tyre loads and forces, suspension travel and velocity, surface per
  wheel, assists' activity. Available to gameplay, HUD, debug graphs and recording.
- **Audio contract**: engine rpm and load, turbo, gear shifts, tyre slip and skid per wheel with the
  surface, suspension bottoming, impacts, so audio's engine and tyre models get their inputs from
  physics (same style as the contact events, architecture §5).
- **Force feedback**: steering torque from self-aligning torque and the rack (with a steering model that has them).
- **Events**: gear change, stall, wheel lift-off and landing, rollover, part broken, collision.
- **Characters**: crash impulses for occupants; ejection hands the occupant to the ragdoll
  (characters.md C2).

## 6. Performance, LOD, determinism, faults

- **Targets** (per vehicle per 60 Hz step, one worker of the reference machine, to be confirmed by
  the V1 bench): arcade ≤ 2 µs, semi-arcade ≤ 5 µs, simulation ≤ 50 µs with substeps. 200
  semi-arcade AI vehicles within 1 ms; vehicles are independent and run in parallel through the
  executor.
- **LOD**: the player's and nearby vehicles with their chosen components; distant AI vehicles swap
  to simpler models (an editable LOD template per vehicle), then to kinematic movement along a path;
  swaps keep momentum. In `Strict` and `SameMachine` worlds
  the distances come from replicated points of interest (DECISIONS #37).
- **Determinism tier A**: inputs are commands; every built-in model is deterministic, so network prediction
  and rollback of vehicles work.
- **Fault tolerance** (DECISIONS #36): wheel spin and driveline speeds are bounded; a driveline that
  diverges is reset to rolling with the chassis; a broken vehicle is isolated, the world continues.
  Fault-injection tests are part of each milestone.

## 7. Tuning and tools

- `VehicleProfile` asset: geometry, masses, suspension, tyre sets, engine curves, gear ratios,
  differentials, assists; validated at load (FT, §3.1 of fault-tolerance.md).
- **Handling targets**: the author can state targets (0–100 km/h time, top speed, understeer at a
  given lateral acceleration, braking distance) and an offline tool fits the free parameters to them
  on the test tracks below, so semi-arcade cars can be tuned by feel numbers, not by coefficients.
- Example app on the pragma engine (L3, not in the crate): test tracks (skid pad, slalom, braking
  strip, off-road course, jumps), live telemetry graphs.
- Reference scenes with golden hashes and acceptance metrics per built-in template: acceleration, top speed,
  braking distance, steady-state cornering, lane change, jump landing, rollover threshold.

## 8. Starting point in the fork

The fork has `DynamicRayCastVehicleController` (`src/control/ray_cast_vehicle_controller.rs`, ~820
lines): ray-cast wheels, spring–damper suspension, simple friction, no engine, gearbox or
differentials, with regression tests (`issue_925_wheel_rotation`, `issue_946_vehicle_braking_friction`).
It becomes the first implementation of the simplest contact, suspension and tyre models of §1, moved
into `pragma_physics_vehicles`; its tests stay as golden tests. Kept in the core under the `control`
feature until V1 replaces it (audit §4).

## 9. Crate

`pragma_physics_vehicles` at L2 (DECISIONS #44): depends on the core and the framework (`StepStage`,
fields). Aero (S4), water (S7/S8) and terrain (S14) act through fields and the framework, never as
crate dependencies; the vehicle components that use them are inert when those solvers are absent. 3D first; a 2D version for side-view games (wheels, suspension,
engine and gearbox on a planar body) later (DECISIONS #30).

## 10. Sources (public)

- H. B. Pacejka. *Tire and Vehicle Dynamics.* Butterworth-Heinemann (Magic Formula, brush model, relaxation length).
- W. F. Milliken, D. L. Milliken. *Race Car Vehicle Dynamics.* SAE.
- T. D. Gillespie. *Fundamentals of Vehicle Dynamics.* SAE.
- R. Rajamani. *Vehicle Dynamics and Control.* Springer (ABS, TCS, ESC controllers).
- J. C. Dixon. *Suspension Geometry and Computation.* Wiley.
- V. Cossalter. *Motorcycle Dynamics.*
- P. W. A. Zegelaar. *The Dynamic Response of Tyres to Brake Torque Variations and Road Unevennesses.* PhD thesis, TU Delft, 1998 (rigid- and flexible-ring tyre models).
- A. J. C. Schmeitz. *A Semi-Empirical Three-Dimensional Model of the Pneumatic Tyre Rolling over Arbitrarily Uneven Road Surfaces.* PhD thesis, TU Delft, 2004.
- M. Gipser. *FTire: a physically based application-oriented tyre model for use with detailed MBS and finite-element suspension models.* Vehicle System Dynamics 43, 2005 (the flexible-belt approach; no code or data used).
