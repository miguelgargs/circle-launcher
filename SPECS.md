# SPECS.md - circle-launcher

circle-launcher is an overlay for hyprland that allows users to perform quick gestures and actions à-la circular selector in FPS shooters (GTA, Wolfenstein, etc).

There is a configuration file in .config/circl.conf that lets users set it up to their liking.

### Requirements
- written in Rust with iced_layershell
- runs in the Wayland Layer::Overlay layer, on top of all other applications, and does not influence the desktop or the window disposition on screen.
- the compositor must support `xx_hotkey_v1`. The launcher registers a configurable global key (default Left Super) with Wayland, without reading evdev devices.
- the overlay appears when the registered hotkey fires twice within 0.5s (configurable). For Left Super this means tapping and releasing it twice, not holding it.
- another double tap dismisses the overlay without selecting. Clicking a slice plays feedback before closing the overlay.
- the overlay's design is a 2d circle, with buttons as a slice of the circle, with text labels that explain what they are or what they do. the size of the circle can be set in the configuration file. - example buttons in the overlay: FILE EXPLORER, WEB BROWSER, CALCULATOR, VISUAL STUDIO CODE, SPOTIFY, MUSIC PLAYER CONTROLS, WIFI STATUS AND CONTROL, BLUETOOTH STATUS AND CONTROL, VOLUME STATUS AND CONTROL. The first five slices launch configured desktop entries through `gtk-launch`. Unconfigured slices and system controls still show a click animation and print a debug message. `--test-mode` mocks every slice, even when apps are configured.
- initial colors: white and teal. use teal for the highlights, and change to a shade of either color to show "click" actions.

## Deliverable:
The deliverable is a Rust package that runs unprivileged. Configured application launches require `gtk-launch` at runtime; system controls remain mocked.

When any decisions have to be made, always consult the user first, and never implement without clarifying. Keep tasks, decisions and statuses in BUILD.md, as a dev diary and reference document.
