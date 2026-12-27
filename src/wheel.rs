use std::f32::consts::{FRAC_PI_2, TAU};

use iced::{
    Color, Event, Pixels, Point, Radians, Rectangle, Theme, alignment, mouse, widget::canvas,
};
use iced_tiny_skia::Renderer;

use crate::Message;

pub(crate) const LABELS: [&str; 9] = [
    "FILE\nEXPLORER",
    "WEB\nBROWSER",
    "CALCULATOR",
    "VISUAL\nSTUDIO CODE",
    "SPOTIFY",
    "MUSIC PLAYER\nCONTROLS",
    "WIFI STATUS\nAND CONTROL",
    "BLUETOOTH\nSTATUS AND\nCONTROL",
    "VOLUME STATUS\nAND CONTROL",
];

const SWEEP: f32 = TAU / LABELS.len() as f32;
const START: f32 = -FRAC_PI_2 - SWEEP / 2.0;
const TEAL: Color = Color::from_rgb(0.0, 0.41, 0.40);

struct Wheel {
    center: Point,
    radius: f32,
}

impl Wheel {
    fn new(width: f32, height: f32) -> Self {
        Self {
            center: Point::new(width / 2.0, height / 2.0),
            radius: width.min(height) / 2.0,
        }
    }

    fn hit(&self, point: Point) -> Option<usize> {
        let x = point.x - self.center.x;
        let y = point.y - self.center.y;
        if x * x + y * y > self.radius * self.radius {
            return None;
        }
        let angle = (y.atan2(x) - START).rem_euclid(TAU);
        Some((angle / SWEEP) as usize % LABELS.len())
    }

    fn point(&self, angle: f32, fraction: f32) -> Point {
        let distance = self.radius * fraction;
        Point::new(
            self.center.x + angle.cos() * distance,
            self.center.y + angle.sin() * distance,
        )
    }
}

/// Wayland input regions are integer rectangles. Include the pixels whose
/// centers lie within the same circle used by the canvas.
pub(crate) fn input_rows(diameter: u32) -> impl Iterator<Item = (i32, i32, i32)> {
    let wheel = Wheel::new(diameter as f32, diameter as f32);
    (0..diameter as i32).filter_map(move |y| {
        let dy = y as f32 + 0.5 - wheel.center.y;
        let dx = (wheel.radius * wheel.radius - dy * dy).sqrt();
        let left = (wheel.center.x - dx - 0.5).ceil() as i32;
        let right = (wheel.center.x + dx - 0.5).floor() as i32 + 1;
        (left < right).then_some((left, y, right - left))
    })
}

pub(crate) struct Canvas {
    pub feedback: Option<(usize, f32)>,
}

impl canvas::Program<Message, Theme, Renderer> for Canvas {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if self.feedback.is_some() {
            return None;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let wheel = Wheel::new(bounds.width, bounds.height);
                let slice = wheel.hit(cursor.position_in(bounds)?)?;
                Some(canvas::Action::publish(Message::Select(slice)).and_capture())
            }
            Event::Mouse(
                mouse::Event::CursorMoved { .. }
                | mouse::Event::CursorEntered
                | mouse::Event::CursorLeft,
            ) => Some(canvas::Action::request_redraw()),
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.feedback.is_none()
            && cursor
                .position_in(bounds)
                .and_then(|point| Wheel::new(bounds.width, bounds.height).hit(point))
                .is_some()
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let wheel = Wheel::new(bounds.width, bounds.height);
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let hovered = cursor
            .position_in(bounds)
            .and_then(|point| wheel.hit(point));
        frame.fill(
            &canvas::Path::circle(wheel.center, wheel.radius),
            Color::WHITE,
        );

