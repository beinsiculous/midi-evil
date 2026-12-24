//! The chords a page hands to the application rather than to the browser, from the tables above
//! it: every chord the application takes, and, while a field is edited, the field's own on the
//! visitor's system.

use eframe::egui;

use super::{ChordModifier, Surface};
use crate::keyboard;
use crate::piano_roll::edits::RollCommand;
use crate::platform::Platform;

/// What has focus, as far as the page's keys depend on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A text being edited, or one that can only be read and selected.
    Text,
    Roll,
    Elsewhere,
}

/// The modifiers a chord is pressed with, exactly: a page's key is held by the table only when
/// these are the ones down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    alt: bool,
    shift: bool,
    command: bool,
}

impl Held {
    const COMMAND: Self = Self {
        alt: false,
        shift: false,
        command: true,
    };
    const ALT: Self = Self {
        alt: true,
        shift: false,
        command: false,
    };

    fn of(modifier: ChordModifier) -> Self {
        let (alt, shift, command) = match modifier {
            ChordModifier::None => (false, false, false),
            ChordModifier::Shift => (false, true, false),
            ChordModifier::Command => (false, false, true),
            ChordModifier::CommandShift => (false, true, true),
            ChordModifier::Alt => (true, false, false),
        };
        Self {
            alt,
            shift,
            command,
        }
    }

    fn with_shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }
}

/// The chords a text field takes for itself while it is being edited, on the visitor's system as
/// egui's text editor reads it: select-all, copy, cut, paste, undo and redo with the command key;
/// a word moved over or deleted with Control, or with Option on a Mac; a line's start and end
/// with Command on a Mac; and each of the movements extending a selection with Shift. In the
/// browser these stay the application's while a field is edited, because the input eframe keeps
/// holds none of the field's text for the browser to do them on.
fn text_entry_chords(system: egui::os::OperatingSystem) -> Vec<(Held, egui::Key)> {
    use egui::Key;
    let mac = system == egui::os::OperatingSystem::Mac;
    let word = if mac { Held::ALT } else { Held::COMMAND };
    let mut chords: Vec<(Held, Key)> = [Key::A, Key::C, Key::X, Key::V, Key::Z, Key::Y]
        .into_iter()
        .map(|key| (Held::COMMAND, key))
        .collect();
    chords.push((Held::COMMAND.with_shift(), Key::Z));
    let by_word = [Key::ArrowLeft, Key::ArrowRight, Key::Backspace, Key::Delete];
    let by_line = [Key::Home, Key::End, Key::ArrowUp, Key::ArrowDown];
    let mut moves: Vec<(Held, Key)> = by_word.into_iter().map(|key| (word, key)).collect();
    moves.extend(by_line.into_iter().map(|key| (Held::COMMAND, key)));
    if mac {
        moves.extend(by_word.into_iter().map(|key| (Held::COMMAND, key)));
    }
    for (held, key) in moves {
        chords.push((held, key));
        chords.push((held.with_shift(), key));
    }
    chords
}

/// Every chord the application takes on this platform, for a page that must hand every other
/// chord back to the browser: the application's own, the arranger's and the roll's, and, while a
/// text field is being edited, the field's. A roll chord a browser may give a meaning of its own
/// anywhere else on the page is the application's only while the roll has focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyTable {
    chords: Vec<(Held, egui::Key)>,
}

impl KeyTable {
    pub fn of(platform: Platform, focus: Focus, system: egui::os::OperatingSystem) -> Self {
        let left_to_the_browser: Vec<_> = RollCommand::ALL
            .into_iter()
            .filter(|command| command.held_only_while_focused() && focus != Focus::Roll)
            .map(RollCommand::chord)
            .collect();
        let mut chords: Vec<_> = Surface::shown_on(platform)
            .flat_map(|surface| surface.notes_on(platform))
            .filter(|note| !left_to_the_browser.contains(&(note.modifier, note.key)))
            .map(|note| (Held::of(note.modifier), note.key))
            .collect();
        let editing_text = focus == Focus::Text;
        if editing_text {
            chords.extend(text_entry_chords(system));
        }
        Self { chords }
    }

    /// The same with the letters a keyboard plays, for as long as one is shown and they are its.
    pub fn with_the_letters(mut self, platform: Platform) -> Self {
        let plain = Held::of(ChordModifier::None);
        self.chords
            .extend(keyboard::playing_keys(platform).map(|key| (plain, key)));
        self
    }

