use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use web_time::Instant;

use crate::accessibility::Accessible;
use crate::controls::{ListItems, ShowList};
use crate::midi_ports::{MidiConnection, MidiConnectionState, MidiPort, MidiPorts, MidiStanding};
use crate::recording::InputEvent;
use crate::speech;

/// The MIDI input control: the port chosen from the ports there are, and the refresh button that
/// asks for them. Every message the chosen port sends is parsed where it arrives and consumed by
/// the same performance and recording path as the on-screen keyboard and pads.
///
/// What it says — a change of where access stands, of the ports there are, or of the chosen
/// port's connection — is said once and is then the control's description until the next; the
/// application takes each sentence to report. What the first reading finds is said to nobody, so
/// a window or a page nobody has touched reads as it always has.
pub struct MidiInput {
    access: Box<dyn MidiPorts>,
    standing: MidiStanding,
    ports: Vec<MidiPort>,
    /// Kept by identity, so a list that changes around it leaves it chosen.
    chosen: Option<MidiPort>,
    connection: Option<Box<dyn MidiConnection>>,
    said_open: bool,
    sender: Sender<(MidiReceived, Instant)>,
    receiver: Receiver<(MidiReceived, Instant)>,
    /// The small label beside the control.
    message: String,
    description: Option<String>,
    sentences: Vec<String>,
}

/// What arrives from the chosen port, in the order it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiReceived {
    Event(InputEvent),
    /// The port is no longer listened to — it went, it failed, or another choice was made — so
    /// what it held will never be let go by a message.
    Gone,
}

impl MidiInput {
    /// Reads the ports there are, asking nothing.
    pub fn new(mut access: Box<dyn MidiPorts>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let ports = access.ports();
        let standing = access.standing();
        // Where access cannot be had, or has not been asked for, that is what the control says
        // from the start to whoever reaches it.
        let description = matches!(standing, MidiStanding::NotAsked | MidiStanding::Unsupported)
            .then(|| speech::midi_standing(&standing, 0));
        let message = match &standing {
            MidiStanding::Failed(reason) => reason.clone(),
            _ => description
                .clone()
                .unwrap_or_else(|| speech::NO_MIDI_INPUT_CONNECTED.to_owned()),
        };
        Self {
            access,
            standing,
            ports,
            chosen: None,
            connection: None,
            said_open: false,
            sender,
            receiver,
            message,
            description,
            sentences: Vec::new(),
        }
    }

