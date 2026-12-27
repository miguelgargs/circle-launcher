mod config;
mod gesture;
mod hotkey_protocol;
mod wayland;
mod wheel;

use std::{
    env,
    ffi::OsStr,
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
    window,
};
use iced_layershell::{
    Settings,
    actions::ActionCallback,
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::LayerShellSettings,
    to_layer_message,
};

use crate::{config::Config, gesture::Gesture};

const CLICK_TIME: Duration = Duration::from_millis(150);
const FRAME_TIME: Duration = Duration::from_millis(16);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    WindowOpened,
    Hotkey(u32),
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
    show_on_start: bool,
    input_enabled: Arc<AtomicBool>,
    failure: Arc<OnceLock<String>>,
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened if std::mem::take(&mut self.show_on_start) => {
                if matches!(self.display, Display::Hidden) {
                    return self.show();
                }
            }
            Message::Hotkey(time)
                if !matches!(self.display, Display::Click { .. })
                    && self.gesture.tap(time, self.config.double_press) =>
            {
                if matches!(self.display, Display::Hidden) {
                    return self.show();
                }
                return self.hide();
            }
            Message::Select(slice) if matches!(self.display, Display::Wheel) => {
                eprintln!(
                    "circle-launcher: mock click: {}",
                    wheel::LABELS[slice].replace('\n', " ")
                );
                self.gesture.clear();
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

    fn show(&mut self) -> Task<Message> {
        self.display = Display::Wheel;
        self.input_region(true)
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
        if self.show_on_start {
            // Wait until iced_layershell has created the surface and can set its input region.
            window::open_events().map(|_| Message::WindowOpened)
        } else if matches!(self.display, Display::Click { .. }) {
            time::every(FRAME_TIME).map(Message::Animate)
        } else {
            Subscription::none()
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

fn run(show_on_start: bool) -> Result<(), String> {
    let config = Config::load()?;
    let events = wayland::watch(config.keysym)?;
    let failure = Arc::new(OnceLock::new());
    let app_failure = failure.clone();
    application(
        move || {
            (
                App {
                    config,
                    gesture: Gesture::default(),
                    display: Display::Hidden,
                    show_on_start,
                    input_enabled: Arc::default(),
                    failure: app_failure.clone(),
                },
                Task::run(events.clone(), |event| match event {
                    Ok(time) => Message::Hotkey(time),
                    Err(error) => Message::Failure(error),
                }),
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
    const USAGE: &str = "Usage: circle-launcher [--show-on-start]";
    let mut args = env::args_os().skip(1);
    let show_on_start = match (args.next().as_deref(), args.next()) {
        (None, None) => false,
        (Some(arg), None) if arg == OsStr::new("--show-on-start") => true,
        (Some(arg), None) if arg == OsStr::new("--help") || arg == OsStr::new("-h") => {
            println!("{USAGE}\nOpen the wheel immediately with --show-on-start.");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(show_on_start) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("circle-launcher: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(show_on_start: bool) -> App {
        App {
            config: Config {
                keysym: xkbcommon_dl::keysyms::Super_L,
                double_press: Duration::from_millis(500),
                diameter: 480,
            },
            gesture: Gesture::default(),
            display: Display::Hidden,
            show_on_start,
            input_enabled: Arc::default(),
            failure: Arc::default(),
        }
    }

    fn open_wheel() -> App {
        let mut app = app(false);
        let _ = app.update(Message::Hotkey(0));
        assert!(matches!(app.display, Display::Hidden));
        let _ = app.update(Message::Hotkey(100));
        assert!(matches!(app.display, Display::Wheel));
        assert!(app.input_enabled.load(Ordering::Relaxed));
        app
    }

    #[test]
    fn window_ready_only_opens_the_wheel_when_requested() {
        let mut normal = app(false);
        let _ = normal.update(Message::WindowOpened);
        assert!(matches!(normal.display, Display::Hidden));
        assert!(!normal.input_enabled.load(Ordering::Relaxed));

        let mut immediate = app(true);
        assert!(matches!(immediate.display, Display::Hidden));
        let _ = immediate.update(Message::WindowOpened);
        assert!(matches!(immediate.display, Display::Wheel));
        assert!(immediate.input_enabled.load(Ordering::Relaxed));
        let _ = immediate.hide();
        let _ = immediate.update(Message::WindowOpened);
        assert!(matches!(immediate.display, Display::Hidden));
        assert!(!immediate.input_enabled.load(Ordering::Relaxed));
    }

    #[test]
    fn second_pair_hides_and_disables_pointer_input() {
        let mut app = open_wheel();
        let _ = app.update(Message::Hotkey(200));
        assert!(matches!(app.display, Display::Wheel));
        let _ = app.update(Message::Hotkey(300));
        assert!(matches!(app.display, Display::Hidden));
        assert!(!app.input_enabled.load(Ordering::Relaxed));
    }

    #[test]
    fn left_click_selects_a_slice_after_the_hotkey_taps() {
        use iced::widget::canvas::Program;
        use iced::{Event, Point, Rectangle, mouse};

        let mut app = open_wheel();
        let wheel = wheel::Canvas { feedback: None };
        let click = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(480.0, 480.0));
        let cursor = mouse::Cursor::Available(Point::new(240.0, 60.0));
        let (message, _, status) = wheel
            .update(&mut None, &click, bounds, cursor)
            .expect("a click inside the wheel must publish a selection")
            .into_inner();
        assert_eq!(status, iced::event::Status::Captured);
        assert!(matches!(message, Some(Message::Select(0))));
        let _ = app.update(message.unwrap());
        let Display::Click { began, .. } = app.display else {
            panic!("the wheel must show feedback without any key held");
        };
        let _ = app.update(Message::Animate(began + CLICK_TIME));
        assert!(matches!(app.display, Display::Hidden));
    }

    #[test]
    fn click_feedback_finishes_even_if_hotkey_fires_again() {
        let mut app = open_wheel();
        let _ = app.update(Message::Hotkey(150));
        let _ = app.update(Message::Select(2));
        let _ = app.update(Message::Hotkey(200));
        let _ = app.update(Message::Hotkey(300));
        let _ = app.update(Message::Select(3));
        let Display::Click {
            slice: 2, began, ..
        } = app.display
        else {
            panic!("the first click should keep its feedback during another hotkey pair");
        };
        let _ = app.update(Message::Animate(began + CLICK_TIME));
        assert!(matches!(app.display, Display::Hidden));
        assert!(!app.input_enabled.load(Ordering::Relaxed));
        let _ = app.update(Message::Hotkey(400));
        assert!(matches!(app.display, Display::Hidden));
    }
}
