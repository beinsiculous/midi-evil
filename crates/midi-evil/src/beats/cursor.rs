//! The pads' cursor: the keys the four by four takes as one stop, and where each move goes. The
//! first pad is at the bottom left, as the letters that play the pads lie on a keyboard, and
//! numbers go up along a row and then to the row above.

use eframe::egui;
use evil_beats::PAD_COUNT;

use crate::key_help::ChordModifier;

const COLUMNS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadCommand {
    Left,
    Right,
    Up,
    Down,
    RowStart,
    RowEnd,
    Play,
}

/// Where a move that went nowhere was stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEdge {
    RowStart,
    RowEnd,
    Top,
    Bottom,
}

impl PadCommand {
    pub const ALL: [Self; 7] = [
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Down,
        Self::RowStart,
        Self::RowEnd,
        Self::Play,
    ];

    pub fn key(self) -> egui::Key {
        match self {
            Self::Left => egui::Key::ArrowLeft,
            Self::Right => egui::Key::ArrowRight,
            Self::Up => egui::Key::ArrowUp,
            Self::Down => egui::Key::ArrowDown,
            Self::RowStart => egui::Key::Home,
            Self::RowEnd => egui::Key::End,
            Self::Play => egui::Key::Enter,
        }
    }

    /// The command a key pressed with no modifier is, if any.
    pub fn from_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Self> {
        if ChordModifier::of_editor_press(modifiers) != Some(ChordModifier::None) {
            return None;
        }
        Self::ALL.into_iter().find(|command| command.key() == key)
    }

    /// Whether the repeats of a held key are each the command again. Enter's are not: what repeats
    /// a held pad is the auto beat, in the song's time.
    pub fn repeats_when_held(self) -> bool {
        self != Self::Play
    }
}

/// The pad a command goes to from `slot`, or the edge that stopped it.
pub fn moved(slot: usize, command: PadCommand) -> Result<usize, PadEdge> {
    let column = slot % COLUMNS;
    let row_start = slot - column;
    let row_end = row_start + COLUMNS - 1;
    match command {
        PadCommand::Left | PadCommand::RowStart if column == 0 => Err(PadEdge::RowStart),
        PadCommand::Right | PadCommand::RowEnd if slot == row_end => Err(PadEdge::RowEnd),
        PadCommand::Up if slot + COLUMNS >= PAD_COUNT => Err(PadEdge::Top),
        PadCommand::Down if slot < COLUMNS => Err(PadEdge::Bottom),
        PadCommand::Left => Ok(slot - 1),
        PadCommand::Right => Ok(slot + 1),
        PadCommand::Up => Ok(slot + COLUMNS),
        PadCommand::Down => Ok(slot - COLUMNS),
        PadCommand::RowStart => Ok(row_start),
        PadCommand::RowEnd => Ok(row_end),
        PadCommand::Play => Ok(slot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_walk_the_four_by_four_and_stop_at_its_edges() {
        use PadCommand::{Down, Left, Right, RowEnd, RowStart, Up};
        for (slot, command, expected) in [
            (4, Right, Ok(5)),
            (5, Left, Ok(4)),
            (4, Up, Ok(8)),
            (4, Down, Ok(0)),
            (5, RowStart, Ok(4)),
            (5, RowEnd, Ok(7)),
            (4, Left, Err(PadEdge::RowStart)),
            (4, RowStart, Err(PadEdge::RowStart)),
            (7, Right, Err(PadEdge::RowEnd)),
            (7, RowEnd, Err(PadEdge::RowEnd)),
            (12, Up, Err(PadEdge::Top)),
            (3, Down, Err(PadEdge::Bottom)),
        ] {
            assert_eq!(moved(slot, command), expected, "{command:?} from {slot}");
        }
    }

    #[test]
    fn every_pad_is_reached_from_the_first() {
        let mut reached = vec![0];
        let mut next = 0;
        while let Some(&slot) = reached.get(next) {
            for command in [PadCommand::Right, PadCommand::Up] {
                if let Ok(slot) = moved(slot, command)
                    && !reached.contains(&slot)
                {
                    // A move off the pads would otherwise be followed without end.
                    assert!(slot < PAD_COUNT, "{command:?} leaves the pads for {slot}");
                    reached.push(slot);
                }
            }
            next += 1;
        }
        reached.sort_unstable();
        assert_eq!(reached, (0..PAD_COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn only_a_plain_key_is_the_pads() {
        for command in PadCommand::ALL {
            assert_eq!(
                PadCommand::from_key(command.key(), egui::Modifiers::NONE),
                Some(command)
            );
            for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::COMMAND] {
                assert_eq!(PadCommand::from_key(command.key(), modifiers), None);
            }
        }
        assert_eq!(
            PadCommand::from_key(egui::Key::Space, egui::Modifiers::NONE),
            None,
            "Space is the transport's"
        );
    }
}