        let highlight = match self.feedback {
            Some((index, progress)) => Some((
                index,
                Color::from_rgb(
                    0.08 + 0.17 * progress,
                    0.45 + 0.10 * progress,
                    0.44 + 0.10 * progress,
                ),
            )),
            None => hovered.map(|index| (index, TEAL)),
        };
        if let Some((index, color)) = highlight {
            let start = START + index as f32 * SWEEP;
            let path = canvas::Path::new(|path| {
                // Iced's arc starts a new subpath. Draw it first, then
                // close through the center to fill the whole wedge.
                path.arc(canvas::path::Arc {
                    center: wheel.center,
                    radius: wheel.radius,
                    start_angle: Radians(start),
                    end_angle: Radians(start + SWEEP),
                });
                path.line_to(wheel.center);
                path.close();
            });
            frame.fill(&path, color);
        }

        let stroke = canvas::Stroke::default()
            .with_color(TEAL)
            .with_width((wheel.radius / 140.0).clamp(0.5, 2.0));
        for (index, label) in LABELS.iter().enumerate() {
            let angle = START + index as f32 * SWEEP;
            frame.stroke(
                &canvas::Path::line(wheel.center, wheel.point(angle, 1.0)),
                stroke,
            );
            frame.fill_text(canvas::Text {
                content: (*label).into(),
                position: wheel.point(angle + SWEEP / 2.0, 0.71),
                color: if highlight.is_some_and(|(highlighted, _)| highlighted == index) {
                    Color::WHITE
                } else {
                    TEAL
                },
                size: Pixels((wheel.radius * 0.056).clamp(1.0, 25.0)),
                align_x: iced::widget::text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..Default::default()
            });
        }
        frame.stroke(
            &canvas::Path::circle(wheel.center, (wheel.radius - stroke.width / 2.0).max(0.0)),
            stroke,
        );
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_slice_midpoints_and_rejects_corners() {
        let wheel = Wheel::new(480.0, 480.0);
        for index in 0..LABELS.len() {
            let angle = START + (index as f32 + 0.5) * SWEEP;
            assert_eq!(wheel.hit(wheel.point(angle, 0.75)), Some(index));
        }
        assert_eq!(wheel.hit(Point::ORIGIN), None);
        assert_eq!(wheel.hit(Point::new(240.0, 0.0)), Some(0));
    }

    #[test]
    fn hovered_fill_reaches_from_the_center_to_the_rim() {
        use iced::{Font, Size};
        use iced_tiny_skia::{
            core::Renderer as _,
            graphics::{Viewport, geometry::Renderer as _},
            window::compositor::screenshot,
        };

        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.0));
        let bounds = Rectangle::with_size(Size::new(480.0, 480.0));
        renderer.reset(bounds);
        let cursor = mouse::Cursor::Available(Point::new(240.0, 120.0));
        let canvas = Canvas { feedback: None };
        for geometry in
            canvas::Program::draw(&canvas, &(), &renderer, &Theme::Light, bounds, cursor)
        {
            renderer.draw_geometry(geometry);
        }
        let viewport = Viewport::with_physical_size(Size::new(480, 480), 1.0);
        let pixels = screenshot(&mut renderer, &viewport, Color::TRANSPARENT);
        let pixel = |x: usize, y: usize| &pixels[(y * 480 + x) * 4..][..4];

        assert_eq!(pixel(240, 210), TEAL.into_rgba8()); // just off the center
        assert_eq!(pixel(240, 120), TEAL.into_rgba8()); // well inside the wedge
        assert_eq!(pixel(240, 6), TEAL.into_rgba8()); // near the curved rim
        assert_eq!(pixel(330, 120), Color::WHITE.into_rgba8()); // adjacent slice
    }

    #[test]
    fn compositor_region_matches_hit_test_at_pixel_centers() {
        for diameter in [1, 23, 24] {
            let wheel = Wheel::new(diameter as f32, diameter as f32);
            let rows: Vec<_> = input_rows(diameter).collect();
            for y in 0..diameter as i32 {
                for x in 0..diameter as i32 {
                    let in_region = rows
                        .iter()
                        .any(|&(left, row, width)| row == y && (left..left + width).contains(&x));
                    assert_eq!(
                        in_region,
                        wheel
                            .hit(Point::new(x as f32 + 0.5, y as f32 + 0.5))
                            .is_some()
                    );
                }
            }
        }
    }
}
