# Build diary

Status: first implementation built and unit-tested; live Hyprland verification is pending.

## Confirmed decisions

- Use Rust with `iced_layershell`. Cargo dependencies are allowed. Configured app slices call `gtk-launch`; unconfigured and system-control slices remain mocked.
- Register the global activation key via the compositor's experimental `xx_hotkey_v1` protocol. The launcher no longer uses evdev, keyboard device permissions, or Hyprland binds. The evdev probe remains a standalone diagnostic.
- Default to Left Super (`Super_L`, with `KEY_LEFTMETA` retained as an alias). Allow the activation key, double-tap window (default 500 ms), and circle size to be configured in `~/.config/circl.conf`.
- Two taps open the wheel; another pair dismisses without selecting. A lone modifier is reported only when released, so the former press-and-hold interaction is no longer used. Clicking a slice plays feedback before closing; a configured app is launched afterward.
- Support only one monitor. If more than one Wayland output is detected, log the count and why it is unsupported, then exit.

## Tasks

- [x] Review `SPECS.md` and the local `caps-toast` evdev implementation.
- [x] Confirm activation key, input source, release behavior, monitor support, and dependency policy.
- [x] Scaffold the Rust package and implement Wayland output validation at startup and on output changes.
- [x] Add config loading, the evdev subscription, and unit tests for the gesture state machine.
- [x] Implement the nine-slice overlay, hit testing, and mock click feedback.
- [x] Invert the teal label and white fill for the entire hovered slice, keeping click feedback distinct. Added a rendered-pixel regression test for coverage from center to rim.
- [x] Document keyboard access and run formatting, Clippy, unit tests, and a debug build.
- [x] Add an evdev keyboard probe script for userspace testing, including Arch/VirtualBox instructions.
- [x] Preserve overlay alpha using Tiny Skia and alpha-enabled Wayland shared-memory buffers.
- [x] Add a 30-second CPU profiling script that outputs a flamegraph SVG, with opt-in elevation for `perf` when required by the guest.
- [x] Generate Rust client bindings for `xx_hotkey_v1`. The user confirmed their Hyprland session advertises the manager.
- [x] Confirm the replacement gesture: double-tap Left Super to open, with no hold.
- [x] Wire the Wayland hotkey into the existing output watcher, handle denial and revocation, and remove evdev from the launcher.
- [x] Add an automated four-scenario CPU benchmark with repeatable input, CSV medians, and a separate flamegraph capture.
- [x] Reduce the benchmark-only wheel to 320 logical pixels for smaller VM displays.
- [x] Add `--show-on-start` and use it in the benchmark instead of synthetic keyboard events or `ydotoold`.
- [x] Record the open-idle and same-slice CPU baseline in the Arch guest before changing hover redraw behavior.
- [x] Redraw on hover transitions only: enter a slice, change slices, or leave the wheel. Keep click feedback animated.
- [x] Add a CLI summary for completed benchmark reports, with automatic matching and explicit baseline/candidate selection.
- [x] Compare the redraw optimization at 15 Hz: same-slice CPU time decreased by 83.9%.
- [x] Add an optional `[apps]` section and example Arch desktop entry IDs for the five app slices.
- [x] Wire configured app slices to `gtk-launch`, warn at startup when the helper is missing, and leave system controls mocked.
- [x] Add `--test-mode` to mock every click, and use it in the benchmark and profiler.
- [x] Run Rust, Bash, and Python checks on every push and PR in Ubuntu CI, then upload an offscreen wheel benchmark report.
- [x] Keep the adjacent-slice pixel check away from the label so system font differences don't affect the fill assertion.
- [x] Extract the CI benchmark summary script and run Python checks and reporting through `uv`.
- [x] Make startup hotkey registration explicit (`Pending`, `Bound`, `Failed`). Denial and revocation retain the first error; queued events cannot reactivate a failed binding. Five Wayland/protocol unit tests and Clippy passed in an isolated module harness on macOS.
- [ ] Run the README smoke test in a live Hyprland session, including the new double-tap gesture.

## Hover CPU baseline

Arch VirtualBox guest, 320-logical-pixel benchmark wheel, `--hz 15`, before redraw optimization. The user reported 786 ms of CPU time for open idle and 4,118 ms for same-slice motion (about 5.2× idle). Compare the same two scenarios at 15 Hz with the same capture duration and VM settings. The report file was not shared, so the exact duration and run count were not independently verified.

After `810c746`, the user reported **83.9% lower CPU time** in same-slice motion at 15 Hz and lower CPU time in cross-slice motion (exact change not reported). Context switches changed by +5.1% closed-idle, −14.1% open-idle, −16.4% same-slice, and −1.6% cross-slice.

## Verification notes

- Used the local `caps-toast` Nix development shell for the Rust build and checks.
- Confirmed that launching without a reachable Wayland compositor logs an error and exits with status 1. This session did not have a reachable Hyprland compositor or read access to the matching keyboard, so focus, click-through, and hotplug still need live verification.
- The user confirmed the launcher opens in their Arch VirtualBox guest, but reported a black background. The overlay now explicitly uses the software renderer and a locally patched Softbuffer Wayland backend that preserves alpha. Build, Clippy, and 11 tests passed; the visual result still needs verification in the guest.

## Wheel benchmark specification check

- Documented the existing live and offscreen benchmark contracts in `openspec/specs/wheel-benchmark/spec.md`; no workload or threshold changed.
- Checked the [successful CI run for `6078ff1`](https://github.com/miguelgargs/circle-launcher/actions/runs/52176621646). Across three runs of 450 events each, median redraws were 0 for same-slice, 270 for cross-slice, and 0 for outside motion. Corresponding median elapsed times were 0.023, 353.405, and 0.009 ms. These are offscreen observations, not a new Hyprland CPU baseline.
- All four Python benchmark-tool fixture tests passed locally. No live measurements were taken on this macOS host.
