//! The desktop's MIDI input ports, through `midir`. Access is always had, so asking does
//! nothing; the ports are read only when asked for, since each reading opens a client of the
//! system's MIDI; and a connection hands every message to its callback on midir's thread.

use midir::{Ignore, MidiInput as OsMidiInput, MidiInputConnection};

use crate::midi_ports::{
    MidiConnection, MidiConnectionState, MidiMessageHandler, MidiPort, MidiPorts, MidiStanding,
};

/// The system's ports. The standing is granted unless the last reading failed.
#[derive(Default)]
pub struct DesktopMidiPorts {
    failure: Option<String>,
}

impl MidiPorts for DesktopMidiPorts {
    fn ask(&mut self) {}

    fn standing(&self) -> MidiStanding {
        self.failure
            .clone()
            .map_or(MidiStanding::Granted, MidiStanding::Failed)
    }

    fn ports(&mut self) -> Vec<MidiPort> {
        match port_list() {
            Ok(ports) => {
                self.failure = None;
                ports
            }
            Err(error) => {
                self.failure = Some(error);
                Vec::new()
            }
        }
    }

    fn list_changed(&mut self) -> bool {
        false
    }

    fn connect(
        &mut self,
        port: &MidiPort,
        on_message: MidiMessageHandler,
    ) -> Box<dyn MidiConnection> {
        Box::new(match open(port, on_message) {
            Ok(connection) => DesktopConnection::Open {
                _connection: connection,
            },
            Err(error) => DesktopConnection::Failed(error),
        })
    }
}

fn port_list() -> Result<Vec<MidiPort>, String> {
    let input = OsMidiInput::new("MIDI Evil input discovery").map_err(|error| error.to_string())?;
    input
        .ports()
        .iter()
        .map(|port| {
            input
                .port_name(port)
                .map(|name| MidiPort {
                    id: port.id(),
                    name,
                })
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// The port of `port`'s identity, wherever it now is in the system's list.
fn open(
    port: &MidiPort,
    mut on_message: MidiMessageHandler,
) -> Result<MidiInputConnection<()>, String> {
    let mut input = OsMidiInput::new("MIDI Evil recording").map_err(|error| error.to_string())?;
    input.ignore(Ignore::None);
    let found = input
        .find_port_by_id(&port.id)
        .ok_or_else(|| crate::speech::MIDI_INPUT_GONE.to_owned())?;
    input
        .connect(
            &found,
            "midi-evil-input",
            move |_timestamp, bytes, _| on_message(bytes),
            (),
        )
        .map_err(|error| error.to_string())
}

/// Opened or not when it is made; dropping an open one closes the port.
enum DesktopConnection {
    Open {
        _connection: MidiInputConnection<()>,
    },
    Failed(String),
}

impl MidiConnection for DesktopConnection {
    fn state(&mut self) -> MidiConnectionState {
        match self {
            Self::Open { .. } => MidiConnectionState::Open,
            Self::Failed(error) => MidiConnectionState::Failed(error.clone()),
        }
    }
}
