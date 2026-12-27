use crate::accessibility::Accessible;
use eframe::egui::{self, Id, Response, Ui, Widget};
use std::ops::RangeInclusive;

/// The typed field beside a dial or a fader. It holds the value as it is shown — a percent from
/// 0 to 100 where the control stores a fraction — and its caller writes it back.
pub(super) struct Readout<'a> {
    pub value: &'a mut f64,
    pub integral: bool,
    pub range: RangeInclusive<f64>,
    pub id: Id,
    pub name: &'a str,
    pub suffix: &'a str,
    pub step: f64,
    pub width: f32,
}

/// The digits a value of this step is shown with: two at least, and all of a fractional musical
/// step such as an eighth beat.
fn decimals(step: f64) -> usize {
    let fewest = (-step.log10()).ceil().clamp(2.0, 6.0) as usize;
    (fewest..=6)
        .find(|precision| {
            let scaled = step * 10_f64.powi(*precision as i32);
            (scaled - scaled.round()).abs() < 1e-7
        })
        .unwrap_or(fewest)
}

/// "62", "0.25", "-3.5": a value as the field shows it while it is not being typed in, and as
/// its control's value text says it.
pub(super) fn number_text(value: f64, step: f64, integral: bool) -> String {
    if integral {
        return format!("{value:.0}");
    }
    let decimals = decimals(step);
    let text = format!("{value:.decimals$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned();
    if text == "-0" { "0".to_owned() } else { text }
}

impl Widget for Readout<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let original = *self.value;
        let minimum = *self.range.start();
        let maximum = *self.range.end();
        let (integral, step) = (self.integral, self.step);
        let mut response = ui
            .scope_builder(egui::UiBuilder::new().scope_id(self.id), |ui| {
                let field_id = ui.next_auto_id();
                let last = ui.data_mut(|data| data.get_temp::<f64>(self.id.with("last-value")));
                if last.is_some_and(|last| last != original) || !enabled {
                    // Native DragValue drafts survive external model updates unless cleared.
                    ui.data_mut(|data| data.remove::<String>(field_id));
                }
                // Where its column is only as wide as a finger needs, it takes all of it.
                let least = ui.spacing().interact_size.y.min(self.width);
                ui.spacing_mut().interact_size.x = (self.width - 4.0).max(least);
                ui.spacing_mut().button_padding.x = 2.0;
                let editing_context = ui.ctx().clone();
                ui.add(
                    egui::DragValue::from_get_set(|new| {
                        if enabled
                            && let Some(value) = new
                            && value.is_finite()
                        {
                            let value = value.clamp(minimum, maximum);
                            *self.value = if integral { value.round() } else { value };
                        }
                        *self.value
                    })
                    .range(self.range)
                    .speed(step)
                    .clamp_existing_to_range(false)
                    .update_while_editing(false)
                    .custom_parser(move |text| {
                        text.trim()
                            .replace('−', "-")
                            .parse::<f64>()
                            .ok()
                            .filter(|value| {
                                // Preserve untouched text, but let changed decimals reach clamp/round.
                                value.is_finite() && *value != original
                            })
                    })
                    .custom_formatter(move |value, _| {
                        if !integral && editing_context.memory(|memory| memory.has_focus(field_id))
                        {
                            value.to_string()
                        } else {
                            number_text(value, step, integral)
                        }
                    })
                    .suffix(if self.suffix.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", self.suffix)
                    }),
                )
                .named(crate::speech::mixer::readout_name(self.name))
            })
            .inner;
        ui.data_mut(|data| data.insert_temp(self.id.with("last-value"), *self.value));
        if response.dragged() {
            super::dragging(ui, response.id, false);
        }
        response
            .flags
            .set(egui::response::Flags::CHANGED, *self.value != original);
        response
    }
}
