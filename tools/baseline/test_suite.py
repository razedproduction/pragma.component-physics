"""Regression tests for the M0a comparison and measurement reader."""
import unittest

import suite


class ReplayTests(unittest.TestCase):
    def test_injected_change_and_recovery(self):
        golden = {"stack-ci": ["a", "b", "c", "d"]}
        changed = {"stack-ci": ["a", "x", "c", "y"]}
        self.assertEqual(list(suite.compare(golden, changed)), [("stack-ci", 2, 2)])
        self.assertEqual(list(suite.compare(golden, golden)), [("stack-ci", 0, 0)])

    def test_bad_inputs(self):
        row = "stack-ci" + " 0000000000000000" * 48 + "\n"
        for text in ("", row, row + row, "stack-ci 0"):
            with self.assertRaises(ValueError):
                suite.parse(text)
        with self.assertRaises(ValueError):
            list(suite.compare({"a": ["1"]}, {"b": ["1"]}))
        with self.assertRaises(ValueError):
            list(suite.compare({"a": ["1"]}, {"a": []}))


class OriginalMeasurements(unittest.TestCase):
    def test_reference_matrix(self):
        import csv
        import itertools

        scenes = {f"{case}-{size}" for case in (
            "stack", "pyramid", "chain", "ragdoll", "pile", "ccd", "soft", "controller"
        ) for size in ("ci", "load")}
        counts = ("1", "2", "4", "8")
        for build in suite.BUILDS:
            data = suite.parse((suite.REFERENCE / (build + ".txt")).read_text())
            self.assertEqual(data.keys(), scenes)
            for ticks in data.values():
                self.assertGreater(len(set(ticks)), 1)
        with (suite.REFERENCE / "replay.tsv").open() as stream:
            rows = list(csv.DictReader(stream, delimiter="\t"))
        expected = itertools.product(suite.BUILDS, counts, ("1", "2", "3"), scenes)
        self.assertCountEqual(((r["build"], r["workers"], r["run"], r["scene"])
                               for r in rows), expected)
        for row in rows:
            self.assertGreater(int(row["peak_KiB"]), 0)
            for column in ("first_vs_golden", "count", "first_vs_run1", "count_repeat"):
                self.assertEqual(row[column], "0")

    def test_paired_samples(self):
        import csv
        import itertools
        import statistics
        from collections import defaultdict

        root = suite.REFERENCE / "bench"
        with (root / "samples.tsv").open() as stream:
            samples = defaultdict(list)
            for row in csv.DictReader(stream, delimiter="\t"):
                key = (row["build"], row["workers"], row["run"], row["scene"])
                samples[key].append([int(row[s]) / (48 * int(row["iterations"]))
                                     for s in suite.STAGES])
        scenes = suite.parse((suite.REFERENCE / "rapier3d.txt").read_text())
        self.assertCountEqual(samples.keys(), itertools.product(
            suite.BUILDS[:2], ("1", "2", "4", "8"), ("1", "2"), scenes
        ))
        with (root / "timings.tsv").open() as stream:
            rows = csv.reader(stream, delimiter="\t")
            next(rows)
            for build, workers, run, peak, scene, *summary in rows:
                self.assertGreater(int(peak), 0)
                data = samples.pop((build, workers, run, scene))
                self.assertEqual(len(data), 10)
                for stage, col, spread in zip(suite.STAGES, zip(*data), summary, strict=True):
                    self.assertEqual(spread, "/".join(
                        f"{v:.1f}" for v in (min(col), statistics.median(col), max(col))
                    ))
                    if stage in ("wall", "rays") or scene.startswith("ccd-"):
                        self.assertGreater(max(col), 0)
        self.assertFalse(samples)
