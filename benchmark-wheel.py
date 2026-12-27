#!/usr/bin/env python3
"""Collect a repeatable CPU baseline for the Wayland wheel in Hyprland."""

import argparse
import csv
import json
import math
import os
import re
import shlex
import shutil
import signal
import statistics
import subprocess as sp
import sys
import tempfile
import time
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path


ROOT = Path(__file__).resolve().parent
DIAMETER = 320
SCENARIOS = ("closed-idle", "open-idle", "same-slice-motion", "cross-slice-motion")
ENV = {**os.environ, "LC_ALL": "C"}
ENV.pop("WAYLAND_DEBUG", None)


def command(*args):
    result = sp.run(args, cwd=ROOT, env=ENV, text=True, timeout=5, capture_output=True)
    if result.returncode:
        details = "\n".join(text.strip() for text in (result.stdout, result.stderr) if text.strip())
        message = f"{shlex.join(args)} exited with status {result.returncode}"
        raise RuntimeError(f"{message}: {details}" if details else message)
    return result.stdout.strip()


def cursor_position():
    position = json.loads(command("hyprctl", "-j", "cursorpos"))
    return position["x"], position["y"]


def move(point):
    x, y = point
    reply = command("hyprctl", "dispatch", f"hl.dsp.cursor.move({{ x = {x}, y = {y} }})")
    if reply != "ok":
        raise RuntimeError(f"Hyprland refused the cursor move: {reply}")


def monitor_geometry(monitor):
    width, height = monitor["width"], monitor["height"]
    if monitor["transform"] % 2:
        width, height = height, width
    width, height = width / monitor["scale"], height / monitor["scale"]
    minimum = DIAMETER + 40
    if min(width, height) < minimum:
        raise RuntimeError(
            f"benchmark needs at least {minimum} × {minimum} logical pixels "
            f"(current output: {width:.0f} × {height:.0f})"
        )
    x, y = monitor["x"], monitor["y"]
    return (round(x + width / 2), round(y + height / 2)), (x + 12, y + 12)


def point_on_path(scenario, center, elapsed):
    phase = math.tau * elapsed
    # The first slice is centered at the top and spans ±20 degrees.
    angle = -math.pi / 2 + (
        math.radians(12) * math.sin(phase) if scenario == "same-slice-motion" else phase
    )
    radius = DIAMETER * 0.32
    return (round(center[0] + radius * math.cos(angle)),
            round(center[1] + radius * math.sin(angle)))


@contextmanager
def launcher(binary, config, log, *, show_on_start=False, trace=False):
    args = [str(binary), "--test-mode"]
    if show_on_start:
        args.append("--show-on-start")
    env = {**ENV, "XDG_CONFIG_HOME": str(config)}
    if trace:
        env["WAYLAND_DEBUG"] = "1"
    with log.open("w") as output, sp.Popen(
        args, cwd=ROOT, env=env, stdout=output, stderr=sp.STDOUT,
        start_new_session=True,
    ) as app:
        try:
            yield app
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=3)
                except sp.TimeoutExpired:
                    app.kill()
                    app.wait()


def check_alive(app, log):
    if app.poll() is not None:
        raise RuntimeError(f"launcher exited with status {app.returncode}; see {log}")


def preflight(binary, config, output, center, outside):
    """Verify startup visibility and motion delivery without tracing measured runs."""
    log = output / "preflight-wayland.log"
    move(outside)
    with launcher(binary, config, log, show_on_start=True, trace=True) as app:
        deadline = time.monotonic() + 5
        while not re.search(r"wl_region[^\s.]*\.add\(", log.read_text(errors="replace")):
            check_alive(app, log)
            if time.monotonic() >= deadline:
                raise RuntimeError(f"launcher did not set a visible wheel's input region; see {log}")
            time.sleep(0.05)
        move(point_on_path("same-slice-motion", center, 0))
        time.sleep(0.15)
        target = point_on_path("same-slice-motion", center, 0.25)
        move(target)
        time.sleep(0.15)
        actual = cursor_position()
        trace = log.read_text(errors="replace")
        if math.dist(actual, target) > 2:
            raise RuntimeError(f"Hyprland cursor did not reach {target} (got {actual})")
        if not re.search(r"wl_pointer[^\s.]*\.motion\(", trace):
            raise RuntimeError(f"launcher did not receive pointer motion; see {log}")


