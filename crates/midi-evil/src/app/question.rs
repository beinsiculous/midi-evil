//! The application's own yes-or-no question, where the platform keeps its files elsewhere: one
//! window, as the About window is, named, with Yes and No, and said through the announcer when it
//! opens. While it is open it is the whole application: no command runs, its keys alone are the
//! application's — Tab and Shift+Tab between the two buttons, which the question moves itself so
//! that egui's walk never reaches a window behind it, Enter and Space on the focused one, Escape for
//! No — egui's modal layer keeps the pointer from everything behind it, and the application's
//! windows are drawn disabled.
//!
//! Focus opens on No for every question, since No keeps the work and keeps it unsaved, and goes
//! back to No whenever neither button has it. When the question closes focus returns to what had
//! it, or to the view's main surface when that was a menu since closed.
//!
//! The desktop never opens it: its questions are `Dialogs::confirm`.

use super::*;
use crate::speech::files as said;

/// Which question is asked, which says what its answer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asking {
    /// Before a new project replaces unsaved work.
    DiscardForNew,
    /// Before a picked file is read over unsaved work.
    DiscardForOpen,
    /// After a picked file was read, when the work is no longer what the first answer was about.
    DiscardForOpenAgain,
    /// Before a save writes over a kept file someone else has been at.
    ReplaceChangedFile,
    /// After a download, whether it was kept.
    WasTheDownloadKept,
    /// Before a recovered draft replaces unsaved work.
    DiscardForDraft,
    /// Before a command loses an unsaved synth patch or drum bank.
    LoseADraft,
    /// After a file was read for a bank, a pad or a synth draft edited since.
    ReplaceWhatChanged,
    /// Before a bank or a patch is saved over the sound of other tracks.
    ReplaceTheSoundOfOthers,
    /// After a section was resampled into an oscillator changed since.
    ReplaceOscillatorA,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reply {
    Yes,
    No,
}

/// The question that is open.
pub(super) struct Question {
    pub(super) asking: Asking,
    title: &'static str,
    sentence: String,
    /// What had focus when it opened, to be given it back.
    focus_before: Option<egui::Id>,
    /// Its Yes and No, once drawn.
    buttons: Option<(egui::Id, egui::Id)>,
}

/// The layer the question is drawn on: the foreground, where a menu is drawn too, though the
/// question is never a menu.
pub(crate) fn question_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, window_id())
}

fn window_id() -> egui::Id {
    egui::Id::unique("question")
}

impl StudioApp {
    /// Whether the application's question is open, which makes it the whole application.
    pub(super) fn question_is_open(&self) -> bool {
        self.question.is_some()
    }

    /// Whether the question that is open keeps every command and every key but its own from the
    /// application: always, but for the gate's negative control.
    pub(super) fn question_holds_the_application(&self) -> bool {
        self.question_is_open()
            && !self.files_broken(super::files_elsewhere::Broken::QuestionLetsCommandsThrough)
    }

    /// Opens a question, says it, and puts focus on No. At most one is ever open: the file
    /// commands ask nothing while one is.
    pub(super) fn ask(&mut self, asking: Asking, title: &'static str, sentence: String) {
        debug_assert!(
            self.question.is_none(),
            "a question is never asked over a question"
        );
        let context = self.context().clone();
        let focused = context.memory(|memory| memory.focused());
        // A question opened by another's answer gives focus back where the first would have:
        // what has it now is the first's button, which is gone.
        let focus_before = self.focus_after_question.take().unwrap_or(focused);
        // Nothing behind the question keeps the keys of the frame it opens in, and a Tab earlier in
        // that frame walks nowhere: No takes focus once it is drawn.
        context.memory_mut(|memory| {
            if let Some(focused) = focused {
                memory.surrender_focus(focused);
            }
            memory.move_focus(egui::FocusDirection::None);
        });
        self.report(said::question_opened(title, &sentence));
        self.question = Some(Question {
            asking,
            title,
            sentence,
            focus_before,
            buttons: None,
        });
        self.request_frame();
    }

