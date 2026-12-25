use std::collections::HashSet;

use iced::futures::{Future, FutureExt, channel::oneshot};
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::wl_registry::{self, WlRegistry},
};

#[derive(Default)]
struct Outputs(HashSet<u32>);

impl Dispatch<WlRegistry, ()> for Outputs {
    fn event(
        state: &mut Self,
        _registry: &WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _connection: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
        state.update(event);
    }
}

impl Outputs {
    fn update(&mut self, event: wl_registry::Event) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } if interface == "wl_output" => {
                self.0.insert(name);
            }
            wl_registry::Event::GlobalRemove { name } => {
                self.0.remove(&name);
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

pub(crate) fn watch() -> Result<impl Future<Output = String> + Clone, String> {
    let connection =
        Connection::connect_to_env().map_err(|error| format!("connecting to Wayland: {error}"))?;
    let mut queue = connection.new_event_queue();
    let registry = connection.display().get_registry(&queue.handle(), ());
    let mut outputs = Outputs::default();
    queue
        .roundtrip(&mut outputs)
        .map_err(|error| format!("enumerating Wayland outputs: {error}"))?;
    outputs.validate()?;

    let (send, receive) = oneshot::channel();
    // Keep using the startup registry so no hotplug events are missed between
    // validation and entering the UI loop.
    std::thread::Builder::new()
        .name("wayland-outputs".into())
        .spawn(move || {
            let _registry = registry;
            let error = loop {
                if let Err(error) = queue.blocking_dispatch(&mut outputs) {
                    break format!("watching Wayland outputs: {error}");
                }
                if let Err(error) = outputs.validate() {
                    break error;
                }
            };
            let _ = send.send(error);
        })
        .map_err(|error| format!("starting Wayland output watcher: {error}"))?;
    Ok(receive
        .map(|result| result.unwrap_or_else(|_| "Wayland output watcher stopped".into()))
        .shared())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_output_globals_and_detects_hotplug() {
        let mut outputs = Outputs::default();
        outputs.update(wl_registry::Event::Global {
            name: 1,
            interface: "wl_compositor".into(),
            version: 1,
        });
        outputs.update(wl_registry::Event::Global {
            name: 2,
            interface: "wl_output".into(),
            version: 1,
        });
        assert_eq!(outputs.validate(), Ok(()));
        outputs.update(wl_registry::Event::Global {
            name: 3,
            interface: "wl_output".into(),
            version: 1,
        });
        assert!(
            outputs
                .validate()
                .unwrap_err()
                .contains("2 Wayland outputs")
        );
        outputs.update(wl_registry::Event::GlobalRemove { name: 2 });
        assert_eq!(outputs.validate(), Ok(()));
        outputs.update(wl_registry::Event::GlobalRemove { name: 3 });
        assert!(
            outputs
                .validate()
                .unwrap_err()
                .contains("0 Wayland outputs")
        );
    }
}
