# SPECS.md - circle-launcher

circle-launcher is an overlay for hyprland that allows users to perform quick gestures and actions à-la circular selector in FPS shooters (GTA, Wolfenstein, etc).

There is a configuration file in .config/circl.conf that lets users set it up to their liking.

### Requirements
- written in Rust with iced_layershell
- runs in the Wayland Layer::Overlay layer, on top of all other applications, and does not influence the desktop or the window disposition on screen.
- the overlay appears when the specified key (by default, SUPER, but can be configured in the configuration file) is pressed twice within 0.5s (timing can also be configured), and the user keeps holding the specified key
- the overlay disappears when the user: a) while holding SUPER, the user has the mouse outside the hitbox of the circle and releases SUPER b) while holding SUPER, the user clicks in any clickable area in the overlay. if the user needs feedback, the feedback is displayed before closing the overlay
- the overlay's design is a 2d circle, with buttons as a slice of the circle, with text labels that explain what they are or what they do. the size of the circle can be set in the configuration file. - example buttons in the overlay: FILE EXPLORER, WEB BROWSER, CALCULATOR, VISUAL STUDIO CODE, SPOTIFY, MUSIC PLAYER CONTROLS, WIFI STATUS AND CONTROL, BLUETOOTH STATUS AND CONTROL, VOLUME STATUS AND CONTROL. These buttons do not do trigger actions when pressed, they just show a click animation and print a debug message.
- initial colors: white and teal. use teal for the highlights, and change to a shade of either color to show "click" actions.

## Deliverable:
The deliverable is a Rust package that runs in userspace, no dependencies since everything that is outside of a regular user's permissions is mocked in order to let us iterate quicker.

When any decisions have to be made, always consult the user first, and never implement without clarifying. Keep tasks, decisions and statuses in BUILD.md, as a dev diary and reference document.
