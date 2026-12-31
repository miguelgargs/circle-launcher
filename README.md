# circle-launcher

A Rust / `iced_layershell` overlay for single-monitor Hyprland sessions. Tap and release Left Super twice within 500 ms to open the wheel. Double-tap again to dismiss without selecting, or click a slice for brief feedback before running its action. Configured app slices launch desktop entries; system controls still log mock actions and do not change settings.

## Run

Build with a recent Rust toolchain and run as your desktop user from a Hyprland session:

```sh
cargo run --locked
```

To show the wheel immediately without a double tap, run `cargo run --locked -- --show-on-start`. Click a slice or double-tap the hotkey to dismiss it as usual.

To test the wheel with no real actions, run `cargo run --locked -- --test-mode`. All slices log `mock click` and play the usual feedback, even if `[apps]` is configured. This mode doesn't require `gtk-launch` and can be combined with `--show-on-start`.

The compositor must advertise the experimental `xx_hotkey_manager_v1` protocol and accept the launcher’s binding. Check from your Hyprland session with `wayland-info | grep xx_hotkey_manager_v1` (`wayland-utils` on Arch). No Hyprland key binds, raw keyboard permissions, or root access are needed. The launcher exits with a reason if the protocol is unavailable or the binding is denied or revoked.

## Check keyboard events in an Arch VirtualBox guest

This optional diagnostic is separate from the launcher. Run these commands **inside the guest** only if you need to troubleshoot VirtualBox keyboard input:

```sh
sudo pacman -S --needed acl evtest
./setup-keyboard.sh --list
./setup-keyboard.sh /dev/input/eventN  # replace eventN with the keyboard from the list
```

The script grants read access to your current user on just the selected device if needed, then runs `evtest` without `sudo`. It prints the revocation command if it added a grant. The grant applies to the current device node, not future reboots or reconnects. Stop with Ctrl+C, and avoid typing passwords while testing.

VirtualBox's default virtual keyboard may appear as `AT Translated Set 2 keyboard`. Capture input in the VM, then check for `KEY_LEFTMETA` with value `1` on press and `0` on release. If it never appears, check whether the host desktop or VirtualBox is intercepting the key.

## Configuration

Copy [`circl.conf.example`](circl.conf.example) to `~/.config/circl.conf` (or `$XDG_CONFIG_HOME/circl.conf`) and restart the launcher. If no file exists, it uses the example wheel and hotkey defaults. Use an unshifted XKB keysym name such as `Super_R` to change the activation key. Existing `KEY_LEFTMETA` and `KEY_RIGHTMETA` settings still work as aliases. Other keysym names are resolved through `libxkbcommon`. The compositor may deny some shortcuts; if it accepts a non-modifier binding, the protocol consumes that key's press and release rather than forwarding them to the focused app. `circle_size` is the diameter in logical pixels (1–2048).

The example also includes `[apps]` entries for Arch: Thunar, Firefox, KCalc, Code - OSS, and Spotify. Use desktop entry IDs such as `code-oss.desktop`, not full paths or shell commands. To find the IDs shipped with an installed Arch package, run `pacman -Ql code | grep '/share/applications/.*\.desktop$'` (replace `code` as needed). Omitted entries and system-control slices log a mock action. Configured slices run `gtk-launch` after the click animation; on Arch, install the helper with `sudo pacman -S gtk3`. No GNOME desktop is required. If the helper is missing, the launcher warns at startup but still opens the wheel. Launch errors are printed to the terminal.

## Automated CPU benchmark

See the [wheel benchmark specification](openspec/specs/wheel-benchmark/spec.md) for the live workloads, baseline matching rules, and offscreen CI report contract.

Run this in a single-monitor, Lua-configured Hyprland session. Stop any running launcher, switch to an empty workspace, and leave the keyboard and pointer alone while the benchmark runs. It uses a temporary launcher config (320-logical-pixel wheel) and restores the cursor when it exits. The screen must be at least 360 × 360 logical pixels. No renderer changes or permanent Hyprland settings are needed.

On Arch, install the benchmark-only tools:

```sh
sudo pacman -S --needed perf python
cargo install flamegraph --locked
```

Run the benchmark as your desktop user:

```sh
./benchmark-wheel.py --sudo-perf
```

Omit `--sudo-perf` if your user can already run `perf`. The benchmark opens the wheel with `--show-on-start` and verifies that the compositor delivers pointer motion. Then it records 30 seconds each of closed idle, open idle, motion within one slice, and motion across slices, three times. Hyprland's cursor dispatcher moves the pointer through the same coordinates on every run. No `ydotool` daemon or synthetic keyboard input is needed. The launcher runs in `--test-mode`, so clicks can't start other apps. Only launcher CPU is measured, not the compositor or the benchmark driver.

Results go to `target/benchmarks/<timestamp>/`: `runs.csv`, `medians.csv`, raw `perf` logs, session metadata, and a separate `same-slice-motion.svg` flamegraph. Use `--seconds 3 --runs 1 --no-flamegraph` for a quick smoke test, not a reference baseline. If the driver cannot keep up, use the same lower `--hz` for both builds you compare.

To compare completed benchmarks, run:

```sh
./compare-benchmarks.py                   # latest run vs. an earlier compatible run
./compare-benchmarks.py benchmarks --list # list reports copied into ./benchmarks
./compare-benchmarks.py benchmarks --baseline before --candidate after
```

The comparison shows median CPU time and context switches for all four scenarios. Negative changes mean less CPU time or fewer context switches. The automatic comparison checks the motion rate, capture duration, wheel size, and display settings when those are recorded.

## Profile CPU usage

In the Hyprland session you want to measure, install `perf` (`sudo pacman -S --needed perf` on Arch) and `flamegraph` (`cargo install flamegraph --locked`), then run:

```sh
./profile-wheel.sh
```

Once recording starts, open the wheel repeatedly, sweep across slices, and click a few. The profiler runs the launcher in `--test-mode`, so clicks won't start other apps. After 30 seconds the script stops the launcher and writes `target/profiles/wheel-active.svg`. To measure idle CPU usage, run `./profile-wheel.sh target/profiles/wheel-idle.svg` and leave the launcher idle. Run the script as your desktop user, not as root. If unprivileged `perf` cannot open `cpu-clock:u` but `sudo perf` works, run `./profile-wheel.sh --sudo-perf`. This elevates the capture and hands the perf data back to your user; the launcher and SVG generation still run unprivileged.

## CI reports

GitHub Actions runs Rust formatting, Clippy, unit tests, ShellCheck, and Python fixture tests on every push and pull request. After they pass, the **benchmark** job runs the wheel’s pointer and rendering code offscreen on an Ubuntu runner. The Actions run summary shows median redraw counts and elapsed time; download the `wheel-benchmark-*` artifact for raw CSV, the summary, and runner details.

The CI benchmark tests same-slice, cross-slice, and outside motion without Wayland. Its redraw counts are useful for catching regressions, but its timings are not directly comparable to the live `benchmark-wheel.py` CPU results from Hyprland.

## Verify

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

On Hyprland, check that a single Left Super tap does nothing, two quick taps open the wheel on the second release, and another pair dismisses it without selecting. The wheel should take no keyboard focus or desktop space and leave the desktop visible outside the circle. Outside clicks should reach the application underneath. A configured slice should show feedback before launching its app once; an unconfigured or system-control slice should show the same feedback and print one `mock click` line. With multiple enabled outputs, the launcher should log the output count and exit nonzero; try plugging in a second monitor while it runs, too.
