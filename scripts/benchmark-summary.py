#!/usr/bin/env python3
"""Print a Markdown summary of the offscreen wheel benchmark CSV."""

import argparse
import csv
import statistics
from collections import defaultdict
from pathlib import Path


def summarize(csv_path):
    runs = defaultdict(list)
    with csv_path.open(newline="") as csv_file:
        for row in csv.DictReader(csv_file):
            runs[row["scenario"]].append((int(row["redraws"]), float(row["elapsed_ms"])))
    if not runs:
        raise ValueError("benchmark CSV contains no runs")

    lines = [
        "## Offscreen wheel benchmark",
        "320 logical pixels, 450 simulated motion events per run.",
        "Timings use the hosted runner, not the live Hyprland benchmark.",
        "",
        "| Scenario | Runs | Median redraws | Median elapsed (ms) |",
        "| --- | ---: | ---: | ---: |",
    ]
    for name, rows in runs.items():
        redraws, elapsed = zip(*rows)
        frames = statistics.median(redraws)
        duration = statistics.median(elapsed)
        lines.append(f"| {name} | {len(rows)} | {frames:g} | {duration:.3f} |")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv_path", type=Path, help="offscreen benchmark CSV")
    args = parser.parse_args()
    try:
        print(summarize(args.csv_path))
    except (OSError, KeyError, TypeError, ValueError, csv.Error) as error:
        parser.exit(1, f"benchmark-summary: {error}\n")


if __name__ == "__main__":
    main()