    /// As if this port had been chosen and had opened.
    #[cfg(test)]
    pub(crate) fn pretend_chosen(&mut self, name: &str) {
        self.chosen = Some(MidiPort {
            id: name.to_owned(),
            name: name.to_owned(),
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let mut choice = None;
        // A device's name can be longer than a bar: it is cut short here, and said whole.
        const NAME: f32 = 128.0;
        let combo = crate::layout::part(ui, "midi-input-list", |ui| {
            ui.set_max_width(NAME);
            egui::ComboBox::from_id_salt("midi-input-port")
                .truncate()
                .selected_text(
                    self.chosen
                        .as_ref()
                        .map_or("MIDI input: off", |port| port.name.as_str()),
                )
                .show_list(ui, "MIDI input port", "MIDI inputs", |ui| {
                    if ui.list_label(self.chosen.is_none(), "Off").clicked() {
                        choice = Some(None);
                    }
                    for port in &self.ports {
                        let chosen = self
                            .chosen
                            .as_ref()
                            .is_some_and(|chosen| chosen.id == port.id);
                        // A device may have the name of anything else in sight, a view's too.
                        let name = format!("{}, MIDI input", port.name);
                        if ui.list_label(chosen, &port.name).named(name).clicked() {
                            choice = Some(Some(port.clone()));
                        }
                    }
                })
                .response
        });
        self.describe(&combo);
        let refresh = ui
            .add(crate::layout::short_button(ui.ctx(), "↻"))
            .on_hover_text(format!("Refresh MIDI inputs\n{}", self.message))
            .named("Refresh MIDI inputs");
        self.describe(&refresh);
        // Every choice is a new one, the same port again included: whatever the last choice
        // opened is ended before the next is made.
        if let Some(port) = choice {
            self.choose(port);
        }
        if refresh.clicked() {
            self.refresh();
        }
    }

    /// What the control says, in as much of `width` as it takes.
    pub fn show_message(&self, ui: &mut egui::Ui, width: f32) {
        ui.scope(|ui| {
            ui.set_max_width(width.min(ui.available_width()));
            let words = egui::RichText::new(&self.message).small();
            if width.is_finite() {
                ui.add(egui::Label::new(words).truncate());
            } else {
                ui.label(words);
            }
        });
    }

    /// Reads where things stand, as the application does on every wake: an answer the browser
    /// gave since, a list it says has changed, a port that has opened.
    pub fn wake(&mut self) {
        let standing = self.access.standing();
        if standing != self.standing {
            self.standing = standing;
            let reading = if self.standing == MidiStanding::Granted {
                self.read_ports()
            } else {
                Reading::Unchanged
            };
            if self.standing != MidiStanding::Asking && reading != Reading::ChosenGone {
                self.say(speech::midi_standing(&self.standing, self.ports.len()));
            }
        } else if self.standing == MidiStanding::Granted
            && self.access.list_changed()
            && self.read_ports() == Reading::Changed
        {
            self.say(speech::midi_standing(&self.standing, self.ports.len()));
        }
        self.read_connection();
    }

    /// What the control has said since the last call, oldest first, for the application to
    /// report.
    pub fn take_sentences(&mut self) -> Vec<String> {
        std::mem::take(&mut self.sentences)
    }

    pub fn poll(&self) -> Vec<(MidiReceived, Instant)> {
        let mut events = Vec::new();
        while let Ok(event) = self.receiver.try_recv() {
            events.push(event);
        }
        events
    }

    /// Asks — the one act that may put a prompt in front of a person — then says what comes of
    /// it, every time it is pressed: the answer, or that the answer is awaited.
    /// A reading that failed is tried again: the fault may have gone.
    fn refresh(&mut self) {
        self.access.ask();
        self.standing = self.access.standing();
        let reading = if matches!(
            self.standing,
            MidiStanding::Granted | MidiStanding::Failed(_)
        ) {
            self.read_ports()
        } else {
            Reading::Unchanged
        };
        if reading != Reading::ChosenGone {
            self.say(speech::midi_standing(&self.standing, self.ports.len()));
        }
    }

    /// Reads the ports again, and ends the choice when the chosen port is no longer among them,
    /// saying so. A reading that failed leaves the list as it was.
    fn read_ports(&mut self) -> Reading {
        let ports = self.access.ports();
        self.standing = self.access.standing();
        if self.standing != MidiStanding::Granted || ports == self.ports {
            return Reading::Unchanged;
        }
        self.ports = ports;
        let gone = self
            .chosen
            .as_ref()
            .is_some_and(|chosen| !self.ports.iter().any(|port| port.id == chosen.id));
        if gone {
            self.end_choice();
            self.say(speech::MIDI_INPUT_GONE);
            return Reading::ChosenGone;
        }
        Reading::Changed
    }

    fn choose(&mut self, port: Option<MidiPort>) {
        self.end_choice();
        let Some(port) = port else {
            self.message = speech::NO_MIDI_INPUT_CONNECTED.to_owned();
            self.description = Some(self.message.clone());
            return;
        };
        let sender = self.sender.clone();
        let forward = Box::new(move |bytes: &[u8], received_at| {
            if let Some(event) = parse_message(bytes) {
                let _ = sender.send((MidiReceived::Event(event), received_at));
            }
        });
        self.connection = Some(self.access.connect(&port, forward));
        self.chosen = Some(port);
        self.read_connection();
    }

    /// Ends the choice there is. The connection goes first, so nothing it was handed is called
    /// once the choice has ended.
    fn end_choice(&mut self) {
        self.connection = None;
        self.chosen = None;
        if std::mem::take(&mut self.said_open) {
            // Behind the port's own messages, and ahead of the next port's.
            let _ = self.sender.send((MidiReceived::Gone, Instant::now()));
        }
    }

    /// Says the chosen port is recording once it is open, and not before; a port whose opening
    /// failed is no longer chosen.
    fn read_connection(&mut self) {
        let Some(connection) = &mut self.connection else {
            return;
        };
        match connection.state() {
            MidiConnectionState::Opening => {}
            MidiConnectionState::Open if self.said_open => {}
            MidiConnectionState::Open => {
                self.said_open = true;
                let name = self.chosen.as_ref().map_or("", |port| port.name.as_str());
                let sentence = speech::recording_midi_from(name);
                self.say(sentence);
            }
            MidiConnectionState::Failed(reason) => {
                self.end_choice();
                self.say(speech::midi_input_failed(&reason));
            }
        }
    }

    fn say(&mut self, sentence: impl Into<String>) {
        let sentence = sentence.into();
        self.message = sentence.clone();
        self.description = Some(sentence.clone());
        self.sentences.push(sentence);
    }

    fn describe(&self, control: &egui::Response) {
        if let Some(description) = &self.description {
            control.ctx.accesskit_node_builder(control.id, |node| {
                node.set_description(description.clone());
            });
        }
    }
}

/// What a reading of the ports found. The chosen port going is said alone, and stays what the
/// control says, so the count it leaves is not said over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    Unchanged,
    Changed,
    ChosenGone,
}

fn parse_message(bytes: &[u8]) -> Option<InputEvent> {
    if bytes.len() < 2 {
        return None;
    }
    let data = |index: usize| bytes.get(index).copied().unwrap_or(0) & 0x7f;
    match bytes[0] & 0xf0 {
        0x80 => Some(InputEvent::NoteOff { pitch: data(1) }),
        0x90 => Some(InputEvent::NoteOn {
            pitch: data(1),
            velocity: data(2),
        }),
        0xa0 => Some(InputEvent::Aftertouch {
            note: Some(data(1)),
            value: data(2),
        }),
        0xb0 => Some(InputEvent::Controller {
            controller: data(1),
            value: data(2),
        }),
        0xd0 => Some(InputEvent::Aftertouch {
            note: None,
            value: data(1),
        }),
        0xe0 => {
            let value = i16::from(data(1)) | (i16::from(data(2)) << 7);
            Some(InputEvent::PitchBend {
                value: value - 8192,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod scripted;

#[cfg(test)]
mod tests;
