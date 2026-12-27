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
    let text = ui.painter().layout_no_wrap(
        caption.into(),
        FontId::proportional(theme::CAPTION),
        theme::TEXT,
    );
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
        // Where the handle is, whether it is filled and the word each say which it is.
        let edge = if *value {
            theme::IVORY
        } else {
            theme::CONTROL_OUTLINE
        };
        painter.rect_stroke(socket, 1, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let handle = Rect::from_min_size(
            socket.min + vec2(if *value { 32.0 } else { 3.0 }, 3.0),
            vec2(18.0, 18.0),
        );
        if *value {
            painter.rect_filled(handle, 1, theme::IVORY);
        } else {
            painter.rect_stroke(handle, 1, Stroke::new(1.5, edge), egui::StrokeKind::Inside);
        }
        painter.text(
            pos2(
                socket.left() + if *value { 17.0 } else { 36.0 },
                socket.center().y,
            ),
            Align2::CENTER_CENTER,
            if *value { "ON" } else { "OFF" },
            FontId::monospace(theme::CAPTION),
            if *value { theme::IVORY } else { theme::MUTED },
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
