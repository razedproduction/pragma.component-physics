# Original fork measurements

The runtime is master `2d19b5d1fde72cfa83003c3f2cc3b80b097ca77a`. The starting
branch at `b7343354846b5ba7e5e387486afbad9b2d7adf2a` adds documentation only.
Keep these inputs and the original files for comparisons after integration.

## Reproduce

From this directory, with Rust 1.99.0 and CPython, use an idle host and a fresh
output directory for every command. Leave Cargo target paths and rustflags unset.

```sh
cargo build --locked --release -j 4
python -m unittest
python suite.py check target/check --threads 8
python suite.py bench target/bench --threads 8
```

The last argument is N (defaults to the logical CPU count). The driver runs
1, 2, 4 and N sequentially, deduplicating counts. Every process sets the global
Rayon pool before constructing a world. For a single run use
`target/release/rapier3d replay 1` or `target/release/rapier2d bench 4`.
Keep the workspace lockfile, release defaults and engine defaults plus
`parallel,serde-serialize,profiler` for like-for-like runs. No FEM, enhanced
determinism, SIMD feature or target-cpu override was selected.

`check` compares three independent runs per build and worker count against
[m0a](m0a) and against that count's first run. A mismatch saves the offending
stream and returns failure after the matrix. `capture` does the same using its
first one-worker run as a **candidate** in a new directory. Neither operation
overwrites an existing directory. Review every proposed reference change separately.

## Workloads

Each world has a fixed floor at y = 0, gravity −9.81 along y, default solver
settings and 48 steps of 1/60 s. Coordinates are in the xy plane in both
dimensions. In 3D boxes have z half-extent equal to x half-extent and hinges
rotate about z. Repeated groups are spaced four units apart along x.

| Scene | CI | Loaded | Input |
|---|---:|---:|---|
| stack | 8 | 128 | Columns of eight touching boxes |
| pyramid | 10 | 210 | Four or twenty rows, one fewer box per row |
| chain | 10 | 160 | Ten hinged links per fixed anchor, tilted at release |
| ragdoll | 10 | 160 | Torso, head and four two-link limbs per figure |
| pile | 16 | 400 | Slightly overlapping balls, horizontal jitter from LCG seed 0x50485953 |
| ccd | 6 | 96 | Radius 0.06, downward speed 180, staggered heights above a thin floor |
| soft | 24 | 384 | Particles in 24-node inclined ropes with bending constraints |
| controller | 1 | 16 | Ball walkers moving (0.025, −0.03) each step toward obstacles |

Counts are dynamic rigid bodies except for particles and walkers. Every step
also casts 32 vertical rays from y = 20, x = −4 through 3.75. The controller
uses the post-step query pipeline. Replay checks workload activity and rejects
quarantined state.

## File formats

Each build's text file has a scene key followed by 48 hexadecimal FNV-1a
64-bit hashes in tick order. Each tick starts a new hash. Fixed-width little-endian
bytes cover rigid handles, poses, velocities and sleep flags,
impulse joint handles and impulses, soft handles and particle positions and
velocities, then walker count (u64), positions and grounding. Handles are
index then generation (u32 each). Poses store rotation (re/im or xyzw)
then translation, with a zero u32 after the 3D f32 translation to match
the original serialized pose. Flags use one byte. Iteration follows the fork's
set order and the input walker order. No quantization or epsilon is used.
This is an observable state check. Internal solver caches, event order,
broad-phase layout and ray hits are outside its scope.

In `replay.tsv`, tick numbers start at one. Zero means no difference.
The first pair of result columns compares with the golden, the second with
run 1 at the same worker count. Peak KiB is the whole child process high-water
working set on Windows (GetProcessMemoryInfo after exit, before handle close).
It repeats across that process's rows. Other platforms emit NA.

Criterion runs two processes per f32 build and worker count. Each scene uses
100 ms warm-up, a 300 ms measurement target and ten flat samples. Each iteration
starts a fresh world and executes the same 48 steps, retaining early impacts.
The runner keeps the last ten iter_custom calls after warm-up. In `samples.tsv`
times are aggregate nanoseconds per sample. Divide by iterations × 48 to
obtain ns/tick. `timings.tsv` reports the minimum, median and maximum of those
ten means separately for each run. Setup, teardown and hashing are excluded.
Wall time includes the controller, rays and timer overhead. Stage observations
come from those same iterations, so their samples are paired.

- Broad includes the final AABB update. Narrow and solver use the fork's
  narrow-phase and solver counters.
- CCD measures the timer around solve_continuous (TOI, last invocation per
  step). The generic stage CCD timer is unused in this revision.
- Rays measures the 32 calls together. The stages do not partition wall time.

Use the raw samples for review. Short runs, timer resolution, scheduling and
background load can dominate differences. No CPU budget or CI threshold is set here.
