use std::{io, time::SystemTime};

use evdev::{EventSummary, InputEvent, KeyCode};
use iced::{
    futures::{SinkExt, Stream, channel::mpsc},
    stream,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyEvent {
    Press(SystemTime),
    Release,
}

pub(crate) fn events(key: &KeyCode) -> impl Stream<Item = Result<KeyEvent, String>> + use<> {
    let key = *key;
    stream::channel(32, async move |mut output| {
        if let Err(error) = watch(key, &mut output).await {
            let _ = output.send(Err(error.to_string())).await;
        }
    })
}

async fn watch(
    key: KeyCode,
    output: &mut mpsc::Sender<Result<KeyEvent, String>>,
) -> io::Result<()> {
    // Follow caps-toast's discovery convention, skipping auxiliary interfaces
    // (e.g. media keys) that do not advertise the configured key.
    let (path, device) = evdev::enumerate()
        .find(|(_, device)| {
            device.name().is_some_and(|name| name.to_ascii_lowercase().contains("keyboard"))
                && device.supported_keys().is_some_and(|keys| keys.contains(key))
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!(
            "no accessible input device with 'kb' in its name supporting {key:?}; check keyboard permissions"
        )))?;

    let mut events = device.into_event_stream().map_err(|error| {
        io::Error::new(error.kind(), format!("opening {}: {error}", path.display()))
    })?;

    loop {
        let event = events.next_event().await.map_err(|error| {
            io::Error::new(error.kind(), format!("reading {}: {error}", path.display()))
        })?;
        if let Some(event) = translate(event, key)
            && output.send(Ok(event)).await.is_err()
        {
            return Ok(());
        }
    }
}

fn translate(event: InputEvent, key: KeyCode) -> Option<KeyEvent> {
    match event.destructure() {
        EventSummary::Key(_, code, 1) if code == key => Some(KeyEvent::Press(event.timestamp())),
        EventSummary::Key(_, code, 0) if code == key => Some(KeyEvent::Release),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use evdev::EventType;

    use super::*;

    #[test]
    fn only_translates_configured_press_and_release() {
        let key = KeyCode::KEY_LEFTMETA;
        let event = |code: KeyCode, value| InputEvent::new(EventType::KEY.0, code.0, value);
        let press = event(key, 1);
        assert_eq!(
            translate(press, key),
            Some(KeyEvent::Press(press.timestamp()))
        );
        assert_eq!(translate(event(key, 0), key), Some(KeyEvent::Release));
        assert_eq!(translate(event(key, 2), key), None);
        assert_eq!(translate(event(KeyCode::KEY_RIGHTMETA, 1), key), None);
    }
}
