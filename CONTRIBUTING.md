# Contributing

Continuum (pragma.component-physics) is in M0: the design is written and the engine code is still
the fork's. Read the [audit](docs/audit.md), the [architecture](docs/architecture.md) and the
[decision log](DECISIONS.md) before changing anything; a change of direction is a new entry in
`DECISIONS.md`, not a silent edit.

## Before a PR

What CI runs today, all in one script:

```bash
./run-ci-checks.sh
```

It runs `cargo fmt -- --check`, `cargo doc` and `cargo clippy` with warnings as errors,
`cargo test`, and the determinism, parallel-parity, snapshot round-trip and portability suites
(native and `wasm32-wasip1`). Run as well, since CI does not cover it yet:

```bash
cargo test -p rapier3d --features fem
```

From M0 on, as in pragma.core and the other components, the list grows by
`python tools/audit_workspace.py .` (layers, `unsafe` budget, lint ratchet), `cargo deny check`,
the golden-hash suite on several worker counts, the bench gate, and later fuzzing and
`cargo semver-checks` (roadmap M0, M6).

## Rules for engine changes

1. **Golden hashes first.** Once the M0 baseline exists, every change to the engine runs the scene
   suite; a change of the per-step hashes is a reviewed change of the golden files, with the reason
   in the PR, never a side effect (DECISIONS #14).
2. **Determinism.** No iteration over hash maps or sets in the step, no work split from the worker
   count, reductions in a fixed order, no FMA contraction or fast-math (DECISIONS #8).
3. **No new panics.** No new `unwrap`/`expect`/`panic!`/unchecked indexing; the lint ratchet only
   goes down (DECISIONS #12). Failures are typed `#[non_exhaustive]` errors or reported recoveries
   ([fault tolerance](docs/fault-tolerance.md)).
4. **`unsafe` only within the budget**, in the listed files, with a `SAFETY` comment on every
   block (DECISIONS #13).
5. **Speed-ups come with a benchmark** that shows the gain and with unchanged golden hashes
   (DECISIONS #14, audit §3).
6. **Fault tolerance has a test**: a recovery path is covered by a fault-injection test
   (DECISIONS #36).
7. **No own threads**: parallel work goes through the step executor on pragma.core (DECISIONS #5).

## Upstream

The fork's changes are this project's own and are not proposed to Rapier on our initiative
(DECISIONS #23). Upstream changes are taken selectively, reviewed against the golden hashes.

## Language

Everything in the repository is written in English (DECISIONS #19).
