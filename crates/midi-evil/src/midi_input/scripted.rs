//! MIDI ports a test plays the system's part for: it says where access stands, which ports there
//! are and how each opening is answered, sends from a port, and reads back every ask and every
//! connection's listener.

use std::{cell::RefCell, rc::Rc};

use crate::midi_ports::{
    MidiConnection, MidiConnectionState, MidiMessageHandler, MidiPort, MidiPorts, MidiStanding,
};

struct Opening {
    port: String,
    state: MidiConnectionState,
    /// Set while the connection lives and its port is open: what its messages are handed to.
    handler: Option<MidiMessageHandler>,
    waiting_handler: Option<MidiMessageHandler>,
    alive: bool,
}

struct Script {
    standing: MidiStanding,
    /// What an ask turns the standing into; nothing, as on the desktop, when `None`.
    answer_to_an_ask: Option<MidiStanding>,
    /// Why every reading of the ports fails, while one does, as a desktop's does.
    reading_fault: Option<String>,
    ports: Vec<MidiPort>,
    list_changed: bool,
    asks: usize,
    /// How the next opening is answered.
    next_opening: MidiConnectionState,
    openings: Vec<Opening>,
}

#[derive(Clone)]
pub(crate) struct ScriptedMidi(Rc<RefCell<Script>>);

pub(crate) fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

impl ScriptedMidi {
    /// Access as it stands before anyone asks, answered with `answer_to_an_ask` when someone
    /// does; every opening opens at once until a test says otherwise.
    pub(crate) fn new(standing: MidiStanding, answer_to_an_ask: MidiStanding) -> Self {
        Self(Rc::new(RefCell::new(Script {
            standing,
            answer_to_an_ask: Some(answer_to_an_ask),
            reading_fault: None,
            ports: Vec::new(),
            list_changed: false,
            asks: 0,
            next_opening: MidiConnectionState::Open,
            openings: Vec::new(),
        })))
    }

    pub(crate) fn set_standing(&self, standing: MidiStanding) {
        self.0.borrow_mut().standing = standing;
    }

    pub(crate) fn answer_asks_with(&self, standing: MidiStanding) {
        self.0.borrow_mut().answer_to_an_ask = Some(standing);
    }

    /// An ask changes nothing from now on, as the desktop's does.
    pub(crate) fn asks_change_nothing(&self) {
        self.0.borrow_mut().answer_to_an_ask = None;
    }

    /// Every reading of the ports fails with `fault` from now on, or, with `None`, succeeds
    /// again and grants access, as a desktop's does once the fault has gone.
    pub(crate) fn fail_readings_with(&self, fault: Option<&str>) {
        self.0.borrow_mut().reading_fault = fault.map(str::to_owned);
    }

    /// The ports there are now, and the system saying so.
    pub(crate) fn set_ports(&self, ports: Vec<MidiPort>) {
        let mut script = self.0.borrow_mut();
        script.ports = ports;
        script.list_changed = true;
    }

    pub(crate) fn asks(&self) -> usize {
        self.0.borrow().asks
    }

    pub(crate) fn answer_openings_with(&self, state: MidiConnectionState) {
        self.0.borrow_mut().next_opening = state;
    }

    /// How many openings have been asked for, of any port.
    pub(crate) fn openings(&self) -> usize {
        self.0.borrow().openings.len()
    }

    /// Answers opening `index` now; a connection already dropped hears nothing of it.
    pub(crate) fn answer_opening(&self, index: usize, state: MidiConnectionState) {
        self.0.borrow_mut().openings[index].state = state;
    }

    /// How many live connections of `port` have a listener.
    pub(crate) fn listeners(&self, port: &str) -> usize {
        self.0
            .borrow()
            .openings
            .iter()
            .filter(|opening| opening.port == port && opening.handler.is_some())
            .count()
    }

    /// Sends `bytes` from `port` to every listener it has.
    pub(crate) fn send(&self, port: &str, bytes: &[u8]) {
        self.send_at(port, bytes, web_time::Instant::now());
    }

    pub(crate) fn send_at(&self, port: &str, bytes: &[u8], received_at: web_time::Instant) {
        for opening in &mut self.0.borrow_mut().openings {
            if opening.port == port
                && let Some(handler) = &mut opening.handler
            {
                handler(bytes, received_at);
            }
        }
    }
}

impl MidiPorts for ScriptedMidi {
    fn ask(&mut self) {
        let mut script = self.0.borrow_mut();
        script.asks += 1;
        if let Some(answer) = script.answer_to_an_ask.clone() {
            script.standing = answer;
        }
    }

    fn standing(&self) -> MidiStanding {
        self.0.borrow().standing.clone()
    }

    fn ports(&mut self) -> Vec<MidiPort> {
        let mut script = self.0.borrow_mut();
        if let Some(fault) = script.reading_fault.clone() {
            script.standing = MidiStanding::Failed(fault);
        } else if matches!(script.standing, MidiStanding::Failed(_)) {
            script.standing = MidiStanding::Granted;
        }
        if script.standing == MidiStanding::Granted {
            script.ports.clone()
        } else {
            Vec::new()
        }
    }

    fn list_changed(&mut self) -> bool {
        std::mem::take(&mut self.0.borrow_mut().list_changed)
    }

    fn connect(
        &mut self,
        port: &MidiPort,
        on_message: MidiMessageHandler,
    ) -> Box<dyn MidiConnection> {
        let mut script = self.0.borrow_mut();
        let state = script.next_opening.clone();
        script.openings.push(Opening {
            port: port.id.clone(),
            state,
            handler: None,
            waiting_handler: Some(on_message),
            alive: true,
        });
        Box::new(ScriptedConnection {
            script: Rc::clone(&self.0),
            index: script.openings.len() - 1,
        })
    }
}

struct ScriptedConnection {
    script: Rc<RefCell<Script>>,
    index: usize,
}

impl MidiConnection for ScriptedConnection {
    fn state(&mut self) -> MidiConnectionState {
        let mut script = self.script.borrow_mut();
        let opening = &mut script.openings[self.index];
        if opening.alive && opening.state == MidiConnectionState::Open && opening.handler.is_none()
        {
            opening.handler = opening.waiting_handler.take();
        }
        opening.state.clone()
    }
}

impl Drop for ScriptedConnection {
    fn drop(&mut self) {
        let mut script = self.script.borrow_mut();
        let opening = &mut script.openings[self.index];
        opening.alive = false;
        opening.handler = None;
        opening.waiting_handler = None;
    }
}
