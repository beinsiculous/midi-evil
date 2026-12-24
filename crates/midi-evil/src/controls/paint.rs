use crate::theme;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Response, Shape, Stroke, Ui, vec2};

pub(super) fn dial(ui: &Ui, response: &Response, fraction: f64, caption: &str) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let small = rect.width() < 60.0;
    let radius = if small { 13.0 } else { 22.0 };
    let center = rect.center() + vec2(0.0, 6.0);
    let socket = Rect::from_center_size(center, vec2(radius * 2.0 + 12.0, radius * 2.0 + 12.0));
    painter.rect_filled(socket.translate(vec2(0.0, 2.0)), 2, theme::BACKGROUND);
    painter.rect_filled(socket, 2, theme::RAISED);
    painter.rect_stroke(
        socket,
        2,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    for mark in 0..=8 {
        let angle = (135.0 + f32::from(mark as u8) * 270.0 / 8.0).to_radians();
        let vector = vec2(angle.cos(), angle.sin());
        painter.line_segment(
            [
                center + vector * (radius + 4.0),
                center + vector * (radius + 6.0),
            ],
            Stroke::new(
                1.0,
                if mark == 0 || mark == 8 {
                    theme::RED
                } else {
                    theme::MUTED
                },
            ),
        );
    }
    let points: Vec<Pos2> = (0..16)
        .map(|index| {
            let angle = index as f32 * std::f32::consts::TAU / 16.0;
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(Shape::convex_polygon(
        points,
        theme::BORDER,
        Stroke::new(1.0, theme::MUTED),
    ));
    painter.circle_filled(center - vec2(0.0, 1.0), radius - 4.0, theme::PANEL);
    let angle = (135.0 + fraction as f32 * 270.0).to_radians();
    let vector = vec2(angle.cos(), angle.sin());
    painter.line_segment(
        [
            center + vector * (radius * 0.25),
            center + vector * (radius - 4.0),
        ],
        Stroke::new(3.0, theme::IVORY),
    );
    painter.rect_filled(
        Rect::from_center_size(center, vec2(3.0, 3.0)),
        0,
        theme::RED,
    );
    painter.text(
        rect.center_top() + vec2(0.0, 7.0),
        Align2::CENTER_CENTER,
        caption,
        FontId::proportional(if small { 9.0 } else { 11.0 }),
        theme::TEXT,
    );
    focus_ring(ui, response);
}

/// A fader's slot and its cap, the cap's top edge at `fraction` of the way up the slot.
pub(super) fn fader(ui: &Ui, response: &Response, fraction: f64) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let slot = fader_slot(rect);
    painter.rect_filled(slot, 2, theme::BACKGROUND);
    painter.rect_stroke(
        slot,
        2,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    let cap_center = Pos2::new(
        rect.center().x,
        slot.bottom() - fraction as f32 * slot.height(),
    );
    let cap = Rect::from_center_size(cap_center, vec2(rect.width() - 6.0, FADER_CAP_HEIGHT));
    painter.rect_filled(cap, 2, theme::RAISED);
    painter.rect_stroke(
        cap,
        2,
        Stroke::new(1.0, theme::MUTED),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            cap.left_center() + vec2(3.0, 0.0),
            cap.right_center() - vec2(3.0, 0.0),
        ],
        Stroke::new(2.0, theme::IVORY),
    );
    focus_ring(ui, response);
}

/// The slot a fader's cap travels, half a cap short of the fader's rect at either end.
fn fader_slot(rect: Rect) -> Rect {
    Rect::from_center_size(rect.center(), vec2(6.0, rect.height() - FADER_CAP_HEIGHT))
}

/// How far up a fader's slot a height on screen is, from 0 at its bottom to 1 at its top.
pub(super) fn fader_fraction_at(rect: Rect, y: f32) -> f64 {
    let slot = fader_slot(rect);
    f64::from(((slot.bottom() - y) / slot.height()).clamp(0.0, 1.0))
}

/// The fader cap's height, which the slot leaves room for at either end.
pub(super) const FADER_CAP_HEIGHT: f32 = 14.0;

fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() || response.hovered() {
        ui.painter().rect_stroke(
            response.rect,
            2,
            Stroke::new(if response.has_focus() { 2.0 } else { 1.0 }, theme::IVORY),
            egui::StrokeKind::Inside,
        );
    }
}
