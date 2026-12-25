# circle-launcher

A Rust / `iced_layershell` overlay for single-monitor Hyprland sessions. Tap Left Super, then press it again within 500 ms and keep holding it. Release anywhere to dismiss without selecting, or click a slice while holding the key to get a brief animation and a debug message. The actions are mocks: they don't launch apps or change settings.

## Run

Build with a recent Rust toolchain and run as your desktop user from a Hyprland session:

```sh
cargo run --locked
```

The launcher uses evdev directly; no Hyprland key binds are needed. Like `caps-toast`, it watches the first readable input device with `kb` in its name (case-insensitive) that supports the configured key. Check `/dev/input/by-id/` to identify your keyboard. If you grant read access, grant it only to the intended device: read access exposes that keyboard's keystrokes. Do not run the launcher as root. The launcher filters out unrelated key events and does not grab the device.

## Check keyboard events in an Arch VirtualBox guest

Run these commands **inside the guest**:

```sh
sudo pacman -S --needed acl evtest
./setup-keyboard.sh --list
./setup-keyboard.sh /dev/input/eventN  # replace eventN with the keyboard from the list
```

The script grants read access to your current user on just the selected device if needed, then runs `evtest` without `sudo`. It prints the revocation command if it added a grant. The grant applies to the current device node, not future reboots or reconnects. Stop with Ctrl+C, and avoid typing passwords while testing.

VirtualBox's default virtual keyboard may appear as `AT Translated Set 2 keyboard`. Capture input in the VM, then check for `KEY_LEFTMETA` with value `1` on press and `0` on release. If it never appears, check whether the host desktop or VirtualBox is intercepting the key. If `evtest` sees the key but the launcher still cannot find the keyboard, note that the launcher currently requires `kb` in the device name; granting access does not change the name.

## Configuration

Copy [`circl.conf.example`](circl.conf.example) to `~/.config/circl.conf` (or `$XDG_CONFIG_HOME/circl.conf`) and restart the launcher. If no file exists, it uses the example defaults. Use an evdev key name such as `KEY_RIGHTMETA` to change the activation key. `circle_size` is the diameter in logical pixels (1–2048).

## Verify

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

On Hyprland, check that the wheel opens on the second press, takes no keyboard focus or desktop space, and leaves the desktop visible outside the circle with no black rectangle. Clicks outside the circle should reach the application underneath. Check that release inside and outside both dismiss, and that clicking a slice prints one `mock click` line and shows feedback before hiding. With multiple enabled outputs, the launcher should log the output count and exit nonzero; try plugging in a second monitor while it runs, too.
