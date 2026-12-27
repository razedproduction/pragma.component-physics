# M0a run record

Captured 2026-12-27 on Windows 10 Home build 19045, AMD FX-8350 (8 logical
processors, N = 8), 18,843,508 KiB visible RAM. Rust 1.99.0 (b940084d7,
LLVM 23.1.1), x86_64-pc-windows-msvc, CPython 3.15.0. Cargo release defaults
(opt-level 3), no custom RUSTFLAGS, four build jobs maximum, TMP and TEMP
on E:\PragmaCache\tmp. No concurrent build during measurement. CPU affinity
and frequency were left under OS control. See the [protocol](../README.md)
and [lockfile](../Cargo.lock) for flags, exact inputs and dependency versions.

## Replay

The four streams contain 3,072 one-worker step hashes. All 768 scene runs
(4 builds × 16 cases × 4 pool sizes × 3 processes) agreed at every tick.
The [comparison matrix](replay.tsv) has no first divergence and no repeat
failure. These observations apply to these builds and inputs on this host.
They do not establish worker independence for all scenes or platforms.

- [2D f32](rapier2d.txt) and [2D f64](rapier2d-f64.txt)
- [3D f32](rapier3d.txt) and [3D f64](rapier3d-f64.txt)

## Criterion

[Raw samples](bench/samples.tsv) and [per-run spreads](bench/timings.tsv)
cover both f32 builds at all four worker counts. Each row of the spread
table summarizes ten samples. The columns below show median elapsed
microseconds per loaded tick with one worker, including 32 rays.

| Scene | 2D run 1 | 2D run 2 | 3D run 1 | 3D run 2 |
|---|---:|---:|---:|---:|
| stack | 151.3 | 152.5 | 286.7 | 282.6 |
| pyramid | 698.2 | 701.9 | 1282.4 | 1250.9 |
| chain | 248.1 | 244.5 | 606.0 | 609.5 |
| ragdoll | 356.3 | 355.6 | 1087.8 | 1077.5 |
| pile | 1206.7 | 1219.0 | 1755.5 | 1766.8 |
| ccd | 138.1 | 137.6 | 247.7 | 248.5 |
| soft | 1722.5 | 1682.8 | 2869.2 | 2876.3 |
| controller | 169.9 | 164.2 | 334.0 | 335.9 |

The 16 benchmark processes peaked at 10,572–13,012 KiB including Criterion.
These are process peaks over the full suite. Per-scene memory limits remain
open for M0d.

**Noise matters.** Across 128 pairs of wall medians, the median relative
difference (larger / smaller − 1) was 0.78%. The maximum was
4.95% (rapier3d, pile-load, 8 workers). Within 21 of 256 runs
the slowest sample exceeded the fastest by over 10%. The largest ratio
was 2.75× (rapier3d, pile-load, worker count 2, run 1).
All 2,560 samples from the final binaries are included. Earlier pilot
builds with different dependencies saw median differences above 10%.
Their samples are excluded from this reference because the binaries changed.
 Criterion extended short targets where ten
iterations took longer than 300 ms. Recheck apparent regressions on an
isolated runner before assigning a cause. These observations cannot
calibrate the M0d gate.
