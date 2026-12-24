use eframe::egui::{
    self, EventFilter, Id, Key, Response, Sense, Ui, Widget, WidgetInfo,
    accesskit::{Action, ActionData},
    emath::Numeric,
    vec2,
};
use std::ops::RangeInclusive;

pub struct Knob<'a, Number> {
    value: &'a mut Number,
    range: RangeInclusive<Number>,
    parameter: Id,
    caption: &'a str,
    name: &'a str,
    unit: &'a str,
    step: f64,
    logarithmic: bool,
    width: f32,
}

#[derive(Clone, Copy)]
struct Drag {
    value: f64,
    delta: egui::Vec2,
}

impl<'a, Number: Numeric> Knob<'a, Number> {
    pub fn new(
        value: &'a mut Number,
        range: RangeInclusive<Number>,
        parameter: impl std::hash::Hash + std::fmt::Debug,
        caption: &'a str,
        name: &'a str,
    ) -> Self {
        Self {
            value,
            range,
            parameter: Id::unique(parameter),
            caption,
            name,
            unit: "",
            step: if Number::INTEGRAL { 1.0 } else { 0.01 },
            logarithmic: false,
            width: 84.0,
        }
    }
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
    pub fn logarithmic(mut self) -> Self {
        self.logarithmic = true;
        self
    }
    pub fn compact(mut self) -> Self {
        self.width = 52.0;
        self
    }
}

impl<Number: Numeric + std::fmt::Display> Widget for Knob<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        let id = super::parameter_id(ui, self.parameter);
        let minimum = self.range.start().to_f64();
        let maximum = self.range.end().to_f64();
        let original = self.value.to_f64();
        let accessible_name = if self.unit.is_empty() {
            self.name.to_owned()
        } else {
            format!("{} ({})", self.name, self.unit)
        };
        let logarithmic = self.logarithmic && minimum > 0.0;
        let fraction = |value: f64| {
            let value = value.clamp(minimum, maximum);
            if logarithmic {
                (value / minimum).ln() / (maximum / minimum).ln()
            } else {
                (value - minimum) / (maximum - minimum)
            }
        };
        let enabled = ui.is_enabled();
        let mut candidate = original;
        let inner = ui.allocate_ui_with_layout(
            vec2(self.width, if self.width < 60.0 { 85.0 } else { 107.0 }),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.set_width(self.width);
                ui.spacing_mut().item_spacing.y = 3.0;
                let (_, rect) = ui.allocate_space(vec2(
                    self.width,
                    if self.width < 60.0 { 54.0 } else { 76.0 },
                ));
                let mut dial = ui.interact(rect, id, Sense::click_and_drag());
                if dial.clicked() || dial.drag_started() {
                    dial.request_focus();
                }
                if enabled {
                    if dial.has_focus() {
                        ui.memory_mut(|memory| {
                            memory.set_focus_lock_filter(
                                id,
                                EventFilter {
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    ..Default::default()
                                },
                            )
                        });
                        ui.input(|input| {
                            let increment = input.num_presses(Key::ArrowUp)
                                + input.num_presses(Key::ArrowRight);
                            let decrement = input.num_presses(Key::ArrowDown)
                                + input.num_presses(Key::ArrowLeft);
                            candidate += (increment as f64 - decrement as f64) * self.step;
                            if input.key_pressed(Key::Home) {
                                candidate = minimum;
                            }
                            if input.key_pressed(Key::End) {
                                candidate = maximum;
                            }
                        });
                    }
                    ui.input(|input| {
                        candidate += (input.num_accesskit_action_requests(id, Action::Increment)
                            as f64
                            - input.num_accesskit_action_requests(id, Action::Decrement) as f64)
                            * self.step;
                        for request in input.accesskit_action_requests(id, Action::SetValue) {
                            if let Some(ActionData::NumericValue(value)) = request.data
                                && value.is_finite()
                            {
                                candidate = value;
                            }
                        }
                    });
                    if dial.dragged() {
                        super::dragging(ui, id, true);
                        let mut drag =
                            ui.data_mut(|data| data.get_temp::<Drag>(id))
                                .unwrap_or(Drag {
                                    value: original,
                                    delta: egui::Vec2::ZERO,
                                });
                        let total = dial.total_drag_delta().unwrap_or_default();
                        let movement = total - drag.delta;
                        let fine = ui.input(|input| input.modifiers.shift);
                        let distance = f64::from(movement.x - movement.y);
                        if distance != 0.0 {
                            if fine {
                                drag.value += distance * self.step * 0.1;
                            } else if logarithmic {
                                drag.value = (drag.value.max(minimum).ln()
                                    + distance / 200.0 * (maximum / minimum).ln())
                                .exp();
                            } else {
                                drag.value += distance * (maximum - minimum) / 200.0;
                            }
                            drag.value = drag.value.clamp(minimum, maximum);
                            candidate = drag.value;
                        }
                        drag.delta = total;
                        ui.data_mut(|data| data.insert_temp(id, drag));
                    } else {
                        ui.data_mut(|data| data.remove::<Drag>(id));
                    }
                }
                if candidate != original && candidate.is_finite() && enabled {
                    candidate = candidate.clamp(minimum, maximum);
                    if Number::INTEGRAL {
                        candidate = candidate.round();
                    }
                    *self.value = Number::from_f64(candidate);
                }
                if self.value.to_f64() != original {
                    dial.mark_changed();
                }
                dial.widget_info(|| {
                    WidgetInfo::slider(enabled, self.value.to_f64(), &accessible_name)
                });
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_min_numeric_value(minimum);
                    node.set_max_numeric_value(maximum);
                    node.set_numeric_value_step(self.step);
                    if enabled {
                        node.add_action(Action::SetValue);
                        if self.value.to_f64() < maximum {
                            node.add_action(Action::Increment);
                        }
                        if self.value.to_f64() > minimum {
                            node.add_action(Action::Decrement);
                        }
                    }
                });
                super::paint::dial(ui, &dial, fraction(self.value.to_f64()), self.caption);
                let readout = ui.add(super::readout::Readout {
                    value: self.value,
                    range: minimum..=maximum,
                    id: id.with("readout"),
                    name: &accessible_name,
                    unit: self.unit,
                    step: self.step,
                    width: self.width,
                });
                ui.ctx()
                    .accesskit_node_builder(id, |node| node.set_numeric_value(self.value.to_f64()));
                let mut response = if readout.has_focus() || readout.lost_focus() {
                    readout.union(dial)
                } else {
                    dial.union(readout)
                };
                // Text changes in an uncommitted native draft are not model edits.
                response.flags.set(
                    egui::response::Flags::CHANGED,
                    self.value.to_f64() != original,
                );
                response
            },
        );
        inner.inner.on_hover_text(format!(
            "{} · drag up/right; Shift for fine adjustment. Click the value to type.",
            self.name
        ))
    }
}