    /// The question's keys, while it is open: Escape answers No; Tab and Shift+Tab move between
    /// the two buttons, here, and egui's own walk is called off, so it never reaches a window
    /// behind the question; Enter and Space reach the focused button, which egui presses. Returns,
    /// for each of `events`, whether it is to be taken from the frame: every key but the
    /// question's own, so nothing behind the question hears it, and every key at all once Escape
    /// has answered, so nothing of the frame reaches what is behind the question once it closes.
    pub(super) fn question_keys(
        &mut self,
        context: &egui::Context,
        events: &[egui::Event],
    ) -> Vec<bool> {
        let mut escape = false;
        let mut tabs = 0;
        for event in events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                match key {
                    egui::Key::Escape => escape = true,
                    egui::Key::Tab if modifiers.is_none() || modifiers.shift_only() => tabs += 1,
                    _ => {}
                }
            }
        }
        if tabs > 0 {
            self.move_between_the_buttons(context, tabs);
        }
        if escape {
            context.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            self.answer_question(Reply::No);
            return vec![true; events.len()];
        }
        events
            .iter()
            .map(|event| !is_the_questions_key(event))
            .collect()
    }

    /// Tab and Shift+Tab, `tabs` times: with two buttons, each goes to the other one either way.
    /// Before the buttons are drawn No takes focus as they are, and a Tab moves nothing.
    fn move_between_the_buttons(&self, context: &egui::Context, tabs: usize) {
        let Some((yes, no)) = self.question.as_ref().and_then(|question| question.buttons) else {
            context.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            return;
        };
        let on_yes = context.memory(|memory| memory.has_focus(yes));
        let target = if on_yes == tabs.is_multiple_of(2) {
            yes
        } else {
            no
        };
        context.memory_mut(|memory| {
            memory.request_focus(target);
            memory.move_focus(egui::FocusDirection::None);
        });
    }

    /// Draws the question when one is open, and acts on the answer given in this frame: says
    /// whether one was drawn.
    pub(super) fn question_window(&mut self, context: &egui::Context) -> bool {
        let Some(question) = &self.question else {
            return false;
        };
        let title = question.title;
        let sentence = question.sentence.clone();
        let opening = question.buttons.is_none();
        let takes_focus = !self.files_broken(super::files_elsewhere::Broken::QuestionTakesNoFocus);
        let modal = egui::Modal::new(window_id()).show(context, |ui| {
            const WIDTH: f32 = 420.0;
            const FRAME: f32 = 40.0;
            ui.set_max_width(WIDTH.min(ui.ctx().content_rect().width() - FRAME));
            crate::layout::window_body(ui, "question", |ui| {
                ui.label(
                    RichText::new(title)
                        .size(theme::TITLE)
                        .strong()
                        .color(theme::IVORY),
                );
                ui.add_space(6.0);
                ui.label(sentence.as_str());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let yes = ui.button("Yes");
                    let no = ui.button("No");
                    // In the frame it opens, a walk egui began before the question can still hand
                    // focus on to the first button drawn: No takes it then whoever has it.
                    if (opening || !(yes.has_focus() || no.has_focus())) && takes_focus {
                        no.request_focus();
                    }
                    let reply = if yes.clicked() {
                        Some(Reply::Yes)
                    } else if no.clicked() {
                        Some(Reply::No)
                    } else {
                        None
                    };
                    (reply, (yes.id, no.id))
                })
                .inner
            })
        });
        let (reply, buttons) = modal.inner;
        if let Some(question) = &mut self.question {
            question.buttons = Some(buttons);
        }
        context.accesskit_node_builder(modal.response.id, |node| {
            node.set_role(egui::accesskit::Role::AlertDialog);
            node.set_label(title);
            node.set_description(sentence.clone());
        });
        if let Some(reply) = reply {
            self.answer_question(reply);
        }
        true
    }

    /// Closes the question, gives focus back, and does what the answer means.
    pub(super) fn answer_question(&mut self, reply: Reply) {
        let Some(question) = self.question.take() else {
            return;
        };
        // egui keeps the modal layer of the frame the question was last drawn in for one frame
        // more, and a widget below it gives up focus then: focus is given back in the first frame
        // the question is not drawn, after everything behind it is.
        self.focus_after_question = Some(question.focus_before);
        self.request_frame();
        match question.asking {
            Asking::DiscardForNew => self.new_project_answered(reply),
            Asking::DiscardForOpen => self.open_answered_before_reading(reply),
            Asking::DiscardForOpenAgain => self.open_answered_after_reading(reply),
            Asking::ReplaceChangedFile => self.replace_answered(reply),
            Asking::WasTheDownloadKept => self.kept_answered(reply),
            Asking::DiscardForDraft => self.draft_answered(reply),
            Asking::LoseADraft => self.draft_loss_answered(reply),
            Asking::ReplaceWhatChanged => self.replace_what_changed_answered(reply),
            Asking::ReplaceTheSoundOfOthers => self.sound_of_others_answered(reply),
            Asking::ReplaceOscillatorA => self.replace_oscillator_a_answered(reply),
        }
    }

    /// Focus given back in the first frame no question was drawn in, once every window of the
    /// frame has been: a window drawn after the question's, whose own button asked it, would
    /// otherwise not yet be among this pass's widgets, and its button taken for gone. A question
    /// opened since by a window drawn after it keeps the focus for its own answer.
    pub(super) fn give_focus_back_after_the_question(&mut self, question_drawn: bool) {
        if !question_drawn
            && self.question.is_none()
            && let Some(before) = self.focus_after_question.take()
        {
            self.return_focus(before);
        }
    }

    /// Focus back where it was, or on the view's main surface when that is gone. Asked once
    /// everything behind the question has been drawn, so what this pass has not drawn is gone: a
    /// widget of the last pass alone may be one the answer removed.
    fn return_focus(&mut self, before: Option<egui::Id>) {
        let context = self.context().clone();
        let still_drawn = |widget: egui::Id| {
            context.viewport(|viewport| viewport.this_pass.widgets.get(widget).is_some())
        };
        let main_surface = match self.view() {
            View::Song => self.song.widget_id,
            View::Pads => self.beats.widget_id,
            _ => self.roll.widget_id,
        };
        let target = before
            .filter(|widget| still_drawn(*widget))
            .or(main_surface);
        if let Some(widget) = target {
            context.memory_mut(|memory| memory.request_focus(widget));
        }
    }
}

/// The keys a question keeps for its buttons: Tab and Shift+Tab, Enter and Space, unmodified
/// but for Shift+Tab's Shift. Every other event of the input but the pointer's is behind it.
fn is_the_questions_key(event: &egui::Event) -> bool {
    match event {
        egui::Event::Key { key, modifiers, .. } => match key {
            egui::Key::Tab => modifiers.is_none() || modifiers.shift_only(),
            egui::Key::Enter | egui::Key::Space => modifiers.is_none(),
            _ => false,
        },
        egui::Event::Text(_)
        | egui::Event::Copy
        | egui::Event::Cut
        | egui::Event::Paste(_)
        | egui::Event::Ime(_) => false,
        _ => true,
    }
}
