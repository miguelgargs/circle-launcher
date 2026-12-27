#!/usr/bin/env python3
"""Summarize two completed wheel CPU benchmarks."""

import argparse
import csv
import json
import math
import sys
from dataclasses import dataclass
from pathlib import Path


SCENARIOS = ("closed-idle", "open-idle", "same-slice-motion", "cross-slice-motion")
SETTINGS = ("seconds", "motion_hz", "wheel_diameter")
DISPLAY_SETTINGS = ("width", "height", "scale", "transform", "refreshRate")


@dataclass(frozen=True)
class Sample:
    cpu_ms: float
    switches: float
    runs: int


@dataclass(frozen=True)
class Benchmark:
    directory: Path
    modified: int
    metadata: dict
    samples: dict[str, Sample]

    @property
    def commit(self):
        return self.metadata.get("commit")

    @property
    def label(self):
        return f"{self.directory.name} ({self.commit[:8] if self.commit else 'unknown commit'})"


def load_report(directory):
    report = directory / "medians.csv"
    with report.open(newline="") as file:
        samples = {}
        for row in csv.DictReader(file):
            scenario = row["scenario"]
            if scenario not in SCENARIOS or scenario in samples:
                raise ValueError(f"unexpected or duplicate scenario: {scenario}")
            cpu, switches = float(row["cpu_ms"]), float(row["context_switches"])
            runs = int(row["runs"])
            if runs < 1 or not all(math.isfinite(x) and x >= 0 for x in (cpu, switches)):
                raise ValueError(f"invalid metrics for {scenario}")
            samples[scenario] = Sample(cpu, switches, runs)
    if set(samples) != set(SCENARIOS):
        raise ValueError("report is missing one or more scenarios")
    metadata_path = directory / "metadata.json"
    metadata = json.loads(metadata_path.read_text()) if metadata_path.is_file() else {}
    if not isinstance(metadata, dict):
        raise ValueError("metadata is not a JSON object")
    return Benchmark(directory, report.stat().st_mtime_ns, metadata, samples)


def settings(report):
    metadata = report.metadata
    monitor = metadata.get("monitor") or {}
    return {
        **{key: metadata[key] for key in SETTINGS if key in metadata},
        **{f"monitor.{key}": monitor[key] for key in DISPLAY_SETTINGS if key in monitor},
    }


def differences(baseline, candidate):
    old, new = settings(baseline), settings(candidate)
    return [f"{key}: {old[key]} → {new[key]}" for key in old.keys() & new.keys()
            if old[key] != new[key]]


def select_reports(reports, baseline_name, candidate_name):
    by_name = {report.directory.name: report for report in reports}
    for name in (baseline_name, candidate_name):
        if name is not None and name not in by_name:
            raise ValueError(f"no completed report named {name!r}; use --list to see available runs")
    candidate = by_name[candidate_name] if candidate_name else reports[-1]
    if baseline_name:
        baseline = by_name[baseline_name]
        if baseline == candidate:
            raise ValueError("baseline and candidate must be different runs")
        return baseline, candidate

    previous = reports[:reports.index(candidate)]
    compatible = [report for report in previous if not differences(report, candidate)]
    if not compatible:
        raise ValueError("no earlier run with matching settings; use --list or select --baseline explicitly")
    # Prefer the last comparable build other than the candidate's, but also
    # support repeatability checks between runs of the same commit.
    older_builds = [report for report in compatible
                    if report.commit and candidate.commit and report.commit != candidate.commit]
    return (older_builds or compatible)[-1], candidate


def delta(old, new):
    if old == 0:
        return "0.0%" if new == 0 else "n/a"
    return f"{100 * (new - old) / old:+.1f}%"


def print_summary(baseline, candidate):
    print(f"Baseline:  {baseline.label}")
    print(f"Candidate: {candidate.label}")
    common = settings(candidate)
    print("Settings:  " + ", ".join(f"{key}={common.get(key, '?')}" for key in SETTINGS))
    mismatches = differences(baseline, candidate)
    if mismatches:
        print("WARNING: settings differ (" + "; ".join(sorted(mismatches)) + ").")
    if not all(key in settings(report) for report in (baseline, candidate) for key in SETTINGS):
        print("WARNING: missing benchmark metadata; cannot verify all settings match.")
    old_hyprland, new_hyprland = (r.metadata.get("hyprland") for r in (baseline, candidate))
    if old_hyprland and new_hyprland and old_hyprland != new_hyprland:
        print("WARNING: Hyprland versions differ.")

    print("\nScenario              CPU ms (old → new)   Change      Switches (old → new)   Change")
    for scenario in SCENARIOS:
        old, new = baseline.samples[scenario], candidate.samples[scenario]
        cpu = f"{old.cpu_ms:,.1f} → {new.cpu_ms:,.1f}"
        switches = f"{old.switches:,g} → {new.switches:,g}"
        print(f"{scenario:<21} {cpu:>19} {delta(old.cpu_ms, new.cpu_ms):>8}"
              f" {switches:>24} {delta(old.switches, new.switches):>8}")
    if any(baseline.samples[s].runs != candidate.samples[s].runs for s in SCENARIOS):
        print("\nNote: the reports used different repetition counts.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", nargs="?", type=Path,
                        help="directory containing reports (default: ./benchmarks or target/benchmarks)")
    parser.add_argument("--list", action="store_true", help="list completed benchmark runs")
    parser.add_argument("--baseline", help="baseline subdirectory name")
    parser.add_argument("--candidate", help="candidate subdirectory name (default: latest complete run)")
    args = parser.parse_args()
    root = args.directory
    if root is None:
        local = Path("benchmarks")
        root = local if local.is_dir() else Path(__file__).resolve().parent / "target" / "benchmarks"
    if not root.is_dir():
        parser.exit(1, f"compare-benchmarks: directory not found: {root}\n")

    reports = []
    for report in sorted(root.glob("*/medians.csv")):
        try:
            reports.append(load_report(report.parent))
        except (OSError, KeyError, TypeError, ValueError) as error:
            print(f"Skipping {report.parent.name}: {error}", file=sys.stderr)
    reports.sort(key=lambda report: (report.modified, report.directory.name))
    if not reports:
        parser.exit(1, f"compare-benchmarks: no completed reports in {root}\n")
    if args.list:
        for report in reports:
            meta = report.metadata
            print(f"{report.label}: {meta.get('motion_hz', '?')} Hz, "
                  f"{meta.get('seconds', '?')} s, wheel {meta.get('wheel_diameter', '?')} px")
        return
    try:
        baseline, candidate = select_reports(reports, args.baseline, args.candidate)
    except ValueError as error:
        parser.exit(1, f"compare-benchmarks: {error}\n")
    print_summary(baseline, candidate)


if __name__ == "__main__":
    main()
