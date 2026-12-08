## Repository architecture

The 2D and 3D, `f32` and `f64` versions of the engine share one code base. Here are the main folders:
- **`src/`**: the `.rs` source code of the physics engine.
- **`crates/`**: one folder per engine crate (`rapier2d`, `rapier3d`, `rapier2d-f64`, `rapier3d-f64`). Each
  crate has its own `Cargo.toml` that selects the dimension and precision features and points at `src/`; the
  integration tests of each build live in its `tests/` folder. The same folder holds the URDF, MJCF and mesh
  loaders (`rapier3d-urdf`, `mjcf-rs`, `rapier3d-mjcf`, `rapier3d-meshloader`).
- **`assets/`**: meshes and robot models used by tests and, later, by the headless scene suite
  ([docs/roadmap.md](docs/roadmap.md), M0).
- **`docs/`**: the design of the pragma component: [audit](docs/audit.md), [architecture](docs/architecture.md),
  [roadmap](docs/roadmap.md), [fault tolerance](docs/fault-tolerance.md), [solvers](docs/solvers.md),
  [characters](docs/characters.md), [vehicles](docs/vehicles.md); the decisions are in [DECISIONS.md](DECISIONS.md).
