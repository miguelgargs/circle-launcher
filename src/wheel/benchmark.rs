//! Offscreen wheel benchmark for CI runners without a Wayland session.

use std::{fs, path::PathBuf, time::Instant};

use iced::{Font, Size};
use iced_tiny_skia::{
    core::Renderer as _,
    graphics::{Viewport, geometry::Renderer as _},
};

use super::*;

const DIAMETER: u32 = 320;
const STEPS: usize = 450;
const RATE: f32 = 15.0;
const RUNS: usize = 3;

#[derive(Clone, Copy)]
enum Motion {
    SameSlice,
    CrossSlice,
    Outside,
}

impl Motion {
    fn name(self) -> &'static str {
        match self {
            Self::SameSlice => "same-slice-motion",
            Self::CrossSlice => "cross-slice-motion",
            Self::Outside => "outside-motion",
        }
    }

    fn points(self, wheel: &Wheel) -> Vec<Point> {
        (0..STEPS + 1)
            .map(|step| {
                let phase = TAU * step as f32 / RATE;
                match self {
                    Self::SameSlice => {
                        wheel.point(-FRAC_PI_2 + 12.0_f32.to_radians() * phase.sin(), 0.64)
                    }
                    Self::CrossSlice => wheel.point(-FRAC_PI_2 + phase, 0.64),
                    Self::Outside => Point::new(12.0 + 8.0 * phase.sin(), 12.0),
                }
            })
            .collect()
    }
}

struct Offscreen {
    renderer: Renderer,
    pixels: tiny_skia::Pixmap,
    mask: tiny_skia::Mask,
    bounds: Rectangle,
    viewport: Viewport,
}

impl Offscreen {
    fn new() -> Self {
        Self {
            renderer: Renderer::new(Font::DEFAULT, Pixels(16.0)),
            pixels: tiny_skia::Pixmap::new(DIAMETER, DIAMETER).unwrap(),
            mask: tiny_skia::Mask::new(DIAMETER, DIAMETER).unwrap(),
            bounds: Rectangle::with_size(Size::new(DIAMETER as f32, DIAMETER as f32)),
            viewport: Viewport::with_physical_size(Size::new(DIAMETER, DIAMETER), 1.0),
        }
    }

    fn render(&mut self, canvas: &Canvas, hovered: &mut Option<usize>, cursor: mouse::Cursor) {
        self.renderer.reset(self.bounds);
        let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
        let _ = canvas::Program::update(canvas, hovered, &redraw, self.bounds, cursor);
        for geometry in canvas::Program::draw(
            canvas,
            hovered,
            &self.renderer,
            &Theme::Light,
            self.bounds,
            cursor,
        ) {
            self.renderer.draw_geometry(geometry);
        }
        self.renderer.draw(
            &mut self.pixels.as_mut(),
            &mut self.mask,
            &self.viewport,
            &[self.bounds],
            Color::TRANSPARENT,
        );
    }

    fn measure(&mut self, points: &[Point]) -> (usize, f64) {
        let canvas = Canvas { feedback: None };
        let mut hovered = None;
        // Prepaint before timing so font initialization and initial window drawing
        // do not count as part of pointer motion.
        self.render(&canvas, &mut hovered, mouse::Cursor::Available(points[0]));
        let start = Instant::now();
        let mut frames = 0;
        for &position in &points[1..] {
            let event = Event::Mouse(mouse::Event::CursorMoved { position });
            let cursor = mouse::Cursor::Available(position);
            let action =
                canvas::Program::update(&canvas, &mut hovered, &event, self.bounds, cursor);
            if action
                .is_some_and(|action| action.into_inner().1 == window::RedrawRequest::NextFrame)
            {
                self.render(&canvas, &mut hovered, cursor);
                frames += 1;
            }
        }
        std::hint::black_box(self.pixels.data());
        (frames, start.elapsed().as_secs_f64() * 1_000.0)
    }
}

// Run in release mode, separately from the normal test suite.
#[test]
#[ignore = "offscreen performance report; run explicitly in release mode"]
fn report() {
    let mut surface = Offscreen::new();
    let wheel = Wheel::new(surface.bounds.width, surface.bounds.height);
    let mut csv = String::from("scenario,run,events,redraws,elapsed_ms\n");
    for motion in [Motion::SameSlice, Motion::CrossSlice, Motion::Outside] {
        let points = motion.points(&wheel);
        for run in 1..=RUNS {
            let (frames, elapsed) = surface.measure(&points);
            use std::fmt::Write as _;
            writeln!(csv, "{},{run},{STEPS},{frames},{elapsed:.6}", motion.name()).unwrap();
        }
    }
    if let Some(output) = std::env::var_os("WHEEL_BENCH_CSV").map(PathBuf::from) {
        fs::write(output, &csv).unwrap();
    }
    print!("{csv}");
}
