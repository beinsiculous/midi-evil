//! Where a lane's points are drawn, and which point or value the pointer is over.

use std::ops::RangeInclusive;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

use super::{Join, LanePoint};
use crate::theme;

pub const LANE_HEIGHT: f32 = 104.0;
const POINT_RADIUS: f32 = 4.0;
/// A 24-pixel target around each point.
pub const HIT_RADIUS: f32 = 12.0;
const LINE_COLOR: Color32 = theme::PURPLE;
const CURSOR_COLOR: Color32 = theme::IVORY;
const CENTRE_COLOR: Color32 = Color32::from_rgb(90, 115, 125);

/// How a lane maps ticks and values onto its rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub rect: Rect,
    pub pixels_per_tick: f32,
    pub lowest: f64,
    pub highest: f64,
}

impl Scale {
    pub fn new(rect: Rect, pixels_per_tick: f32, range: RangeInclusive<f64>) -> Self {
        Self {
            rect,
            pixels_per_tick,
            lowest: *range.start(),
            highest: *range.end(),
        }
    }

    pub fn value_position(&self, value: f64) -> f32 {
        let span = (self.highest - self.lowest).max(f64::MIN_POSITIVE);
        let normalized = ((value - self.lowest) / span).clamp(0.0, 1.0) as f32;
        self.rect.bottom() - normalized * self.rect.height()
    }

    pub fn point_position(&self, point: LanePoint) -> Pos2 {
        Pos2::new(
            self.rect.left() + point.tick as f32 * self.pixels_per_tick,
            self.value_position(point.value),
        )
    }

    /// The value at the pointer's height, before the lane rounds or clamps it.
    pub fn value_at(&self, position: Pos2) -> f64 {
        let normalized = ((self.rect.bottom() - position.y) / self.rect.height()).clamp(0.0, 1.0);
        self.lowest + f64::from(normalized) * (self.highest - self.lowest)
    }

    /// The snapped tick under the pointer.
    pub fn tick_at(&self, position: Pos2, snap: u64) -> u64 {
        let tick = ((position.x - self.rect.left()) / self.pixels_per_tick).max(0.0) as u64;
        crate::piano_roll::snap_tick(tick, snap)
    }

    /// The point nearest the pointer within its target, by position.
    pub fn point_at(&self, points: &[LanePoint], position: Pos2) -> Option<usize> {
        points
            .iter()
            .enumerate()
            .map(|(index, point)| (index, position.distance(self.point_position(*point))))
            .filter(|(_, distance)| *distance <= HIT_RADIUS)
            .min_by(|first, second| first.1.total_cmp(&second.1))
            .map(|(index, _)| index)
    }
}

/// The value grid, the beats and bars, and the line at the lane's centre when it has one.
pub fn draw_grid(
    painter: &egui::Painter,
    scale: Scale,
    timeline_ticks: u64,
    beat: u64,
    bar: u64,
    centre: Option<f64>,
) {
    let rect = scale.rect;
    for division in 0..=4 {
        let y = rect.top() + rect.height() * division as f32 / 4.0;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(0.5, theme::BORDER),
        );
    }
    let beat = beat.max(1);
    let bar = bar.max(1);
    let mut tick = 0;
    while tick <= timeline_ticks {
        let x = rect.left() + tick as f32 * scale.pixels_per_tick;
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(if tick % bar == 0 { 1.0 } else { 0.5 }, theme::BORDER),
        );
        tick += beat;
    }
    if let Some(centre) = centre {
        let y = scale.value_position(centre);
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, CENTRE_COLOR),
        );
    }
}

/// The line through the points, held until the next point or ramped to it, then the points,
/// the cursor's larger and lighter.
pub fn draw_points(
    painter: &egui::Painter,
    scale: Scale,
    points: &[LanePoint],
    joined_by: Join,
    cursor: Option<usize>,
) {
    let stroke = Stroke::new(1.5, LINE_COLOR);
    for pair in points.windows(2) {
        let from = scale.point_position(pair[0]);
        let to = scale.point_position(pair[1]);
        match joined_by {
            Join::Stepped => {
                let corner = Pos2::new(to.x, from.y);
                painter.line_segment([from, corner], stroke);
                painter.line_segment([corner, to], stroke);
            }
            Join::Linear => {
                painter.line_segment([from, to], stroke);
            }
        }
    }
    for (position, point) in points.iter().enumerate() {
        let at_cursor = cursor == Some(position);
        painter.circle_filled(
            scale.point_position(*point),
            if at_cursor {
                POINT_RADIUS + 1.0
            } else {
                POINT_RADIUS
            },
            if at_cursor { CURSOR_COLOR } else { LINE_COLOR },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_map_onto_the_lane_by_its_own_range() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(100.0, 100.0));
        let pan = Scale::new(rect, 1.0, -1.0..=1.0);
        assert!(pan.value_at(Pos2::new(0.0, 50.0)).abs() < 0.01);
        assert_eq!(pan.value_position(0.0), 50.0);
        let bits = Scale::new(rect, 1.0, 1.0..=16.0);
        assert_eq!(bits.value_at(Pos2::new(0.0, 0.0)), 16.0);
    }

    #[test]
    fn a_point_is_hit_within_a_24_pixel_target_and_the_nearest_wins() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(1_000.0, 100.0));
        let scale = Scale::new(rect, 1.0, 0.0..=100.0);
        let points = [
            LanePoint {
                tick: 100,
                value: 50.0,
            },
            LanePoint {
                tick: 110,
                value: 50.0,
            },
        ];
        assert_eq!(scale.point_at(&points, Pos2::new(88.5, 50.0)), Some(0));
        assert_eq!(scale.point_at(&points, Pos2::new(87.0, 50.0)), None);
        assert_eq!(scale.point_at(&points, Pos2::new(108.0, 50.0)), Some(1));
    }
}
