mod config;
mod gesture;
mod input;
mod monitor;
mod wheel;

use std::{
    process::ExitCode,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use iced::{
    Color, Element, Length, Subscription, Task, Theme, time,
    widget::{canvas, space},
};
use iced_layershell::{
    Settings,
    actions::ActionCallback,
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::LayerShellSettings,
    to_layer_message,
};

use crate::{
    config::Config,
    gesture::{Change, Gesture},
    input::KeyEvent,
};

const CLICK_TIME: Duration = Duration::from_millis(150);
const FRAME_TIME: Duration = Duration::from_millis(16);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Key(KeyEvent),
    Select(usize),
    Animate(Instant),
    Failure(String),
}

#[derive(Default)]
enum Display {
    #[default]
    Hidden,
    Wheel,
    Click {
        slice: usize,
        began: Instant,
        progress: f32,
    },
}

struct App {
    config: Config,
    gesture: Gesture,
    display: Display,
    input_enabled: Arc<AtomicBool>,
    failure: Arc<OnceLock<String>>,
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Key(event) => match self.gesture.handle(event, self.config.double_press) {
                Some(Change::Open) if matches!(self.display, Display::Hidden) => {
                    self.display = Display::Wheel;
                    return self.input_region(true);
                }
                Some(Change::Close) if matches!(self.display, Display::Wheel) => {
                    return self.hide();
                }
                _ => {}
            },
            Message::Select(slice) if matches!(self.display, Display::Wheel) => {
                eprintln!(
                    "circle-launcher: mock click: {}",
                    wheel::LABELS[slice].replace('\n', " ")
                );
                self.gesture.dismiss();
                self.display = Display::Click {
                    slice,
                    began: Instant::now(),
                    progress: 0.0,
                };
            }
            Message::Animate(now) => {
                if let Display::Click {
                    began, progress, ..
                } = &mut self.display
                {
                    let elapsed = now.saturating_duration_since(*began);
                    if elapsed >= CLICK_TIME {
                        self.gesture.dismiss();
                        return self.hide();
                    }
                    *progress = elapsed.as_secs_f32() / CLICK_TIME.as_secs_f32();
                }
            }
            Message::Failure(error) => {
                let _ = self.failure.set(error);
                return iced::exit();
            }
            _ => {} // Layer-shell messages are routed by iced_layershell.
        }
        Task::none()
    }

    fn hide(&mut self) -> Task<Message> {
        self.display = Display::Hidden;
        self.input_region(false)
    }

    fn input_region(&self, enabled: bool) -> Task<Message> {
        self.input_enabled.store(enabled, Ordering::Relaxed);
        let enabled = self.input_enabled.clone();
        let diameter = self.config.diameter;
        Task::done(Message::SetInputRegion(ActionCallback::new(
            move |region| {
                // Apply the current state even if a queued update is delivered late.
                if enabled.load(Ordering::Relaxed) {
                    for (x, y, width) in wheel::input_rows(diameter) {
                        region.add(x, y, width, 1);
                    }
                }
            },
        )))
    }

    fn subscription(&self) -> Subscription<Message> {
        let keyboard =
            Subscription::run_with(self.config.key, input::events).map(|event| match event {
                Ok(event) => Message::Key(event),
                Err(error) => Message::Failure(error),
            });
        if matches!(self.display, Display::Click { .. }) {
            Subscription::batch([keyboard, time::every(FRAME_TIME).map(Message::Animate)])
        } else {
            keyboard
        }
    }

    // Select the alpha-capable software path explicitly, including on VMs
    // where the GPU renderer may only offer opaque surfaces.
    fn view(&self) -> Element<'_, Message, Theme, iced_tiny_skia::Renderer> {
        let feedback = match self.display {
            Display::Hidden => return space().width(Length::Fill).height(Length::Fill).into(),
            Display::Wheel => None,
            Display::Click {
                slice, progress, ..
            } => Some((slice, progress)),
        };
        canvas(wheel::Canvas { feedback })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn style(&self, theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }
}

fn run() -> Result<(), String> {
    let outputs = monitor::watch()?;
    let config = Config::load()?;
    let failure = Arc::new(OnceLock::new());
    let app_failure = failure.clone();
    application(
        move || {
            (
                App {
                    config,
                    gesture: Gesture::default(),
                    display: Display::Hidden,
                    input_enabled: Arc::default(),
                    failure: app_failure.clone(),
                },
                Task::perform(outputs.clone(), Message::Failure),
            )
        },
        "circle-launcher",
        App::update,
        App::view,
    )
    .subscription(App::subscription)
    .settings(Settings {
        layer_settings: LayerShellSettings {
            layer: Layer::Overlay,
            anchor: Anchor::empty(),
            size: Some((config.diameter, config.diameter)),
            // Ignore other exclusive zones without reserving any space ourselves.
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            ..Default::default()
        },
        ..Default::default()
    })
    .style(App::style)
    .run()
    .map_err(|error| error.to_string())?;
    failure.get().cloned().map_or(Ok(()), Err)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("circle-launcher: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    fn open_wheel() -> App {
        let mut app = App {
            config: Config {
                key: evdev::KeyCode::KEY_LEFTMETA,
                double_press: Duration::from_millis(500),
                diameter: 480,
            },
            gesture: Gesture::default(),
            display: Display::Hidden,
            input_enabled: Arc::default(),
            failure: Arc::default(),
        };
        let _ = app.update(Message::Key(KeyEvent::Press(UNIX_EPOCH)));
        let _ = app.update(Message::Key(KeyEvent::Release));
        let _ = app.update(Message::Key(KeyEvent::Press(
            UNIX_EPOCH + Duration::from_millis(100),
        )));
        assert!(matches!(app.display, Display::Wheel));
        assert!(app.input_enabled.load(Ordering::Relaxed));
        app
    }

    #[test]
    fn release_hides_and_disables_pointer_input() {
        let mut app = open_wheel();
        let _ = app.update(Message::Key(KeyEvent::Release));
        assert!(matches!(app.display, Display::Hidden));
        assert!(!app.input_enabled.load(Ordering::Relaxed));
    }

    #[test]
    fn click_feedback_finishes_even_if_key_is_released() {
        let mut app = open_wheel();
        let _ = app.update(Message::Select(2));
        let _ = app.update(Message::Key(KeyEvent::Release));
        let _ = app.update(Message::Select(3));
        let Display::Click {
            slice: 2, began, ..
        } = app.display
        else {
            panic!("the first click should keep its feedback after release");
        };
        let _ = app.update(Message::Animate(began + CLICK_TIME));
        assert!(matches!(app.display, Display::Hidden));
        assert!(!app.input_enabled.load(Ordering::Relaxed));
    }
}
