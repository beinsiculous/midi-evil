//! How often a bank and each of its pads were edited, so that what was read or written meanwhile
//! can tell whether it still finds what it was begun with.

use evil_beats::PAD_COUNT;

/// A bank as it was at one moment: which one, and how many edits it had had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankState {
    pub bank: u64,
    pub edits: u64,
}

/// The edits of the bank in hand. A count only goes up: an edit undone is another edit.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edits {
    /// Which bank it is: no two of a visit have one number.
    bank: u64,
    all: u64,
    pads: [u64; PAD_COUNT],
    /// The count as it was last saved, opened or let go.
    kept: u64,
}

impl Edits {
    pub fn of_bank(bank: u64) -> Self {
        Self {
            bank,
            all: 0,
            pads: [0; PAD_COUNT],
            kept: 0,
        }
    }

    pub fn state(&self) -> BankState {
        BankState {
            bank: self.bank,
            edits: self.all,
        }
    }

    pub fn of_the_pad(&self, slot: usize) -> u64 {
        self.pads[slot]
    }

    /// Its name, its gain or a bus was changed.
    pub fn bank_edited(&mut self) {
        self.all += 1;
    }

    pub fn pad_edited(&mut self, slot: usize) {
        self.pads[slot] += 1;
        self.all += 1;
    }

    pub fn unsaved(&self) -> bool {
        self.all != self.kept
    }

    /// Nothing done so far is to be saved.
    pub fn keep_all(&mut self) {
        self.kept = self.all;
    }

    /// The bank was written as it was at `written`: unsaved still, if it was edited since.
    pub fn written(&mut self, written: BankState) {
        if written.bank == self.bank {
            self.kept = written.edits;
        }
    }
}