def capture(binary, config, center, outside, scenario, seconds, hz, perf_args, log, perf_log):
    move(outside)
    show_on_start = scenario != "closed-idle"
    with launcher(binary, config, log, show_on_start=show_on_start) as app:
        time.sleep(1)
        check_alive(app, log)
        if show_on_start:
            move(point_on_path(scenario, center, 0))
            time.sleep(0.3)
        moves = 0
        with perf_log.open("w") as output, sp.Popen(
            [*perf_args, "-p", str(app.pid), "--", "sleep", str(seconds)],
            cwd=ROOT, env=ENV, stdout=output, stderr=sp.STDOUT,
        ) as perf:
            start = time.monotonic()
            try:
                if scenario.endswith("-motion"):
                    step = 1
                    while step < seconds * hz:
                        time.sleep(max(0, start + step / hz - time.monotonic()))
                        elapsed = time.monotonic() - start
                        if perf.poll() is not None or elapsed >= seconds:
                            break
                        move(point_on_path(scenario, center, step / hz))
                        moves += 1
                        # Skip missed ticks rather than bursting cursor moves to catch up.
                        step = max(step + 1, math.ceil((time.monotonic() - start) * hz))
                status = perf.wait(timeout=max(0.1, start + seconds + 5 - time.monotonic()))
            except BaseException:
                if perf.poll() is None:
                    perf.send_signal(signal.SIGINT)
                try:
                    perf.wait(timeout=5)
                except sp.TimeoutExpired:
                    perf.kill()
                    perf.wait()
                raise
        wall_seconds = time.monotonic() - start
        check_alive(app, log)
        if status != 0:
            raise RuntimeError(f"perf exited with status {status}; see {perf_log}")
        if scenario.endswith("-motion") and moves < 0.95 * (seconds * hz - 1):
            raise RuntimeError(f"only sent {moves} cursor moves; rerun both builds with a lower --hz")
        return wall_seconds, moves


def parse_stat(text):
    metrics = {}
    for line in text.splitlines():
        fields = line.split(";")
        if len(fields) >= 3 and fields[2].strip() in ("task-clock", "context-switches"):
            event = fields[2].strip()
            try:
                metrics[event] = float(fields[0].strip().replace(",", "."))
            except ValueError as error:
                raise RuntimeError(f"perf did not count {event}: {line}") from error
            if event == "task-clock" and fields[1].strip() != "msec":
                raise RuntimeError(f"unexpected task-clock unit: {line}")
    if metrics.keys() != {"task-clock", "context-switches"}:
        raise RuntimeError("perf output is missing task-clock or context-switches")
    return metrics["task-clock"], int(metrics["context-switches"])


