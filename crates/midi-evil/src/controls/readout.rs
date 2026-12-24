use crate::accessibility::Accessible;
use eframe::egui::{self, Id, Response, Ui, Widget, emath::Numeric};
use std::ops::RangeInclusive;

pub(super) struct Readout<'a, Number> {
    pub value: &'a mut Number,
    pub range: RangeInclusive<f64>,
    pub id: Id,
    pub name: &'a str,
    pub unit: &'a str,
    pub step: f64,
    pub width: f32,
}

impl<Number: Numeric + std::fmt::Display> Widget for Readout<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let original = self.value.to_f64();
        let original_text_value = Number::from_f64(original)
            .to_string()
            .parse::<f64>()
            .unwrap_or(original);
        let minimum = *self.range.start();
        let maximum = *self.range.end();
        let mut response = ui
            .scope_builder(egui::UiBuilder::new().scope_id(self.id), |ui| {
                let field_id = ui.next_auto_id();
                let last = ui.data_mut(|data| data.get_temp::<f64>(self.id.with("last-value")));
                if last.is_some_and(|last| last != original) || !enabled {
                    // Native DragValue drafts survive external model updates unless cleared.
                    ui.data_mut(|data| data.remove::<String>(field_id));
                }
                ui.spacing_mut().interact_size.x = self.width - 4.0;
                ui.spacing_mut().button_padding.x = 2.0;
                let editing_context = ui.ctx().clone();
                let mut decimals = (-self.step.log10()).ceil().clamp(2.0, 6.0) as usize;
                // Fractional musical steps such as an eighth beat need all their digits.
                for precision in decimals..=6 {
                    let scaled = self.step * 10_f64.powi(precision as i32);
                    if (scaled - scaled.round()).abs() < 1e-7 {
                        decimals = precision;
                        break;
                    }
                }
                ui.add(
                    egui::DragValue::from_get_set(|new| {
                        if enabled
                            && let Some(value) = new
                            && value.is_finite()
                        {
                            let value = value.clamp(minimum, maximum);
                            *self.value = Number::from_f64(if Number::INTEGRAL {
                                value.round()
                            } else {
                                value
                            });
                        }
                        self.value.to_f64()
                    })
                    .range(self.range)
                    .speed(self.step)
                    .clamp_existing_to_range(false)
                    .update_while_editing(false)
                    .custom_parser(move |text| {
                        text.trim()
                            .replace('−', "-")
                            .parse::<f64>()
                            .ok()
                            .filter(|value| {
                                // Preserve untouched text, but let changed decimals reach clamp/round.
                                value.is_finite() && *value != original_text_value
                            })
                    })
                    .custom_formatter(move |value, _| {
                        if Number::INTEGRAL {
                            format!("{value:.0}")
                        } else if editing_context.memory(|memory| memory.has_focus(field_id)) {
                            Number::from_f64(value).to_string()
                        } else {
                            let text = format!("{value:.decimals$}")
                                .trim_end_matches('0')
                                .trim_end_matches('.')
                                .to_owned();
                            if text == "-0" { "0".to_owned() } else { text }
                        }
                    })
                    .suffix(if self.unit.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", self.unit)
                    }),
                )
                .named(format!("{}, value", self.name))
            })
            .inner;
        ui.data_mut(|data| data.insert_temp(self.id.with("last-value"), self.value.to_f64()));
        if response.dragged() {
            super::dragging(ui, response.id, false);
        }
        response.flags.set(
            egui::response::Flags::CHANGED,
            self.value.to_f64() != original,
        );
        response
    }
}

/// An exact gain field sharing the dial's draft and ownership rules.
pub fn gain_value(ui: &mut Ui, value: &mut f32, name: &str) -> Response {
    ui.add(Readout {
        value,
        range: 0.0..=1.0,
        id: super::parameter_id(ui, "gain-value"),
        name,
        unit: "",
        step: 0.01,
        width: 84.0,
    })
}
