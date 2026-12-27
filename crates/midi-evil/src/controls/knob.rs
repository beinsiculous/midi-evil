//! The parameter control's faces: a dial, a fader, a rail and a wheel.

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
    pub fn words(mut self, words: &'a dyn Fn(f64) -> String) -> Self {
        self.parameter.words = Some(words);
        self
    }
    pub fn help(mut self, help: &'a str) -> Self {
        self.parameter.help = Some(help);
        self
    }
    pub fn logarithmic(mut self) -> Self {
        self.parameter.logarithmic = true;
        self
    }
    /// As a rail's: each step of the keys a twentieth of the way along a logarithmic range.
    pub fn logarithmic_from(mut self, smallest: f64) -> Self {
        self.parameter.steps_along_the_way_from = Some(smallest);
        self
    }
    pub fn compact(self) -> Self {
        self.narrow(52.0)
    }
    /// Small, in a column this wide.
    pub fn narrow(mut self, width: f32) -> Self {
        self.width = width;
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
    height: f32,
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
            height: 132.0,
        }
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn unit(mut self, unit: Unit) -> Self {
        self.parameter.unit = unit;
        self
    }
}

impl<Number: Numeric + std::fmt::Display> Widget for Fader<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.parameter.show(
            ui,
            Face::Fader {
                height: self.height,
            },
        )
    }
}

/// A value moved along a horizontal slot, in one row with its caption and its typed field.
pub struct Rail<'a, Number> {
    parameter: Parameter<'a, Number>,
    caption: &'a str,
    width: f32,
}

impl<'a, Number: Numeric> Rail<'a, Number> {
    /// `width` is the whole row's.
    pub fn new(
        value: &'a mut Number,
        range: RangeInclusive<Number>,
        parameter: impl std::hash::Hash + std::fmt::Debug,
        caption: &'a str,
        name: &'a str,
        width: f32,
    ) -> Self {
        Self {
            parameter: Parameter::new(value, range, parameter, name),
            caption,
            width,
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
    pub fn words(mut self, words: &'a dyn Fn(f64) -> String) -> Self {
        self.parameter.words = Some(words);
        self
    }
    pub fn help(mut self, help: &'a str) -> Self {
        self.parameter.help = Some(help);
        self
    }
    pub fn explained(mut self, explanation: &'a str) -> Self {
        self.parameter.explanation = Some(explanation);
        self
    }
    /// Makes the slot logarithmic, each step of the keys a twentieth of the way along it, to the
    /// nearest whole `step`. `smallest` is the least value above a lowest of zero.
    pub fn logarithmic_from(mut self, smallest: f64) -> Self {
        self.parameter.steps_along_the_way_from = Some(smallest);
        self
    }
}

impl<Number: Numeric + std::fmt::Display> Widget for Rail<'_, Number> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.parameter.show(
            ui,
            Face::Rail {
                caption: self.caption,
                width: self.width,
            },
        )
    }
}

/// A pitch wheel. It says whether the pointer has it, since only its caller knows what letting
/// go of it does.
pub struct Wheel<'a, Number> {
    parameter: Parameter<'a, Number>,
    height: f32,
}

/// What the pointer does to a wheel this frame; its typed field is not the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelPointer {
    Away,
    Down,
    /// It let go, perhaps in the frame it pressed.
    LetGo,
}

impl<'a, Number: Numeric + std::fmt::Display> Wheel<'a, Number> {
    /// A percent of its range, each step one of them.
    pub fn new(
        value: &'a mut Number,
        range: RangeInclusive<Number>,
        parameter: impl std::hash::Hash + std::fmt::Debug,
        name: &'a str,
        height: f32,
    ) -> Self {
        let mut parameter = Parameter::new(value, range, parameter, name);
        parameter.unit = Unit::Percent;
        Self { parameter, height }
    }
    pub fn words(mut self, words: &'a dyn Fn(f64) -> String) -> Self {
        self.parameter.words = Some(words);
        self
    }
    pub fn help(mut self, help: &'a str) -> Self {
        self.parameter.help = Some(help);
        self
    }
    /// Whether a pointer on the wheel moves it: its caller may have put the value back while
    /// the button is still down.
    pub fn pointer_moves_it(mut self, moves: bool) -> Self {
        self.parameter.pointer_moves_it = moves;
        self
    }
    pub fn show(self, ui: &mut Ui) -> WheelPointer {
        let id = super::parameter_id(ui, self.parameter.parameter);
        self.parameter.show(
            ui,
            Face::Wheel {
                height: self.height,
            },
        );
        match ui.ctx().read_response(id) {
            Some(wheel) if wheel.is_pointer_button_down_on() => WheelPointer::Down,
            Some(wheel) if wheel.clicked() || wheel.drag_stopped() => WheelPointer::LetGo,
            _ => WheelPointer::Away,
        }
    }
}