def write_csv(path, rows):
    with path.open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def run(args):
    if os.geteuid() == 0:
        raise RuntimeError("run as your desktop user; use --sudo-perf to elevate only perf")
    commands = ["cargo", "git", "hyprctl", "perf"]
    if args.sudo_perf:
        commands.append("sudo")
    if not args.no_flamegraph:
        commands.append("flamegraph")
    missing = [name for name in commands if shutil.which(name) is None]
    if missing:
        raise RuntimeError(f"missing commands: {', '.join(missing)}; see README setup")
    monitors = json.loads(command("hyprctl", "-j", "monitors"))
    if len(monitors) != 1:
        raise RuntimeError("run the benchmark in a single-monitor Hyprland session")
    center, outside = monitor_geometry(monitors[0])
    original_cursor = cursor_position()
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    output = (args.output or ROOT / "target" / "benchmarks" / stamp).resolve()
    output.mkdir(parents=True, exist_ok=False)
    metadata = {
        "commit": command("git", "rev-parse", "HEAD"),
        "working_tree": command("git", "status", "--porcelain"),
        "hyprland": command("hyprctl", "version"),
        "monitor": monitors[0],
        "wheel_diameter": DIAMETER,
        "seconds": args.seconds,
        "runs": args.runs,
        "motion_hz": args.hz,
        "uname": command("uname", "-a"),
        "startup": "--test-mode for all scenarios; --show-on-start for open scenarios",
        "pointer_driver": "Hyprland Lua cursor.move",
    }
    (output / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(f"Benchmark output: {output}", flush=True)
    target = ROOT / "target" / "benchmark-build"
    flags = (ENV.get("RUSTFLAGS", "") + " -C force-frame-pointers=yes").strip()
    build_env = {**ENV, "RUSTFLAGS": flags, "CARGO_PROFILE_RELEASE_DEBUG": "1"}
    sp.run(["cargo", "build", "--release", "--locked", "--target-dir", str(target)],
           cwd=ROOT, env=build_env, check=True)
    binary = target / "release" / "circle-launcher"
    elevate = ["sudo", "-n", "--"] if args.sudo_perf else []
    if elevate:
        sp.run(["sudo", "-v"], check=True)
    stat = [*elevate, "perf", "stat", "--no-big-num", "-x", ";", "-e", "task-clock,context-switches"]
    rows = []
    try:
        with tempfile.TemporaryDirectory(prefix="circle-bench-config-") as temp:
            config = Path(temp)
            (config / "circl.conf").write_text(f"circle_size = {DIAMETER}\n")
            preflight(binary, config, output, center, outside)
            for index in range(1, args.runs + 1):
                for scenario in SCENARIOS:
                    print(f"Run {index}/{args.runs}: {scenario}", flush=True)
                    prefix = output / f"{scenario}-{index}"
                    perf_log = prefix.with_suffix(".perf.txt")
                    wall, moves = capture(binary, config, center, outside, scenario,
                                          args.seconds, args.hz, stat,
                                          prefix.with_suffix(".launcher.log"), perf_log)
                    cpu_ms, switches = parse_stat(perf_log.read_text())
                    rows.append(dict(scenario=scenario, run=index, wall_seconds=round(wall, 3),
                                     cpu_ms=cpu_ms, cpu_pct_one_core=round(cpu_ms / wall / 10, 3),
                                     context_switches=switches, cursor_moves=moves))
                    write_csv(output / "runs.csv", rows)
            medians = []
            for scenario in SCENARIOS:
                group = [row for row in rows if row["scenario"] == scenario]
                medians.append(dict(scenario=scenario, runs=len(group), **{
                    field: statistics.median(row[field] for row in group)
                    for field in ("cpu_ms", "cpu_pct_one_core", "context_switches", "cursor_moves")
                }))
            write_csv(output / "medians.csv", medians)
            if not args.no_flamegraph:
                print("Recording the separate same-slice flamegraph", flush=True)
                with tempfile.TemporaryDirectory(prefix="circle-bench-perf-") as perf_dir:
                    data = Path(perf_dir) / "perf.data"
                    record = [*elevate, "perf", "record", "-e", "cpu-clock:u", "-F", "199",
                              "--call-graph", "fp", "-o", str(data)]
                    capture(binary, config, center, outside, "same-slice-motion", args.seconds,
                            args.hz, record, output / "flamegraph.launcher.log",
                            output / "flamegraph.perf.txt")
                    if elevate:
                        sp.run([*elevate, "chown", "--", f"{os.getuid()}:{os.getgid()}", str(data)], check=True)
                    sp.run(["flamegraph", "--perfdata", str(data), "-o",
                            str(output / "same-slice-motion.svg")], env=ENV, check=True)
    finally:
        try:
            move(original_cursor)
        except (RuntimeError, sp.SubprocessError) as error:
            print(f"Could not restore the cursor: {error}", file=sys.stderr)
    print(f"Benchmark complete: {output / 'medians.csv'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sudo-perf", action="store_true", help="elevate perf if the guest blocks sampling")
    parser.add_argument("--seconds", type=int, default=30, help="seconds per capture (default: 30)")
    parser.add_argument("--runs", type=int, default=3, help="repetitions per scenario (default: 3)")
    parser.add_argument("--hz", type=int, default=60, help="scripted motion updates per second (default: 60)")
    parser.add_argument("--output", type=Path, help="new output directory (default: target/benchmarks/<timestamp>)")
    parser.add_argument("--no-flamegraph", action="store_true", help="skip the extra flamegraph capture")
    args = parser.parse_args()
    if args.seconds < 1 or args.runs < 1 or args.hz < 1:
        parser.error("seconds, runs, and hz must all be positive")
    try:
        run(args)
    except (RuntimeError, ValueError, OSError, sp.SubprocessError) as error:
        parser.exit(1, f"benchmark-wheel: {error}\n")
    except KeyboardInterrupt:
        parser.exit(130, "benchmark-wheel: interrupted\n")


if __name__ == "__main__":
    main()
