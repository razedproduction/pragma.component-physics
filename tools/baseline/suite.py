"""Run from tools/baseline after cargo build --release --locked."""

import argparse
import os
import re
from pathlib import Path
import statistics
import subprocess
import sys

BUILDS = ("rapier2d", "rapier3d", "rapier2d-f64", "rapier3d-f64")
STAGES = ("wall", "broad", "narrow", "solver", "ccd", "rays")
REFERENCE = Path("m0a")


def peak_kib(child):
    if sys.platform == "win32":
        import ctypes as c

        # PROCESS_MEMORY_COUNTERS starts with two DWORDs then eight SIZE_Ts.
        class Counters(c.Structure):
            _fields_ = [("cb", c.c_uint32), ("faults", c.c_uint32),
                        ("peak", c.c_size_t), ("rest", c.c_size_t * 7)]

        counters = Counters()
        handle = c.c_void_p(int(child._handle))
        if not c.windll.psapi.GetProcessMemoryInfo(
            handle, c.byref(counters), c.sizeof(counters)
        ):
            raise c.WinError()
        return counters.peak // 1024
    return "NA"


def run(build, mode, workers):
    exe = Path("target/release") / build
    with subprocess.Popen([str(exe), mode, str(workers)], stdout=subprocess.PIPE,
                          text=True) as child:
        output, _ = child.communicate()
        if child.returncode:
            raise subprocess.CalledProcessError(child.returncode, child.args)
        return output, peak_kib(child)


def parse(text):
    rows = {}
    for line in text.splitlines():
        name, *ticks = line.split()
        if (name in rows or len(ticks) != 48 or
                any(not re.fullmatch("[0-9a-f]{16}", value) for value in ticks)):
            raise ValueError(f"invalid replay row {name}")
        rows[name] = ticks
    if len(rows) != 16:
        raise ValueError("incomplete suite")
    return rows


def compare(reference, actual):
    if reference.keys() != actual.keys():
        raise ValueError("scene set changed")
    for name, ticks in reference.items():
        differences = [i for i, (a, b) in enumerate(zip(ticks, actual[name], strict=True), 1)
                       if a != b]
        yield name, (differences or [0])[0], len(differences)


def replay(dest, workers, capture):
    failures = 0
    with (dest / "replay.tsv").open("w") as report:
        print("build", "workers", "run", "peak_KiB", "scene", "first_vs_golden",
              "count", "first_vs_run1", "count_repeat", sep="\t", file=report)
        for build in BUILDS:
            filename = build + ".txt"
            if not capture:
                golden = parse((REFERENCE / filename).read_text())
            for n in workers:
                for trial in range(1, 4):
                    output, peak = run(build, "replay", n)
                    rows = parse(output)
                    if trial == 1:
                        initial = rows
                        if capture and n == 1:
                            golden = rows
                            (dest / filename).write_text(output)
                    changed = False
                    for (name, first, count), (_, repeat, total) in zip(
                        compare(golden, rows), compare(initial, rows), strict=True
                    ):
                        print(build, n, trial, peak, name, first, count, repeat, total,
                              sep="\t", file=report)
                        if count or total:
                            changed = True
                            failures += 1
                            print(build, n, trial, name, first, repeat)
                    if changed:
                        (dest / f"{build}-{n}-{trial}.txt").write_text(output)
                print(build, n, "replayed", flush=True)
    return failures


def bench(dest, workers):
    with (dest / "samples.tsv").open("w") as raw, (dest / "timings.tsv").open("w") as stats:
        print("build", "workers", "run", "scene", "iterations", *STAGES, sep="\t", file=raw)
        print("build", "workers", "run", "peak_KiB", "scene",
              *(s + "_ns_min/median/max" for s in STAGES), sep="\t", file=stats)
        for build in BUILDS[:2]:
            names = parse((REFERENCE / (build + ".txt")).read_text())
            for n in workers:
                for trial in (1, 2):
                    output, peak = run(build, "bench", n)
                    samples = {name: [] for name in names}
                    for line in output.splitlines():
                        if line.startswith("sample "):
                            _, name, iterations, *times = line.split()
                            print(build, n, trial, name, iterations, *times, sep="\t", file=raw)
                            samples[name].append([int(t) / (48 * int(iterations)) for t in times])
                    for name, rows in samples.items():
                        if len(rows) != 10 or any(len(row) != 6 for row in rows):
                            raise ValueError(f"incomplete samples for {name}")
                        spread = ["/".join(f"{f(col):.1f}" for f in (min, statistics.median, max))
                                  for col in zip(*rows, strict=True)]
                        print(build, n, trial, peak, name, *spread, sep="\t", file=stats)
                    stats.flush()
                    raw.flush()
                    print(build, n, trial, "measured", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["capture", "check", "bench"])
    parser.add_argument("destination", type=Path)
    parser.add_argument("--threads", type=int, default=os.cpu_count() or 1)
    args = parser.parse_args()
    if not 1 <= args.threads <= 256:
        parser.error("--threads must be between 1 and 256")
    args.destination.mkdir(parents=True, exist_ok=False)
    counts = list(dict.fromkeys([1, 2, 4, args.threads]))
    if args.action == "bench":
        bench(args.destination, counts)
    elif replay(args.destination, counts, args.action == "capture"):
        sys.exit("divergences recorded")
