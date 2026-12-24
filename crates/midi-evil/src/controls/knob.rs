//! The parameter control's two faces: a dial and a fader.

use super::parameter::{Face, Parameter, Unit};
use eframe::egui::{Response, Ui, Widget, emath::Numeric};
use std::ops::RangeInclusive;

pub struct Knob<'a, Number> {
    parameter: Parameter<'a, Number>,
    caption: &'a str,
    width: f32,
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
            parameter: Parameter::new(value, range, parameter, name),
            caption,
            width: 84.0,
        }
    }
    pub fn unit(mut self, unit: Unit) -> Self {
        self.parameter.unit = unit;
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.parameter.step = step;
        self
    }
    pub fn logarithmic(mut self) -> Self {
        self.parameter.logarithmic = true;
        self
    }
    pub fn compact(mut self) -> Self {
        self.width = 52.0;
        self
    }
}

impl<Number: Numeric + std::fmt::Display> Widget for Knob<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.parameter.show(
            ui,
            Face::Dial {
                caption: self.caption,
                width: self.width,
            },
        )
    }
}

/// A channel's or the output's level, moved along a slot.
pub struct Fader<'a, Number> {
    parameter: Parameter<'a, Number>,
}

impl<'a, Number: Numeric> Fader<'a, Number> {
    pub fn new(
        value: &'a mut Number,
        range: RangeInclusive<Number>,
        parameter: impl std::hash::Hash + std::fmt::Debug,
        name: &'a str,
    ) -> Self {
        Self {
            parameter: Parameter::new(value, range, parameter, name),
        }
    }
    pub fn unit(mut self, unit: Unit) -> Self {
        self.parameter.unit = unit;
        self
    }
}

impl<Number: Numeric + std::fmt::Display> Widget for Fader<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.parameter.show(ui, Face::Fader)
    }
}
