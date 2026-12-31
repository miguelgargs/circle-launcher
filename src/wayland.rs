use std::collections::HashSet;

use async_channel::{Receiver, Sender};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_registry::{self, WlRegistry},
};

use crate::hotkey_protocol::{
    xx_hotkey_manager_v1::{Modifiers, XxHotkeyManagerV1},
    xx_hotkey_v1::{self, DenyReason, XxHotkeyV1},
};

#[derive(Default)]
struct Outputs(HashSet<u32>);

impl Outputs {
    fn update(&mut self, event: &wl_registry::Event) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } if interface == "wl_output" => {
                self.0.insert(*name);
            }
            wl_registry::Event::GlobalRemove { name } => {
                self.0.remove(name);
            }
            _ => {}
        }
    }

    fn validate(&self) -> Result<(), String> {
        match self.0.len() {
            1 => Ok(()),
            count => Err(format!(
                "detected {count} Wayland outputs; circle-launcher supports exactly one monitor"
            )),
        }
    }
}

// The launcher commits once at startup; it does not reconfigure or retry.
#[derive(Debug, Default, PartialEq, Eq)]
enum Binding {
    #[default]
    Pending,
    Bound,
    Failed(String),
}

impl Binding {
    fn update(&mut self, event: xx_hotkey_v1::Event) -> Option<u32> {
        if matches!(self, Self::Failed(_)) {
            return None;
        }
        match event {
            xx_hotkey_v1::Event::Bound => *self = Self::Bound,
            xx_hotkey_v1::Event::Triggered { time, .. } if matches!(self, Self::Bound) => {
                return Some(time);
            }
            xx_hotkey_v1::Event::Denied { reason, message } => {
                let reason = match reason {
                    WEnum::Value(DenyReason::AlreadyBound) => "already bound".into(),
                    WEnum::Value(DenyReason::NotPermitted) => "not permitted".into(),
                    WEnum::Unknown(code) => format!("unknown reason {code}"),
                };
                *self = Self::Failed(explain(
                    format!("Wayland hotkey denied ({reason})"),
                    &message,
                ));
            }
            xx_hotkey_v1::Event::Revoked { message } => {
                *self = Self::Failed(explain("Wayland hotkey revoked".into(), &message));
            }
            // Modifier taps deliver Released immediately after Triggered. Only
            // the activation counts; the release must not dismiss the wheel.
            _ => {}
        }
        None
    }
}

fn explain(reason: String, detail: &str) -> String {
    if detail.is_empty() {
        reason
    } else {
        format!("{reason}: {detail}")
    }
}

struct State {
    outputs: Outputs,
    manager_name: Option<u32>,
    binding: Binding,
    events: Sender<Result<u32, String>>,
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        _registry: &WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
        state.outputs.update(&event);
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } if interface == XxHotkeyManagerV1::interface().name => {
                state.manager_name = Some(name);
            }
            wl_registry::Event::GlobalRemove { name } if state.manager_name == Some(name) => {
                state.manager_name = None;
            }
            _ => {}
        }
    }
}

wayland_client::delegate_noop!(State: ignore XxHotkeyManagerV1);

impl Dispatch<XxHotkeyV1, ()> for State {
    fn event(
        state: &mut Self,
        _hotkey: &XxHotkeyV1,
        event: xx_hotkey_v1::Event,
        _data: &(),
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
        if let Some(time) = state.binding.update(event) {
            let _ = state.events.try_send(Ok(time));
        }
    }
}

