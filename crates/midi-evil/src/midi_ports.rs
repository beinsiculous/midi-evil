//! The MIDI input ports. The application is handed them where it is made, as it is handed its
//! dialogs and what plays a preview: the desktop's are the system's, through midir; a browser's
//! are the page's, through its own MIDI access; and the library names neither.
//!
//! Three acts and a standing. Asking is the only act that may put a prompt in front of a person,
//! so nothing but a person's own Refresh asks. Reading the ports reads whatever access there
//! already is. Connecting opens one port, by its identity, for a callback.

/// Where access to MIDI stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiStanding {
    /// There is no MIDI here to ask for.
    Unsupported,
    /// Nobody has asked yet.
    NotAsked,
    /// Asked, and not yet answered.
    Asking,
    /// Asked, and refused.
    Refused,
    /// The ports can be read.
    Granted,
    /// The ports could not be read, for this reason.
    Failed(String),
}

/// One input port: what it is called, and what tells it from every other port, a port of the
/// same name among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPort {
    pub id: String,
    pub name: String,
}

/// Where one connection stands. A browser opens a port later than it is asked to, and a port
/// whose device has gone stays opening until it comes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiConnectionState {
    Opening,
    /// The port's messages reach the callback.
    Open,
    Failed(String),
}

/// Receives one MIDI message and its time on the recording clock’s monotonic timeline.
pub type MidiMessageHandler = Box<dyn FnMut(&[u8], web_time::Instant) + Send>;

pub trait MidiPorts {
    /// Asks for access to MIDI. A browser may ask the person; where access is already had, or
    /// is being asked for, or cannot be had, nothing is asked.
    fn ask(&mut self);

    /// Where access stands now.
    fn standing(&self) -> MidiStanding;

    /// The input ports there are, read from the access there already is; never asks. Where
    /// they cannot be read, the standing says why.
    fn ports(&mut self) -> Vec<MidiPort>;

    /// Whether the ports may have changed since this was last asked, by what the system said;
    /// a side that is never told says no, and its ports are read when Refresh is pressed.
    fn list_changed(&mut self) -> bool;

    /// Opens `port` for `on_message`. Dropping the connection ends it: nothing it was handed is
    /// called after.
    fn connect(
        &mut self,
        port: &MidiPort,
        on_message: MidiMessageHandler,
    ) -> Box<dyn MidiConnection>;
}

pub trait MidiConnection {
    /// Where the connection stands, read again on every wake.
    fn state(&mut self) -> MidiConnectionState;
}
