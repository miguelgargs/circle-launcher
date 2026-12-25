# Build diary

Status: first implementation built and unit-tested; live Hyprland verification is pending.

## Confirmed decisions

- Use Rust with `iced_layershell`. Cargo dependencies are allowed; mock all button actions.
- Read evdev directly, following `caps-toast`'s keyboard discovery and async Iced subscription pattern. Read key events rather than Caps Lock LED events. Do not use Hyprland binds or run the launcher as root; report missing keyboard read access.
- Default to Left Super (`KEY_LEFTMETA`). Allow the activation key, double-press window (default 500 ms), and circle size to be configured in `~/.config/circl.conf`.
- Open on the second press and stay open while the key is held. Ignore auto-repeat. Releasing inside or outside dismisses without selecting. Clicking a slice logs its mock action and plays click feedback before closing.
- Support only one monitor. If more than one Wayland output is detected, log the count and why it is unsupported, then exit.

## Tasks

- [x] Review `SPECS.md` and the local `caps-toast` evdev implementation.
- [x] Confirm activation key, input source, release behavior, monitor support, and dependency policy.
- [x] Scaffold the Rust package and implement Wayland output validation at startup and on output changes.
- [x] Add config loading, the evdev subscription, and unit tests for the gesture state machine.
- [x] Implement the nine-slice overlay, hit testing, and mock click feedback.
- [x] Document keyboard access and run formatting, Clippy, unit tests, and a debug build.
- [x] Add an evdev keyboard probe script for userspace testing, including Arch/VirtualBox instructions.
- [x] Preserve overlay alpha using Tiny Skia and alpha-enabled Wayland shared-memory buffers.
- [x] Add a 30-second CPU profiling script that outputs a flamegraph SVG, with opt-in elevation for `perf` when required by the guest.
- [ ] Run the README smoke test in a live Hyprland session, including the transparency fix in VirtualBox.

## Verification notes

- Used the local `caps-toast` Nix development shell for the Rust build and checks.
- Confirmed that launching without a reachable Wayland compositor logs an error and exits with status 1. This session did not have a reachable Hyprland compositor or read access to the matching keyboard, so focus, click-through, and hotplug still need live verification.
- The user confirmed the launcher opens in their Arch VirtualBox guest, but reported a black background. The overlay now explicitly uses the software renderer and a locally patched Softbuffer Wayland backend that preserves alpha. Build, Clippy, and 11 tests passed; the visual result still needs verification in the guest.
