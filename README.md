# circle-launcher

A Rust / `iced_layershell` overlay for single-monitor Hyprland sessions. Tap Left Super, then press it again within 500 ms and keep holding it. Release anywhere to dismiss without selecting, or click a slice while holding the key to get a brief animation and a debug message. The actions are mocks: they don't launch apps or change settings.

## Run

Build with a recent Rust toolchain and run as your desktop user from a Hyprland session:

```sh
cargo run --locked
```

The launcher uses evdev directly; no Hyprland key binds are needed. Like `caps-toast`, it watches the first readable input device with `kb` in its name (case-insensitive) that supports the configured key. Check `/dev/input/by-id/` to identify your keyboard. If you grant read access, grant it only to the intended device: read access exposes that keyboard's keystrokes. Do not run the launcher as root. The launcher filters out unrelated key events and does not grab the device.

## Configuration

Copy [`circl.conf.example`](circl.conf.example) to `~/.config/circl.conf` (or `$XDG_CONFIG_HOME/circl.conf`) and restart the launcher. If no file exists, it uses the example defaults. Use an evdev key name such as `KEY_RIGHTMETA` to change the activation key. `circle_size` is the diameter in logical pixels (1–2048).

## Verify

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

On Hyprland, check that the wheel opens on the second press, takes no keyboard focus or desktop space, and lets clicks outside the circle reach the application underneath. Check that release inside and outside both dismiss, and that clicking a slice prints one `mock click` line and shows feedback before hiding. With multiple enabled outputs, the launcher should log the output count and exit nonzero; try plugging in a second monitor while it runs, too.
