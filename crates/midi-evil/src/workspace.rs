#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Song,
    Notes,
    Mixer,
    Synth,
    Keyboard,
    Pads,
}

impl View {
    /// The view's one name, as it is said. On its tab it is in capitals.
    pub fn name(self) -> &'static str {
        match self {
            Self::Song => "Song",
            Self::Notes => "Piano roll",
            Self::Mixer => "Mixer",
            Self::Synth => "Synth",
            Self::Keyboard => "Keyboard",
            Self::Pads => "Pads",
        }
    }

    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Song, "SONG"),
        (Self::Notes, "PIANO ROLL"),
        (Self::Mixer, "MIXER"),
        (Self::Synth, "SYNTH"),
        (Self::Keyboard, "KEYBOARD"),
        (Self::Pads, "PADS"),
    ];
}
