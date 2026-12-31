# Wheel Benchmark Specification

## Purpose

Measure the cost of wheel hover handling in two environments. The live benchmark measures launcher CPU usage in Hyprland; the offscreen benchmark counts redraws and measures elapsed time in CI. The two reports answer different questions and are not interchangeable performance baselines.

## Requirements

### Requirement: Repeatable live workload

The live driver SHALL use a temporary 320-logical-pixel wheel configuration and a fresh release launcher in `--test-mode` for each capture. It SHALL run as the desktop user on one Hyprland monitor of at least 360 × 360 logical pixels. It SHALL attempt to restore the original pointer position after measurement or preflight, including on failure.

#### Scenario: Default capture matrix
- **WHEN** a default benchmark completes
- **THEN** it has captured each of the following workloads three times for 30 seconds each, targeting 60 Hz for motion:

  | Scenario | Starting state and input during capture |
  | --- | --- |
  | `closed-idle` | Wheel closed; pointer stationary outside the wheel area |
  | `open-idle` | Wheel shown on startup; pointer stationary in the top slice |
  | `same-slice-motion` | Wheel shown on startup; pointer oscillates within the top slice |
  | `cross-slice-motion` | Wheel shown on startup; pointer circles through all nine slices |

- **AND** opening the wheel does not require keyboard injection.

#### Scenario: Preflight cannot verify input
- **WHEN** the driver cannot verify the visible wheel's input region, cursor placement, or delivery of pointer motion
- **THEN** it stops before collecting timed samples. Wayland tracing used for preflight is disabled during measurement.

#### Scenario: Driver falls behind
- **WHEN** fewer than 95% of the scheduled motion updates (`seconds × hz − 1`) are sent
- **THEN** the capture fails rather than contributing a low-input sample to the medians.

### Requirement: Launcher-only CPU reports

The live benchmark SHALL attach `perf stat` to the launcher PID, excluding the compositor and input driver. It SHALL report task-clock in milliseconds and context switches, and reject captures with missing or uncounted metrics.

#### Scenario: Completed live report
- **WHEN** all configured repetitions have produced valid samples
- **THEN** the report directory contains per-run measurements in `runs.csv`, per-scenario medians in `medians.csv`, raw perf and launcher logs, and `metadata.json` identifying the build, monitor, compositor and workload settings.
- **AND** the default same-slice flamegraph is a separate capture that does not contribute to the medians; `--no-flamegraph` skips it.

### Requirement: Comparable live baselines

The comparison tool SHALL compare median CPU milliseconds and context switches for all four live scenarios. Reports with missing or duplicate scenarios SHALL NOT be used as completed reports.

#### Scenario: Select a baseline automatically
- **WHEN** no reports are named
- **THEN** the tool uses the latest completed candidate by `medians.csv` modification time and considers only earlier baselines with matching settings wherever both reports record them: duration, motion rate, wheel diameter, monitor width, height, scale, transform and refresh rate.
- **AND** it selects the most recent compatible report from a known different commit if possible, otherwise the most recent compatible report. If none exists it reports an error.

#### Scenario: Explicit settings mismatch
- **WHEN** the user names two distinct completed reports with different recorded settings
- **THEN** the tool prints the comparison with a warning identifying the mismatches.

### Requirement: Offscreen redraw measurements

The offscreen benchmark SHALL exercise the wheel canvas without a compositor on a 320 × 320 surface. For each run it SHALL prepaint the initial position outside the timed interval, then process 450 simulated motion events, rendering and counting a frame only when the canvas requests one.

#### Scenario: Pointer stays in one hover state
- **WHEN** `same-slice-motion` stays within the top slice or `outside-motion` stays outside the wheel
- **THEN** there are no motion-triggered redraws after prepaint.

#### Scenario: Pointer crosses slice boundaries
- **WHEN** `cross-slice-motion` circles the wheel once per 15 events
- **THEN** the redraw count reflects changes of hovered slice rather than the total number of motion events.

### Requirement: CI benchmark publication

CI SHALL run the offscreen benchmark explicitly in release mode after checks pass on a push or pull request. Elapsed times SHALL be reported as hosted-runner observations, not live launcher CPU measurements or fixed timing thresholds.

#### Scenario: Successful benchmark job
- **WHEN** all three repetitions of each offscreen scenario complete
- **THEN** `offscreen.csv` records `scenario,run,events,redraws,elapsed_ms`, and the job summary shows median redraws and median elapsed milliseconds per scenario.
- **AND** the downloadable `wheel-benchmark-*` artifact includes the CSV, `summary.md` and `environment.txt` with commit, compiler, OS and CPU details.