pub(crate) fn watch(keysym: u32) -> Result<Receiver<Result<u32, String>>, String> {
    let connection =
        Connection::connect_to_env().map_err(|error| format!("connecting to Wayland: {error}"))?;
    let mut queue = connection.new_event_queue();
    let handle = queue.handle();
    let registry = connection.display().get_registry(&handle, ());
    let (events, receive) = async_channel::unbounded();
    let mut state = State {
        outputs: Outputs::default(),
        manager_name: None,
        binding: Binding::default(),
        events,
    };
    queue
        .roundtrip(&mut state)
        .map_err(|error| format!("enumerating Wayland globals: {error}"))?;
    state.outputs.validate()?;
    let manager_name = state.manager_name.ok_or("the compositor does not advertise xx_hotkey_manager_v1; enable the experimental Wayland hotkey protocol")?;
    let manager: XxHotkeyManagerV1 = registry.bind(manager_name, 1, &handle, ());
    manager.set_app_id("circle-launcher".into());
    let hotkey = manager.create_hotkey(&handle, ());
    hotkey.set_description("Double-tap to toggle the launcher wheel".into());
    hotkey.set_key_trigger(keysym, Modifiers::empty());
    hotkey.commit();

    // Keep using the startup registry so monitor hotplug and binding events
    // cannot be missed between startup validation and the UI loop.
    std::thread::Builder::new()
        .name("wayland-hotkey".into())
        .spawn(move || {
            let _registry = registry;
            let error = loop {
                if let Err(error) = queue.blocking_dispatch(&mut state) {
                    break format!("dispatching Wayland events: {error}");
                }
                if let Binding::Failed(error) = state.binding {
                    break error;
                }
                if let Err(error) = state.outputs.validate() {
                    break error;
                }
            };
            hotkey.destroy();
            manager.destroy();
            let _ = queue.flush();
            let _ = state.events.try_send(Err(error));
        })
        .map_err(|error| format!("starting Wayland event watcher: {error}"))?;
    Ok(receive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_output_globals_and_detects_hotplug() {
        let mut outputs = Outputs::default();
        let global = |name, interface: &str| wl_registry::Event::Global {
            name,
            interface: interface.into(),
            version: 1,
        };
        outputs.update(&global(1, "wl_compositor"));
        outputs.update(&global(2, "wl_output"));
        assert_eq!(outputs.validate(), Ok(()));
        outputs.update(&global(3, "wl_output"));
        assert!(
            outputs
                .validate()
                .unwrap_err()
                .contains("2 Wayland outputs")
        );
        outputs.update(&wl_registry::Event::GlobalRemove { name: 2 });
        assert_eq!(outputs.validate(), Ok(()));
        outputs.update(&wl_registry::Event::GlobalRemove { name: 3 });
        assert!(
            outputs
                .validate()
                .unwrap_err()
                .contains("0 Wayland outputs")
        );
    }

    #[test]
    fn only_a_bound_trigger_counts_as_a_tap() {
        let mut binding = Binding::default();
        assert_eq!(binding, Binding::Pending);
        assert_eq!(binding.update(triggered()), None);
        assert_eq!(binding.update(xx_hotkey_v1::Event::Bound), None);
        assert_eq!(binding, Binding::Bound);
        assert_eq!(binding.update(triggered()), Some(25));
        assert_eq!(
            binding.update(xx_hotkey_v1::Event::Released {
                serial: 1,
                time: 25
            }),
            None
        );
        assert_eq!(binding.update(triggered()), Some(25));
    }

    fn triggered() -> xx_hotkey_v1::Event {
        xx_hotkey_v1::Event::Triggered {
            serial: 1,
            time: 25,
        }
    }

    fn assert_terminal(mut binding: Binding, message: &str) {
        let expected = Binding::Failed(message.into());
        assert_eq!(binding, expected);
        // A dispatch batch may still contain events after the first error.
        for event in [
            xx_hotkey_v1::Event::Bound,
            triggered(),
            xx_hotkey_v1::Event::Revoked {
                message: String::new(),
            },
        ] {
            assert_eq!(binding.update(event), None);
            assert_eq!(binding, expected);
        }
    }

    #[test]
    fn denial_is_terminal_and_retains_the_reason() {
        let mut binding = Binding::default();
        binding.update(xx_hotkey_v1::Event::Denied {
            reason: WEnum::Value(DenyReason::AlreadyBound),
            message: "conflicting shortcut".into(),
        });
        assert_terminal(
            binding,
            "Wayland hotkey denied (already bound): conflicting shortcut",
        );
    }

    #[test]
    fn revocation_is_terminal_and_retains_the_reason() {
        let mut binding = Binding::default();
        binding.update(xx_hotkey_v1::Event::Bound);
        binding.update(xx_hotkey_v1::Event::Revoked {
            message: "policy changed".into(),
        });
        assert_terminal(binding, "Wayland hotkey revoked: policy changed");
    }
}
