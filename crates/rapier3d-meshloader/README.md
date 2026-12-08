## Mesh loader for the Rapier physics engine

Rapier is a set of 2D and 3D physics engines for games, animation, and robotics. The `rapier3d-meshloader`
crate lets you create a shape compatible with `rapier3d` and `parry3d` (the underlying collision-detection
library) from different file formats, see the following features list:

- `stl`: support .stl files
- `collada`: support .dae files
- `wavefront`: support .obj files

## Part of Continuum

This crate lives in the Continuum workspace ([pragma.component-physics](../../README.md)), a reworked
fork of Rapier by Dimforge. See the [contribution guidelines](../../CONTRIBUTING.md).
