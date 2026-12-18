# Physics services for plugins

Status: **design**. Decisions: [DECISIONS.md](../DECISIONS.md) #51, #52, #53.

Vehicles and active characters (ragdolls driven by muscles and behaviours) are **not part of
Physis**. They are separate **plugins of the pragma engine**: not extensions of Physis alone,
but domain logic that works in a pair with Physis and alongside the other pragma components
(ECS, assets, animation, input, audio, renderer, AI, editor). Each lives in its own repository named
`pragma.plugins-<name>`: `pragma.plugins-vehicles` and `pragma.plugins-characters`. Plugin support (discovery, loading, manifests,
versions, dependencies between plugins, enabling per project) belongs to the pragma asset
component, not to physics (owner, 2026-12-09). This document is only the physics side of
their contract: what such a plugin can **ask Physis for**, and what Physis guarantees in
return. What they need from the other components is agreed with those components.

## 1. Principles

- **Physis knows no domain.** No wheel, engine, tyre, muscle, behaviour or ragdoll type exists in
  this repository. A plugin builds them from generic services.
- **Solvers stay in the engine** (DECISIONS #53). A plugin computes forces and targets **for its own
  items** in its stages: tyre forces, a driveline, muscles. It never adds a solver of the world's
  physics (fields, media, heat, destruction, constraints, integration). A new solver is added to
  the engine code in this repository, as a crate of this workspace; the `Solver` trait is sealed
  and cannot be implemented outside it. When a plugin needs a new physical phenomenon, the request
  is for a solver in Physis, not for an extension point.
- **One-way dependency.** A plugin depends on the published Physis API
  (`pragma_physics_framework` and the engine crates); Physis never depends on a plugin, and builds,
  tests and ships without any.
- **Public API only.** Plugins use the same public API as a game. There are no private hooks for
  "our own" plugins, so a third-party plugin can do whatever ours can.
- **Requests become generic services.** When a plugin needs something physics lacks, it asks for a
  service (§4). The service is added in its generic form, with a `PS-*` ID and a DECISIONS entry, and
  must make sense for at least one other kind of user. For example, gas pressure in closed soft bodies
  serves inflatables and balloons too, not only tyres.
- **Same rules as the core.** What a plugin registers runs under the core's determinism rules
  (DECISIONS #8, #25, #46) and fault-tolerance guarantees ([fault-tolerance.md](fault-tolerance.md)).
  Physis enforces whatever it can (§3).

## 2. Who does what

| Concern | Owner |
|---|---|
| Finding, loading and versioning plugins; manifests; dependencies between plugins; per-project enabling | pragma asset component (plugin support) |
| Extension points inside the step and the frame; services; isolation; checkpoints; reporting | **Physis** (this document) |
| Every physics solver (core and additional, solvers.md) | **Physis**, in its own code only (DECISIONS #53) |
| Vehicles: components, models, driveline, tyres, assists, presets, telemetry | `pragma.plugins-vehicles` |
| Active characters: body profiles, muscles, behaviours, reference comparison | `pragma.plugins-characters` |
| Wiring a plugin's extensions into a world | the plugin, through `PhysicsWorld::register_*` or the matching `PhysicsCommands` (§3), called by whatever hosts it |

What Physis takes from the plugin host: nothing beyond calls to the public API. A plugin
that the asset component loads ends up calling the same `register_*` functions a game would.

## 3. Extension points

| Extension | What it is | Used by |
|---|---|---|
| **In-step stage** (`StepStage`, DECISIONS #45) | Code run **inside every physics step**, before the solver, on the current state, optionally substepped (1–16×). It reads frozen body state and writes forces, impulses, motor targets and joint parameters that act **in the same step**. Its work runs as tasks of the executor, in parallel over the plugin's own items | vehicle tyres and driveline; character sensors and controllers |
| **Frame section** | A typed section of `PhysicsFrame` for the plugin's events and telemetry, written by its stage and sorted like the core's events | vehicle telemetry and events; character events |
| **Checkpoint state** (`PluginState`) | The plugin's per-world state, serialized into checkpoints and hashed into `state_hash`, so replays, rollback and desync detection cover it | every plugin with state |
| **Asset validation** | Validators for the plugin's assets, run with the core's input policy (fault-tolerance §3.1) | `VehicleProfile`, `CharacterProfile` |

Registration rules:

- A registration states the **services it requires** (§4, with a minimum version), its
  **determinism tier** (A/B/C) and what it reads and writes. Registration fails with a typed error
  when a service is missing or its solver is not compiled into this build (DECISIONS #54), the tier is not allowed in the world's sync mode (a `Strict` world
  takes tier A only, DECISIONS #46), or two extensions write the same thing without a declared
  order.
- **Order is fixed by data.** Stages run in the order (stage point, declared ordering constraints,
  registration ID), never by thread timing or the order of loading. Within a stage, items run in
  index order.
- Registration and removal happen **between steps**, as commands stamped with the step index in
  `Strict` worlds (DECISIONS #47), so all peers change at the same step.

Isolation. Each registered extension is a fault unit: the containment chain becomes
body → island → extension or solver → world (FT4).

- A panic, a non-finite write or a divergence caused by an extension rolls back the step (FT1).
  Physis then disables that extension, or only the offending item when the extension reports
  items (one vehicle, one character), and retries the step.
- The extension's `on_fault` hook gets the report and can take its own fallback: a character
  drops to a passive ragdoll; a vehicle's driveline is reset to rolling with the chassis.
- Every fault is listed in `PhysicsHealth` with the extension and item. The world never stops.

Budgets. A stage declares its work counts (items, substeps). In `Strict` and `SameMachine` worlds
levels and LOD come from those counts and from replicated points of interest, never from wall time
(DECISIONS #37). The points of interest are a service (PS-15).

## 4. Services

Every service has an ID; a plugin's registration names the IDs it needs. "Exists" means the fork
already has it, perhaps in another form; "planned" means it is added in the milestone given.

| ID | Service | Status | Needed by |
|---|---|---|---|
| PS-1 | **In-step stages** with substeps; frozen-state reads; writes that act in the same step | planned, M8 framework (the stage point exists inside the pipeline from M3) | vehicles, characters |
| PS-2 | **Body state reads**: pose, linear/angular velocity, point velocity, mass, centre of mass, world inertia; for rigid bodies, multibody links and soft-body nodes | [body and link batches between steps](#body-reads-between-steps), unreleased (M3). Node batches and stage access pending | vehicles, characters |
| PS-3 | **Force, impulse and torque at a point**, direct in a stage or through the force accumulator | exists (direct); accumulator M8 | vehicles, characters |
| PS-4 | **Batch rays and batch shape casts** (sphere, capsule, cylinder) with per-query exclusion sets and filters; hits carry collider, body, normal, distance, `MaterialId` and user data; callable inside a stage against the step's BVH (DECISIONS #10, #48) | single queries exist; batches M4 | vehicle wheel contact; character ground probes, grab candidates |
| PS-5 | **Contacts per collider and per multibody link**: points, normal, impulse, material, phase, tick; readable inside a stage (contact geometry from this step's narrow phase, which runs before the stage; impulses from the previous step) and in `PhysicsFrame` | [host reports between steps](#contact-reports-between-steps), unreleased (M3). Stage and frame access pending | character sensing; vehicle impacts, wheel collider |
| PS-6 | **Multibodies** in reduced coordinates: generalized coordinates and velocities, link Jacobians (for J^T·F virtual forces), centre of mass and momentum of the whole multibody, armature | link Jacobians already readable after forward kinematics, whole-body aggregates and stage access pending | characters; vehicle linkage suspensions, tracks |
| PS-7 | **Joint motors with an implicit PD law**: target position and velocity, stiffness, damping and maximum force/torque per axis, changeable every step without waking cost | [tested between steps](#motor-updates-between-steps), unreleased (M2) | characters (muscles); powered joints (turrets, steering) |
| PS-8 | **Joint limits and compliance**: swing-twist limits with softness; compliant joints (bushings, chassis flex); rope joints | partial (limits, ropes exist; soft swing-twist and compliance M6) | characters; vehicles |
| PS-9 | **Breakable joints** created and removed at run time, with break force/torque and `StructuralEvent::JointBroken`; multibodies split on a break | partial (joint creation exists; breaking M3) | grips and hangs; hitches; breaking wheels and suspension |
| PS-10 | **Collision filtering** per collider and per link: groups, exclusion of a body's own parts, self-collision rules, switched at run time | groups, hooks and a whole-multibody switch exist, link-pair rules pending M6 | characters; vehicles |
| PS-11 | **Materials**: `MaterialId` per collider, pair table (friction, restitution), plugin data attached to a material (e.g. tyre grip per surface) | planned M3 | vehicles (surfaces); characters (slip) |
| PS-12 | **Kinematic takeover**: set pose and velocity of a body or multibody without a snap; switch kinematic ↔ dynamic; per-body sleep and wake control | exists (partial); multibody takeover with velocities M6 | characters (animation ↔ physics); vehicle LOD swaps |
| PS-13 | **Soft-body extensions**: gas-pressure law with leak rate for closed soft bodies, solve in a moving (co-rotating) frame, attachments to fast-rotating rigid bodies, tearing | soft bodies, attachments and tearing exist; the rest before the vehicles plugin needs deformable tyres | deformable tyres; inflatables, balloons |
| PS-14 | **Fields**: wind, air density, water height and velocity, temperature, blast pressure at points or batches (`FieldSampler`) | planned M8 | vehicle aero and boats; characters in water, wind, fire, blasts |
| PS-15 | **Points of interest**, replicated, for LOD in `Strict` and `SameMachine` worlds (DECISIONS #37) | planned M3 | LOD of both plugins |
| PS-16 | **Step context**: step index, `dt`, substep index, world sync mode, a seeded per-extension random generator (so random-looking behaviour is reproducible) | planned M3 | both |

What the plugins do **not** need from physics, and keep to themselves: the vehicle driveline as an
implicit 1D rotational system, tyre models, assists, presets; the character behaviour layer,
controllers, profiles, reference comparison.

### Body reads between steps

Pass a slice of `RigidBodyHandle` values to `world.bodies.get_many(&handles)`.
For a multibody link, use `link.rigid_body_handle()`. The iterator borrows the
set and allocates nothing. Each request yields one `Option<&RigidBody>` in order.
Duplicates repeat the body. An invalid or stale handle yields `None`, even after
slot reuse. Removing a joint alone leaves a surviving body's handle valid.

After `world.step()`, read `position()`, `center_of_mass()`, `linvel()` and `angvel()`
in world space. Linear velocity is measured at the centre of mass. Pass a world
point to `velocity_at_point(point)`. Use `mass()` and
`mass_properties().effective_angular_inertia()` for mass and world inertia
about the centre of mass. The latter accounts for rotation locks.

For a hinge, `Multibody::joint_velocity(link)` gives a scalar rate relative to
the parent. Rotate the hinge axis into world space, multiply by that rate and
add the parent's angular velocity to get the link's angular velocity. The two
anchors share the same point velocity.

### Contact reports between steps

Keep one `ContactReports::default()` per world. Call `reports.capture(&world, tick)?`
immediately after each `world.step()`, before editing the world. The host supplies the
first tick and increments it by one per step. A gap, repeat or reversal returns
`ContactTickError` and leaves the previous capture intact. Start a new history when
restoring a snapshot. Capture reads the narrow phase without enabling callbacks.

Use `reports.for_collider(handle)` or `reports.for_body(link.rigid_body_handle())`.
The latter includes every collider on that link. Both queries scan the same sorted
pairs. The lower collider handle comes first in the sort key, then the higher one,
then their parent handles. Each handle compares by slot and generation. Within a pair,
`points()` follows the solver's manifold and point order.

- `side` is the requested endpoint. Each endpoint carries its collider, optional
  parent and `ColliderMaterial` before combination. PS-11 will supply `MaterialId`.
- `point` and `other_point` are the two solver anchors in world space at the completed
  poses. The normal points from the other side toward the requested side. Querying the
  opposite side swaps the points and negates the normal.
- A pair begins with its first active solver point, persists across changes to its
  points and ends once with no points. An end preserves the old endpoints. Reparenting
  or reusing a slot starts a separate history. Predictive contacts count. Check the
  separation and load before treating a point as support. Sensor intersections and
  soft contact candidates are outside this read.
- `solved_impulse` is the point's normal impulse magnitude in N·s from the completed
  solve. A skipped solve (sleep, filtering or zero duration) gives `None`.
  `previous_normal_impulse` sums those magnitudes for the pair at tick minus one.
  It is absent on begin and after a skipped solve. Point indices are local to one solve.

Only the final CCD substep is visible. This host read cannot reconstruct intermediate
impacts or the tick totals required by `PhysicsFrame`. The future PS-1 stage at tick
*t* needs geometry directly after narrow phase at *t* and impulses from *t − 1*.
It cannot use the completed poses at *t* or any impulse solved at *t*. PS-16 must
supply the step clock. Stage access and frame publication remain open.

### Motor updates between steps

PS-7 uses the existing implicit motor rows. For a multibody, call
`MultibodyJointSet::get_mut`, then `link_mut` with the returned link index.
On `link.joint.data`, call `set_motor(axis, position, velocity, stiffness, damping)`
and `set_motor_max_force(axis, cap)`. Use a free axis. The cap is a force for translation
and a torque for rotation. A zero cap lets the joint coast under its other forces.

For an impulse joint, configure the axis with `set_motor` at creation. Use
`ImpulseJointSet::motor_mut` for later edits. This invalidates cached solver inputs
without scheduling an island link refresh. Use `get_mut` for structural edits.

An active joint uses the new inputs on the next step. A sleeping body stays asleep
and uses the latest inputs when it wakes. Run `cargo test -p rapier3d --lib motor_`
to check both paths. This covers host writes between steps. Stage writes still depend on PS-1.

## 5. Versions

- The services and extension points are part of the public API. Each is stable from the release
  that ships it: 1.0 (M7) for those of M2–M6, the minor release of its milestone for later ones.
  `cargo semver-checks` guards them. Before 1.0 they change with the workspace version (DECISIONS #4).
- A service's version rises when its contract grows. A registration that asks for a newer version
  than the running Physis fails with a typed error, never with undefined behaviour.
- `PhysicsCapabilities` (architecture §5) lists the available services and their versions, so a
  plugin host can check a plugin before loading it.

## 6. Testing

- Physis tests every service and extension point with **minimal test extensions** of its own:
  a stage that applies a spring force, a stage that drives a PD motor, a section that records events.
  These cover determinism on 1 and N workers, checkpoint round trips with plugin state, and fault
  injection in a stage (panic, NaN, divergence → rollback, disable, report).
- The plugins test their own behaviour against Physis's published versions. A plugin's regression
  found in physics comes back as a test of the service it uses.

## 7. Where the plugin designs went

The design of both plugins was written here and moved out with DECISIONS #51. It is in the history
at commit `342bec4`:

- `docs/vehicles.md`: composition per entity, editable presets, deformable tyres,
  simulator-grade components, assists. Decisions #38–#43.
- `docs/characters.md`: muscles, behaviours, the delirium-physics reference process, where we do
  better. Decisions #31–#35.

They now live in the plugins' own repositories,
[pragma.plugins-vehicles](https://github.com/razedproduction/pragma.plugins-vehicles) and
[pragma.plugins-characters](https://github.com/razedproduction/pragma.plugins-characters), as
`docs/design.md` with their own decision logs. The fork's ray-cast vehicle controller
(`src/control/ray_cast_vehicle_controller.rs` and its two regression tests) is removed from the
engine. It stays in the history as the specification for the vehicles plugin, which rewrites it against
the services without copying code (its DECISIONS #10).