    /// The keys of the application's question, which are all it takes while one is open: Tab and
    /// Shift+Tab between its buttons, Enter and Space on the focused one, and Escape for No.
    pub fn question() -> Self {
        use egui::Key;
        let plain = Held::of(ChordModifier::None);
        let mut chords: Vec<_> = [Key::Tab, Key::Enter, Key::Space, Key::Escape]
            .into_iter()
            .map(|key| (plain, key))
            .collect();
        chords.push((Held::of(ChordModifier::Shift), Key::Tab));
        Self { chords }
    }

    /// Whether a key pressed with exactly these modifiers is one of the application's chords.
    /// `command` is the command key as the page reads it; Control or the logo key held without
    /// counting as it is a modifier no chord here holds.
    pub fn holds(&self, key: egui::Key, modifiers: egui::Modifiers) -> bool {
        if (modifiers.ctrl || modifiers.mac_cmd) && !modifiers.command {
            return false;
        }
        let held = Held {
            alt: modifiers.alt,
            shift: modifiers.shift,
            command: modifiers.command,
        };
        self.chords.contains(&(held, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_all_is_the_applications_only_where_something_answers_it() {
        use egui::os::OperatingSystem::Nix;
        let control_a = |focus| {
            KeyTable::of(Platform::Browser, focus, Nix)
                .holds(egui::Key::A, egui::Modifiers::COMMAND)
        };
        assert!(control_a(Focus::Roll), "the roll selects every note");
        assert!(control_a(Focus::Text), "a field selects its text");
        assert!(
            !control_a(Focus::Elsewhere),
            "on a button nothing would answer, so the chord stays the browser's"
        );
        let extends = |focus| {
            KeyTable::of(Platform::Browser, focus, Nix).holds(
                egui::Key::ArrowRight,
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            )
        };
        assert!(
            extends(Focus::Roll) && !extends(Focus::Elsewhere),
            "outside the roll a browser may extend a text selection with it"
        );
        let nudges = |focus| {
            KeyTable::of(Platform::Browser, focus, Nix)
                .holds(egui::Key::ArrowRight, egui::Modifiers::COMMAND)
        };
        assert!(
            nudges(Focus::Roll) && nudges(Focus::Elsewhere),
            "the roll's other chords are held wherever they were"
        );
    }

    #[test]
    fn a_field_being_edited_keeps_its_systems_word_and_line_chords() {
        use egui::Key;
        use egui::os::OperatingSystem::{Mac, Nix};
        let held = |alt: bool, shift: bool, command: bool, logo: bool| egui::Modifiers {
            alt,
            shift,
            ctrl: command && !logo,
            mac_cmd: logo,
            command,
        };
        let mac = KeyTable::of(Platform::Browser, Focus::Text, Mac);
        assert!(
            mac.holds(Key::A, held(false, false, true, true)),
            "Command+A"
        );
        assert!(
            mac.holds(Key::Z, held(false, false, true, true)),
            "Command+Z"
        );
        assert!(
            mac.holds(Key::ArrowLeft, held(true, false, false, false)),
            "Option+Left"
        );
        assert!(
            mac.holds(Key::ArrowRight, held(true, true, false, false)),
            "Option+Shift+Right"
        );
        assert!(
            mac.holds(Key::Backspace, held(true, false, false, false)),
            "Option+Backspace"
        );
        assert!(
            mac.holds(Key::ArrowLeft, held(false, true, true, true)),
            "Command+Shift+Left"
        );
        let linux = KeyTable::of(Platform::Browser, Focus::Text, Nix);
        assert!(
            linux.holds(Key::ArrowLeft, held(false, false, true, false)),
            "Control+Left"
        );
        assert!(
            linux.holds(Key::Backspace, held(false, false, true, false)),
            "Control+Backspace"
        );
        assert!(
            !linux.holds(Key::ArrowLeft, held(true, false, false, false)),
            "Alt+Left is Back"
        );
        assert!(
            !linux.holds(Key::W, held(false, false, true, false)),
            "Control+W is the browser's"
        );
        let outside = KeyTable::of(Platform::Browser, Focus::Elsewhere, Nix);
        assert!(
            !outside.holds(Key::Space, held(false, false, false, true)),
            "logo+Space"
        );
        assert!(
            !outside.holds(Key::A, held(false, false, true, false)),
            "Control+A outside a field"
        );
    }
}
