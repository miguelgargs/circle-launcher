import csv
import json
import math
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
BENCHMARK = runpy.run_path(ROOT / "benchmark-wheel.py")
SCENARIOS = BENCHMARK["SCENARIOS"]


class BenchmarkTests(unittest.TestCase):
    def test_motion_paths_hit_the_expected_slices(self):
        center, _ = BENCHMARK["monitor_geometry"]({
            "width": 1024, "height": 768, "scale": 2, "transform": 0, "x": 0, "y": 0,
        })
        self.assertEqual(center, (256, 192))
        for scenario, expected in (
            ("same-slice-motion", {0}),
            ("cross-slice-motion", set(range(9))),
        ):
            with self.subTest(scenario=scenario):
                seen = set()
                for step in range(60):
                    x, y = BENCHMARK["point_on_path"](scenario, center, step / 60)
                    dx, dy = x - center[0], y - center[1]
                    self.assertLess(math.hypot(dx, dy), BENCHMARK["DIAMETER"] / 2)
                    angle = (math.atan2(dy, dx) + math.pi / 2 + math.pi / 9) % math.tau
                    seen.add(int(angle / (math.tau / 9)))
                self.assertEqual(seen, expected)

    def test_parse_perf_stats(self):
        parse = BENCHMARK["parse_stat"]
        self.assertEqual(parse("4118.5;msec;task-clock;\n11852;;context-switches;"), (4118.5, 11852))
        with self.assertRaises(RuntimeError):
            parse("<not counted>;msec;task-clock;\n11852;;context-switches;")

    def test_offscreen_summary_reports_medians(self):
        with tempfile.TemporaryDirectory() as work:
            report = Path(work) / "offscreen.csv"
            report.write_text(
                "scenario,run,events,redraws,elapsed_ms\n"
                "cross-slice-motion,1,450,270,5.000\n"
                "cross-slice-motion,2,450,272,4.000\n"
                "cross-slice-motion,3,450,271,6.000\n"
            )
            summary = subprocess.check_output(
                [sys.executable, ROOT / "scripts" / "benchmark-summary.py", report], text=True,
            )
            self.assertIn("| cross-slice-motion | 3 | 271 | 5.000 |", summary)

    def test_summary_picks_the_compatible_baseline(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name, commit, hz, cpu in (
                ("01-before", "12345678", 15, 4000),
                ("02-incompatible", "87654321", 30, 600),
                ("03-after", "87654321", 15, 600),
            ):
                report = root / name
                report.mkdir()
                metadata = dict(commit=commit, seconds=30, motion_hz=hz, wheel_diameter=320)
                (report / "metadata.json").write_text(json.dumps(metadata))
                with (report / "medians.csv").open("w", newline="") as file:
                    writer = csv.writer(file)
                    writer.writerow(["scenario", "runs", "cpu_ms", "context_switches"])
                    writer.writerows((scenario, 3, cpu, 200) for scenario in SCENARIOS)
            partial = root / "04-incomplete"
            partial.mkdir()
            (partial / "runs.csv").write_text("scenario,run\nclosed-idle,1\n")
            summary = subprocess.check_output(
                [sys.executable, ROOT / "compare-benchmarks.py", root], text=True,
            )
            self.assertIn("Baseline:  01-before", summary)
            self.assertIn("Candidate: 03-after", summary)
            self.assertIn("-85.0%", summary)


if __name__ == "__main__":
    unittest.main()
