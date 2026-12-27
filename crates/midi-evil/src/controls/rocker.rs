use crate::theme;
use eframe::egui::{
    self, Align2, FontId, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};

/// A checkbox with a short caption and a descriptive spoken name.
pub fn switch(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut bool,
    caption: &str,
    name: &str,
) -> Response {
    let text = ui
        .painter()
        .layout_no_wrap(caption.into(), FontId::proportional(11.0), theme::TEXT);
    let height = crate::layout::of(ui.ctx()).target().max(30.0);
    let (_, rect) = ui.allocate_space(vec2((text.size().x + 67.0).max(90.0), height));
    let mut response = ui.interact(rect, super::parameter_id(ui, id), Sense::click());
    let unavailable = super::why_unavailable(ui.ctx());
    let opacity = ui.opacity();
    if unavailable.is_some() {
        ui.multiply_opacity(ui.visuals().disabled_alpha());
    }
    if response.clicked()
        && let Some(reason) = unavailable
    {
        response.request_focus();
        super::refuse(ui.ctx(), reason);
    } else if response.clicked() && ui.is_enabled() {
        response.request_focus();
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *value, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let socket = Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.center().y - 12.0),
            vec2(53.0, 24.0),
        );
        painter.rect_filled(socket, 1, theme::BACKGROUND);
        painter.rect_stroke(
            socket,
            1,
            Stroke::new(1.0, theme::CONTROL_OUTLINE),
            egui::StrokeKind::Inside,
        );
        let handle = Rect::from_min_size(
            socket.min + vec2(if *value { 29.0 } else { 3.0 }, 3.0),
            vec2(21.0, 18.0),
        );
        painter.rect_filled(handle.translate(vec2(0.0, 2.0)), 1, theme::BORDER);
        painter.rect_filled(handle, 1, theme::IVORY);
        painter.line_segment(
            [
                handle.left_top() + vec2(3.0, 1.0),
                handle.right_top() + vec2(-3.0, 1.0),
            ],
            Stroke::new(1.0, theme::TEXT),
        );
        let indicator = pos2(
            socket.left() + if *value { 14.0 } else { 40.0 },
            socket.center().y,
        );
        painter.rect_filled(
            Rect::from_center_size(indicator - vec2(0.0, 4.0), vec2(4.0, 4.0)),
            0,
            if *value { theme::RED } else { theme::MUTED },
        );
        painter.text(
            indicator + vec2(0.0, 4.0),
            Align2::CENTER_CENTER,
            if *value { "ON" } else { "OFF" },
            FontId::monospace(9.0),
            theme::TEXT,
        );
        painter.galley(
            pos2(rect.left() + 61.0, rect.center().y - text.size().y / 2.0),
            text,
            theme::TEXT,
        );
        if response.has_focus() || response.hovered() {
            painter.rect_stroke(
                rect,
                2,
                Stroke::new(if response.has_focus() { 2.0 } else { 1.0 }, theme::IVORY),
                egui::StrokeKind::Inside,
            );
        }
    }
    ui.set_opacity(opacity);
    if let Some(reason) = unavailable {
        let response = response.on_hover_text(crate::speech::unavailable_reason(reason));
        super::describe(ui.ctx(), response.id, reason);
        return response;
    }
    response.on_hover_text(name)
}
