//! Client bindings for the experimental Wayland global hotkey protocol.

// Generated interface modules import this as `super::wayland_client`.
#[allow(clippy::single_component_path_imports)]
use wayland_client;
use wayland_client::protocol::*;

pub mod __interfaces {
    use wayland_client::backend as wayland_backend;
    use wayland_client::protocol::__interfaces::*;

    wayland_scanner::generate_interfaces!("protocols/xx-hotkey-v1.xml");
}

use self::__interfaces::*;

// Track XML edits in Cargo's incremental builds as well as reading it in the scanner.
const _: &[u8] = include_bytes!("../protocols/xx-hotkey-v1.xml");
wayland_scanner::generate_client_code!("protocols/xx-hotkey-v1.xml");

#[cfg(test)]
mod tests {
    use super::{xx_hotkey_manager_v1::XxHotkeyManagerV1, xx_hotkey_v1::XxHotkeyV1};
    use wayland_client::Proxy;

    #[test]
    fn exposes_version_one_interfaces() {
        let manager = XxHotkeyManagerV1::interface();
        let hotkey = XxHotkeyV1::interface();
        assert_eq!((manager.name, manager.version), ("xx_hotkey_manager_v1", 1));
        assert_eq!((hotkey.name, hotkey.version), ("xx_hotkey_v1", 1));
    }
}
