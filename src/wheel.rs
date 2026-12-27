#[cfg(test)]
mod benchmark;

use std::f32::consts::{FRAC_PI_2, TAU};

use iced::{
    Color, Event, Pixels, Point, Radians, Rectangle, Theme, alignment, mouse, widget::canvas,
    window,
};
use iced_tiny_skia::Renderer;

use crate::{Message, config::AppKind};

pub(crate) struct Slice {
    pub label: &'static str,
    pub app: Option<AppKind>,
}

impl Slice {
    const fn new(label: &'static str, app: Option<AppKind>) -> Self {
        Self { label, app }
    }
}

pub(crate) const SLICES: [Slice; 9] = [
    Slice::new("FILE\nEXPLORER", Some(AppKind::FileExplorer)),
    Slice::new("WEB\nBROWSER", Some(AppKind::Browser)),
    Slice::new("CALCULATOR", Some(AppKind::Calculator)),
    Slice::new("VISUAL\nSTUDIO CODE", Some(AppKind::Editor)),
    Slice::new("SPOTIFY", Some(AppKind::Spotify)),
    Slice::new("MUSIC PLAYER\nCONTROLS", None),
    Slice::new("WIFI STATUS\nAND CONTROL", None),
    Slice::new("BLUETOOTH\nSTATUS AND\nCONTROL", None),
    Slice::new("VOLUME STATUS\nAND CONTROL", None),
];

const SWEEP: f32 = TAU / SLICES.len() as f32;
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
        Some((angle / SWEEP) as usize % SLICES.len())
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

fn slice_at(bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
    Wheel::new(bounds.width, bounds.height).hit(cursor.position_in(bounds)?)
}

pub(crate) struct Canvas {
    pub feedback: Option<(usize, f32)>,
}

impl canvas::Program<Message, Theme, Renderer> for Canvas {
    type State = Option<usize>;

    fn update(
        &self,
        hovered: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if self.feedback.is_some() {
            return None;
        }
        let next_hover = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let slice = slice_at(bounds, cursor)?;
                return Some(canvas::Action::publish(Message::Select(slice)).and_capture());
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered) => {
                slice_at(bounds, cursor)
            }
            Event::Mouse(mouse::Event::CursorLeft) => None,
            Event::Window(window::Event::RedrawRequested(_)) => {
                // An existing frame can also be the first frame after the wheel opens.
                *hovered = slice_at(bounds, cursor);
                return None;
            }
            _ => return None,
        };
        (std::mem::replace(hovered, next_hover) != next_hover).then(canvas::Action::request_redraw)
    }

    fn mouse_interaction(
        &self,
        hovered: &Self::State,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.feedback.is_none() && hovered.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        hovered: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let wheel = Wheel::new(bounds.width, bounds.height);
        let mut frame = canvas::Frame::new(renderer, bounds.size());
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
        for (index, slice) in SLICES.iter().enumerate() {
            let angle = START + index as f32 * SWEEP;
            frame.stroke(
                &canvas::Path::line(wheel.center, wheel.point(angle, 1.0)),
                stroke,
            );
            frame.fill_text(canvas::Text {
                content: slice.label.into(),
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
        for index in 0..SLICES.len() {
            let angle = START + (index as f32 + 0.5) * SWEEP;
            assert_eq!(wheel.hit(wheel.point(angle, 0.75)), Some(index));
        }
        assert_eq!(wheel.hit(Point::ORIGIN), None);
        assert_eq!(wheel.hit(Point::new(240.0, 0.0)), Some(0));
    }

    #[test]
    fn pointer_motion_only_redraws_when_the_hovered_slice_changes() {
        use canvas::Program;

        let bounds = Rectangle::with_size(iced::Size::new(480.0, 480.0));
        let canvas = Canvas { feedback: None };
        let mut hovered = None;
        let mut move_to = |point| {
            canvas.update(
                &mut hovered,
                &Event::Mouse(mouse::Event::CursorMoved { position: point }),
                bounds,
                mouse::Cursor::Available(point),
            )
        };

        assert!(move_to(Point::new(5.0, 5.0)).is_none()); // outside the wheel
        let (_, redraw, _) = move_to(Point::new(240.0, 120.0)).unwrap().into_inner();
        assert_eq!(redraw, window::RedrawRequest::NextFrame); // enter the first slice
        assert!(move_to(Point::new(240.0, 90.0)).is_none()); // same slice
        assert!(move_to(Point::new(330.0, 120.0)).is_some()); // adjacent slice
        assert!(move_to(Point::new(5.0, 5.0)).is_some()); // clear the highlight
        assert!(move_to(Point::new(10.0, 10.0)).is_none()); // still outside
        assert!(move_to(Point::new(240.0, 120.0)).is_some()); // back inside

        let leave = Event::Mouse(mouse::Event::CursorLeft);
        assert!(
            canvas
                .update(&mut hovered, &leave, bounds, mouse::Cursor::Unavailable)
                .is_some()
        );
        assert!(
            canvas
                .update(&mut hovered, &leave, bounds, mouse::Cursor::Unavailable)
                .is_none()
        );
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
        let mut hovered = None;
        let redraw = Event::Window(window::Event::RedrawRequested(iced::time::Instant::now()));
        assert!(canvas::Program::update(&canvas, &mut hovered, &redraw, bounds, cursor).is_none());
        assert_eq!(hovered, Some(0));
        for geometry in
            canvas::Program::draw(&canvas, &hovered, &renderer, &Theme::Light, bounds, cursor)
        {
            renderer.draw_geometry(geometry);
        }
        let viewport = Viewport::with_physical_size(Size::new(480, 480), 1.0);
        let pixels = screenshot(&mut renderer, &viewport, Color::TRANSPARENT);
        let pixel = |x: usize, y: usize| &pixels[(y * 480 + x) * 4..][..4];

        assert_eq!(pixel(240, 210), TEAL.into_rgba8()); // just off the center
        assert_eq!(pixel(240, 120), TEAL.into_rgba8()); // well inside the wedge
        assert_eq!(pixel(240, 6), TEAL.into_rgba8()); // near the curved rim
        // Sample the adjacent fill well inside the label's radius. The WEB
        // BROWSER glyphs can cover pixels farther out, depending on the font.
        assert_eq!(pixel(300, 160), Color::WHITE.into_rgba8());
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
