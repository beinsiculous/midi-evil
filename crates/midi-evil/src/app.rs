use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, TextureHandle};

mod bars;
#[cfg(test)]
mod bars_tests;
mod chrome;
#[cfg(test)]
mod command_catalogue_tests;
#[cfg(test)]
mod command_outcome_tests;
#[cfg(test)]
mod dialog_tests;
mod draft_loss;
mod drafts;
mod files;
mod files_elsewhere;
#[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
mod harness;
#[cfg(feature = "gate")]
pub use files_elsewhere::Broken as FilesBroken;
#[cfg(test)]
mod files_elsewhere_tests;
#[cfg(test)]
mod files_made_elsewhere_tests;
#[cfg(test)]
mod fixture_tests;
mod front_end;
#[cfg(test)]
mod front_end_browser_tests;
#[cfg(test)]
mod front_end_tests;
#[cfg(feature = "gate")]
mod gate;
#[cfg(test)]
mod hardware_tests;
#[cfg(test)]
mod key_dispatch_tests;
#[cfg(test)]
mod keyboard_model_tests;
mod keyboard_page;
mod keys;
#[cfg(test)]
mod lane_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod load_files_elsewhere_tests;
#[cfg(test)]
mod midi_input_tests;
#[cfg(test)]
mod mixer_tests;
mod notes_view;
#[cfg(test)]
mod one_action_tests;
#[cfg(test)]
mod pads_files_tests;
#[cfg(test)]
mod pads_sound_tests;
#[cfg(test)]
mod pads_tests;
mod patch_files;
#[cfg(test)]
mod patch_files_tests;
mod patch_toolbar;
mod question;
#[cfg(test)]
mod recover_elsewhere_tests;
#[cfg(test)]
mod zips_made_elsewhere_tests;
pub(crate) use question::question_layer;
#[cfg(test)]
mod rebuilt_views_tests;
mod recording;
#[cfg(test)]
mod render_elsewhere_tests;
mod resampling;
#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod song_tests;
mod song_view;
mod sound_library;
mod sounds;
#[cfg(test)]
mod surface_names_tests;
#[cfg(test)]
mod synth_tests;
#[cfg(test)]
mod test_harness;
#[cfg(test)]
mod touch_tests;
mod track_rack;
mod tracks;
mod transport_readout;
mod undo;
mod view_selection;

use crate::{
    mixer::{self, MixerState},
    theme,
    workspace::View,
};
use evil_project::{Instrument, InstrumentSource, Project, Track};
use evil_render::{InstrumentSources, MemorySources, SourceKind, is_built_in};

use crate::announcer::Announcer;
use crate::art;
use crate::automation::{self, AutomationState};
use crate::dialogs::Dialogs;
use crate::history::{EditorHistory, Snapshot};
use crate::instance::SingleInstance;
use crate::instruments::{portable_file_reference, rebase_project_sources};
use crate::launch::LaunchOptions;
use crate::midi_ports::MidiPorts;
use crate::patch_lab::{self, PatchLab};
use crate::piano_roll::{self, RollState};
use crate::preview_output::{PlayingPreview, PreviewOutput, PreviewStart};
use crate::regions::{self, Region};
use crate::render_elsewhere::RenderElsewhere;
#[cfg(not(target_arch = "wasm32"))]
use crate::render_job::WavExportQueue;
use crate::render_job::{RenderJob, RenderOwner, RenderSuccess, WorkerPlace};
use crate::transport::Transport;
use resampling::ResampleFor;

pub struct StudioApp {
    #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
    chat: harness::Panel,
    project: Project,
    project_path: Option<PathBuf>,
    source_midi: Option<PathBuf>,
    /// The file track index each project track came from, for a project imported from a
    /// Standard MIDI File: the import drops tracks holding no events (a tempo-only track
    /// 0, a muted track exported empty), so the engine's `--track-index` is a file index,
    /// not a project one. `None` for a project opened from `.evil` or started new, where
    /// the project order is the only order there is.
    imported_track_indices: Option<Vec<usize>>,
    project_base: Option<PathBuf>,
    roll: RollState,
    automation: AutomationState,
    dirty: bool,
    status: String,
    mascot: TextureHandle,
    splash: TextureHandle,
    controls: TextureHandle,
    view: view_selection::SelectedView,
    /// The panel a narrower window shows beside the view or in its place, the button that opened
    /// it, and whether an Escape is theirs.
    side_panel: Option<bars::SidePanel>,
    side_panel_button: Option<egui::Id>,
    side_panel_has_the_escape: bool,
    escape_held: Option<bars::HeldEscape>,
    side_panel_covering_changed: bool,
    /// The panel is in the view's place, as last drawn.
    side_panel_covers: bool,
    /// What was beside the view or over it, as last drawn: a change moves what is under a held
    /// mouse button.
    side_panel_took_room: Option<(bars::SidePanel, bool)>,
    /// A field of the panel is being typed in.
    side_panel_is_typed_in: bool,
    show_automation: bool,
    /// How much of the Notes view the note inspector and the Automation panel took last frame.
    height_under_the_notes: f32,
    /// The tab of the view shown, as it was last drawn.
    shown_tab: Option<egui::Id>,
    show_about: bool,
    preview: Option<Box<dyn PlayingPreview>>,
    /// What the last rendered preview was rendered from.
    previewed_range: Option<PreviewedRange>,
    preview_output: Box<dyn PreviewOutput>,
    /// What the status says once a preview that is still being handed over has started; until
    /// then it says a render is running.
    preview_status_once_started: Option<String>,
    /// When, by the frame's clock, the playing preview's device was last seen stop running.
    preview_device_stopped_at: Option<f64>,
    /// Where a render runs when it runs elsewhere than on a thread of the application's own.
    render_elsewhere: Box<dyn RenderElsewhere>,
    mixer: MixerState,
    transport: Transport,
    instance: Option<SingleInstance>,
    history: EditorHistory<undo::EditorSelection>,
    resetting_document: bool,
    saved_this_frame: Option<Project>,
    render_job: Option<RenderJob>,
    /// When a render to play was last said to go on, or began, on egui's clock.
    rendering_last_said_at: Option<f64>,
    draining_render: Option<RenderJob>,
    draining_action: Option<PendingRender>,
    render_owner: RenderOwner,
    pending_render: Option<PendingRender>,
    queued_render: Option<AcceptedRender>,
    cancelled_render: Option<PendingRender>,
    completed_cancelled_status: Option<String>,
    recording_commit_status: Option<String>,
    patch_lab: Option<PatchLab>,
    keyboard: crate::keyboard::KeyboardState,
    live_output: Box<dyn crate::live_output::LiveOutput>,
    keyboard_player: keyboard_page::KeyboardPlayer,
    keyboard_badge: TextureHandle,
    keyboard_binding: Option<(usize, String)>,
    keyboard_error: Option<String>,
    keyboard_sound: crate::live_sound::LiveSound,
    keyboard_patch: keyboard_page::PatchInHand,
    /// The view and the track last told that a drum track plays no keyboard.
    no_synth_said_for: Option<(View, usize)>,
    /// Whether a menu, a list or a window was up as this frame's keys came. One that an Escape
    /// closes is gone by the time the editor is drawn, and that Escape was its own.
    frame_began_behind_a_popup: bool,
    beats: crate::beats::BeatsPage,
    beats_binding: Option<(usize, String)>,
    kit_loaded: files_elsewhere::LoadedKit,
    draft_loss: draft_loss::DraftLoss,
    /// A section rendered for a synth draft, until it is in it.
    resampled: Option<resampling::ResampledSection>,
    recorder: Option<crate::recording::Recorder>,
    recording_started_at: Option<web_time::Instant>,
    /// Whether the take is made and waits for its song: where the song renders elsewhere it is
    /// heard seconds after Record, and a take begins with it, so the two agree. Until it begins
    /// no clock runs and nothing is taken.
    take_waits_for_its_song: bool,
    recording_snapshot: Option<Snapshot<undo::EditorSelection>>,
    record_quantize: bool,
    midi_input: crate::midi_input::MidiInput,
    sounds: crate::instruments::SoundBrowser,
    recovery: crate::recovery::RecoveryWindow,
    drafts: drafts::SoundDrafts,
    announcer: Announcer,
    /// Counts the documents this window has held; a cursor never crosses from one to the next.
    document: u64,
    frame_start: Option<undo::FrameStart>,
    held_gesture: Option<undo::HeldGesture>,
    parameter_gesture: Option<crate::history::Gesture>,
    /// Input a frame did not reach, taken up at the start of the next frame's.
    carried_input: Vec<egui::Event>,
    /// How many events the last frame's input let through, and egui's count of passes then.
    input_let_through: (u64, usize),
    /// Whether the last frame held a Shift+Tab.
    focus_was_moved_back: bool,
    gestures_started: u64,
    song: crate::arranger::SongState,
    track_name_before_edit: Option<(usize, String)>,
    show_key_help: bool,
    dialogs: Box<dyn Dialogs>,
    /// The document's files where the platform keeps them elsewhere, and the work under way on
    /// them.
    files: files_elsewhere::FilesKeptElsewhere,
    /// The application's own question, while one is open.
    question: Option<question::Question>,
    /// Where focus goes once a question has closed: what had it, if anything did.
    focus_after_question: Option<Option<egui::Id>>,
    #[cfg(feature = "gate")]
    gate: gate::Settings,
}

/// How long a preview's device may stay stopped before the preview is given up, in seconds: a
/// browser starts a context a moment after it is made, and may take longer when the page was
/// busy.
const PREVIEW_DEVICE_PATIENCE_SECONDS: f64 = 3.0;

/// A render the application has asked for. Those that write a WAV to a file are the desktop's
/// alone; the browser renders only to play.
enum PendingRender {
    Preview {
        start_tick: u64,
        end_tick: Option<u64>,
        repeat: bool,
        /// The tracks' arrangement when the render was asked for, whose levels it measures.
        arrangement: u64,
    },
    Resample {
        into: Box<ResampleFor>,
        start_tick: u64,
        end_tick: Option<u64>,
    },
    #[cfg(not(target_arch = "wasm32"))]
    Wav(PathBuf),
    #[cfg(not(target_arch = "wasm32"))]
    RangeWav {
        output: PathBuf,
        start_tick: u64,
        end_tick: Option<u64>,
    },
    #[cfg(not(target_arch = "wasm32"))]
    WavExport {
        current: evil_render::ExportSpec,
        queue: WavExportQueue,
    },
}

/// The part of the song a preview was rendered from, kept beside it: a range asked for by name
/// is not the transport's, and the playhead follows what sounds.
#[derive(Clone, Copy)]
struct PreviewedRange {
    start_tick: u64,
    /// The range's end, or the song's when it named none.
    end_tick: u64,
    /// Whether it wraps there.
    repeats: bool,
}

struct AcceptedRender {
    action: PendingRender,
    snapshot: std::sync::Arc<evil_render::RenderSnapshot>,
    /// Where it runs, with the request gathered for it when that is elsewhere, so that a queued
    /// render sends the project as it was when it was asked for and nothing is read twice.
    place: WorkerPlace,
}

#[derive(Clone, Copy)]
enum PatchLabAction {
    New,
    Open,
    Duplicate,
    Reset,
    UndoReset,
    Compare,
    SaveAs,
    ResampleSection,
    /// Load a sample, into an oscillator or a key zone.
    Load(patch_lab::LoadInto),
}

impl StudioApp {
    pub fn new(
        context: &eframe::CreationContext<'_>,
        options: LaunchOptions,
        instance: Option<SingleInstance>,
        dialogs: Box<dyn Dialogs>,
        preview_output: Box<dyn PreviewOutput>,
        midi_ports: Box<dyn MidiPorts>,
        render_elsewhere: Box<dyn RenderElsewhere>,
    ) -> Self {
        let egui_context = &context.egui_ctx;
        Self::with_dialogs(
            egui_context,
            context.storage,
            options,
            instance,
            dialogs,
            preview_output,
            midi_ports,
            render_elsewhere,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one for each seam the application is handed, beside the launch and its context"
    )]
    fn with_dialogs(
        context: &egui::Context,
        storage: Option<&dyn eframe::Storage>,
        options: LaunchOptions,
        instance: Option<SingleInstance>,
        dialogs: Box<dyn Dialogs>,
        preview_output: Box<dyn PreviewOutput>,
        midi_ports: Box<dyn MidiPorts>,
        render_elsewhere: Box<dyn RenderElsewhere>,
    ) -> Self {
        theme::install(context);
        crate::platform::install(context, crate::platform::Platform::of_this_build());
        let mut app = Self {
            project: Project::new("Untitled"),
            project_path: None,
            source_midi: None,
            imported_track_indices: None,
            project_base: options.project.clone(),
            roll: RollState::default(),
            automation: AutomationState::default(),
            dirty: false,
            status: "Welcome to MIDI Evil".to_owned(),
            mascot: art::load_mascot(context),
            splash: art::load_splash(context),
            controls: art::load_controls(context),
            view: view_selection::SelectedView::new(context),
            side_panel: None,
            side_panel_button: None,
            side_panel_has_the_escape: false,
            escape_held: None,
            side_panel_covering_changed: false,
            side_panel_covers: false,
            side_panel_took_room: None,
            side_panel_is_typed_in: false,
            show_automation: false,
            height_under_the_notes: 0.0,
            shown_tab: None,
            show_about: true,
            preview: None,
            previewed_range: None,
            preview_output,
            preview_status_once_started: None,
            preview_device_stopped_at: None,
            render_elsewhere,
            mixer: MixerState::default(),
            transport: Transport::new(1_920),
            instance,
            history: EditorHistory::default(),
            resetting_document: false,
            saved_this_frame: None,
            render_job: None,
            rendering_last_said_at: None,
            draining_render: None,
            draining_action: None,
            render_owner: RenderOwner::default(),
            pending_render: None,
            queued_render: None,
            cancelled_render: None,
            completed_cancelled_status: None,
            recording_commit_status: None,
            patch_lab: None,
            #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
            chat: Default::default(),
            keyboard: crate::keyboard::KeyboardState::default(),
            live_output: keyboard_page::default_live_output(),
            keyboard_player: None,
            keyboard_badge: art::load_keyboard(context),
            keyboard_binding: None,
            keyboard_error: None,
            keyboard_sound: crate::live_sound::LiveSound::saying(
                &crate::speech::keyboard::LIVE_SOUND,
            ),
            keyboard_patch: keyboard_page::PatchInHand::default(),
            no_synth_said_for: None,
            frame_began_behind_a_popup: false,
            beats: crate::beats::BeatsPage::new(context),
            beats_binding: None,
            kit_loaded: files_elsewhere::LoadedKit::default(),
            draft_loss: draft_loss::DraftLoss::default(),
            resampled: None,
            recorder: None,
            recording_started_at: None,
            take_waits_for_its_song: false,
            recording_snapshot: None,
            record_quantize: true,
            midi_input: crate::midi_input::MidiInput::new(midi_ports),
            // Where a loaded sound's file lasts only for the visit, a sound restored would name a
            // file the page no longer holds.
            sounds: crate::instruments::SoundBrowser::restore_for(
                crate::platform::of(context),
                storage,
            ),
            recovery: crate::recovery::RecoveryWindow::default(),
            drafts: drafts::SoundDrafts::default(),
            announcer: Announcer::default(),
            document: 0,
            frame_start: None,
            held_gesture: None,
            parameter_gesture: None,
            carried_input: Vec::new(),
            input_let_through: (u64::MAX, 0),
            focus_was_moved_back: false,
            gestures_started: 0,
            song: crate::arranger::SongState::default(),
            track_name_before_edit: None,
            show_key_help: false,
            dialogs,
            files: files_elsewhere::FilesKeptElsewhere::new(Box::new(())),
            question: None,
            focus_after_question: None,
            #[cfg(feature = "gate")]
            gate: gate::Settings::default(),
        };
        if let Err(error) = app.add_track_quietly() {
            app.status = format!("Could not add a track: {error}");
        }
        app.dirty = false;
        app.open_launch(options);
        app
    }

    pub(crate) fn open_launch(&mut self, options: LaunchOptions) {
        if let Some(project) = options.project {
            self.project_base = Some(project);
        }
        if let Some(path) = options.file {
            let is_midi = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("mid") || extension.eq_ignore_ascii_case("midi")
                });
            if is_midi {
                self.import_midi_path(&path);
            } else {
                self.open_project_path(&path);
            }
        }
        match (options.track_index, options.track) {
            (Some(index), _) => self.select_track_by_file_index(index),
            (None, Some(track)) => self.select_track_by_name(&track),
            (None, None) => {}
        }
    }

    /// The engine's `--track-index`: the track's 0-based position in the file's own track
    /// order, which wins over `--track` when both are given.
    fn select_track_by_file_index(&mut self, file_index: usize) {
        let position = track_position(
            file_index,
            self.imported_track_indices.as_deref(),
            self.project.tracks.len(),
        );
        if let Some(position) = position {
            let name = self.project.tracks[position].name.clone();
            self.roll.select_track(position);
            self.status = format!("Selected track {file_index} '{name}'");
        } else {
            eprintln!("warning: track index {file_index} was not found");
            self.status = format!("Track index {file_index} was not found");
        }
    }

    fn select_track_by_name(&mut self, name: &str) {
        if let Some(index) = self
            .project
            .tracks
            .iter()
            .position(|track| track.name == name)
        {
            self.roll.select_track(index);
            self.status = format!("Selected track '{name}'");
        } else {
            eprintln!("warning: track '{name}' was not found");
            self.status = format!("Track '{name}' was not found");
        }
    }

    fn invalidate_beats_link(&mut self) {
        self.beats_binding = None;
        self.kit_loaded.stop_reading();
        self.beats.clear_instrument_link();
    }

    fn open_patch_lab(&mut self) -> bool {
        let track_index = self.roll.selected_track;
        let Ok(instrument) = self.project.instrument_for_track(track_index) else {
            return false;
        };
        let Some(source) = instrument.patch().map(str::to_owned) else {
            self.status =
                "The selected instrument is a drum kit; use the Pads workspace".to_owned();
            return false;
        };
        match evil_render::load_patch(&source, self.instrument_sources().as_ref()) {
            Ok(patch) => {
                let file_name = if !is_built_in(SourceKind::Patch, &source) {
                    source
                } else {
                    format!("{source}-custom.json")
                };
                self.patch_lab = Some(PatchLab::new(patch, file_name, track_index));
                self.select_view(View::Synth);
                true
            }
            Err(error) => {
                let error = crate::speech::sounds::with_the_remedy(&error.to_string());
                self.report(crate::speech::keyboard::patch_not_loaded(&error));
                false
            }
        }
    }

    fn patch_lab_panel(&mut self, ui: &mut egui::Ui) {
        if !self.prepare_keyboard(ui) {
            return;
        }
        let Some(mut lab) = self.patch_lab.take() else {
            ui.label("Select a track and open its instrument to start designing a sound.");
            if ui.button("Open selected instrument").clicked() {
                self.open_patch_lab();
            }
            return;
        };
        /// The view's least height for the small piano's keys beside the sound's own controls.
        const WITH_KEYS: f32 = 440.0;
        let with_keys = ui.available_height() >= WITH_KEYS;
        /// On a phone on its side, the button they are behind at the end of the toolbar.
        const BEHIND_A_BUTTON: egui::Vec2 = egui::vec2(58.0, crate::layout::TOUCH_TARGET);
        let sideways = crate::layout::of(ui.ctx()).sideways;
        let unplayed = if sideways {
            let right = ui.available_rect_before_wrap().right_top();
            let place = egui::Rect::from_min_size(
                right - egui::vec2(BEHIND_A_BUTTON.x, 0.0),
                BEHIND_A_BUTTON,
            );
            let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(place));
            self.compact_keyboard(&mut corner, false)
        } else {
            egui::Panel::bottom("synth-keyboard")
                .frame(
                    egui::Frame::new()
                        .fill(theme::BACKGROUND)
                        .inner_margin(egui::Margin {
                            top: 6,
                            ..Default::default()
                        }),
                )
                .show(ui, |ui| self.compact_keyboard(ui, with_keys))
                .inner
        };
        let taken = if sideways {
            BEHIND_A_BUTTON.x + 4.0
        } else {
            0.0
        };
        let action = self.patch_editor(ui, &mut lab, taken);
        if let Some(reason) = crate::controls::take_refusal(ui.ctx()) {
            self.report(reason);
        }
        // Before the command. A file dialog it opens ends every note, and a letter let go under
        // the dialog is still down in this frame's input. A section resampled ends a take, which
        // holds the notes struck in this frame.
        self.hear_the_compact_keyboard(ui, unplayed);
        let on_the_draft = match action {
            Some(action) if self.is_asked_of_the_draft_in_hand(action) => Some(action),
            Some(action) => {
                self.patch_command(action, &mut lab);
                None
            }
            None => None,
        };
        lab.count_edits();
        self.play_the_compact_keyboard(&lab.patch);
        self.patch_lab = Some(lab);
        if let Some(action) = on_the_draft {
            self.command_on_the_draft_in_hand(action);
        }
    }

    /// Whether a command takes the draft from where the application keeps it, and so runs once it
    /// is put back there: Open, which replaces it, and where files are kept elsewhere each that
    /// asks a question of the application's own or waits for a file.
    fn is_asked_of_the_draft_in_hand(&self, action: PatchLabAction) -> bool {
        match action {
            PatchLabAction::Open => true,
            PatchLabAction::New | PatchLabAction::Load(_) | PatchLabAction::SaveAs => {
                self.platform().keeps_files_elsewhere()
            }
            _ => false,
        }
    }

    fn command_on_the_draft_in_hand(&mut self, action: PatchLabAction) {
        if self.question_holds_the_application() {
            return;
        }
        match action {
            PatchLabAction::Open if self.platform().keeps_files_elsewhere() => {
                self.open_a_patch_elsewhere();
            }
            PatchLabAction::Open => self.load_patch_draft(),
            PatchLabAction::New => self.new_patch_elsewhere(),
            PatchLabAction::Load(into) => self.load_a_sound_elsewhere(into),
            PatchLabAction::SaveAs => self.save_the_patch_elsewhere(),
            _ => {}
        }
    }

    /// The draft's toolbar, but for what of its row is `taken` at the right, and the page shown,
    /// giving the command either was asked for.
    fn patch_editor(
        &mut self,
        ui: &mut egui::Ui,
        lab: &mut PatchLab,
        taken: f32,
    ) -> Option<PatchLabAction> {
        // The toolbar outlives the draft: New must not take the focus from its own button.
        let (mut action, page) = crate::controls::owner(ui, "patch-toolbar", |ui| {
            crate::layout::part(ui, "patch-toolbar-row", |ui| {
                ui.set_max_width(ui.available_width() - taken);
                patch_toolbar::show(ui, lab)
            })
        });
        regions::prefer_stop(ui.ctx(), Region::Editor, page);
        let editor = egui::ScrollArea::vertical()
            .id_salt(("patch-controls", lab.page))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                crate::accessibility::following_the_focus(ui, |ui| {
                    if lab.page == patch_lab::PatchPage::Samples || lab.recording_active() {
                        action = self.sample_capture_controls(ui, lab).or(action.take());
                    }
                    let draft = ("patch", lab.number());
                    let (said, load) =
                        crate::controls::owner(ui, draft, |ui| patch_lab::show(ui, lab));
                    if let Some(into) = load {
                        action = Some(PatchLabAction::Load(into));
                    }
                    said
                })
            });
        crate::accessibility::name_scroll_bars(
            ui.ctx(),
            editor.id,
            crate::speech::synth::SYNTH_EDITOR,
        );
        if let Some(said) = editor.inner {
            self.report(said);
        }
        action
    }

    fn patch_command(&mut self, action: PatchLabAction, lab: &mut PatchLab) {
        use crate::speech::synth as speech;
        let track_name = self
            .project
            .tracks
            .get(lab.track_index)
            .map_or_else(String::new, |track| track.name.clone());
        let said = match action {
            PatchLabAction::New => {
                if self.confirm_sound_discard(lab.has_unsaved_changes()) {
                    *lab = PatchLab::new_preset(lab.track_index);
                    speech::new_patch(&track_name)
                } else {
                    speech::KEPT_THE_DRAFT.to_owned()
                }
            }
            // It takes the patch in hand, so it is asked for once this one is put back.
            PatchLabAction::Open => return,
            PatchLabAction::ResampleSection => return self.resample_section(lab),
            PatchLabAction::Duplicate => {
                lab.duplicate();
                speech::duplicated(lab.save_file_name(), &track_name)
            }
            PatchLabAction::Reset => {
                let was = lab.baseline();
                if lab.reset() {
                    speech::reset(&lab.patch.name, was)
                } else {
                    speech::nothing_to_reset(&lab.patch.name, was)
                }
            }
            PatchLabAction::UndoReset => match lab.undo_reset() {
                Some(edited_since) => speech::reset_undone(edited_since).to_owned(),
                None => return,
            },
            PatchLabAction::Compare => {
                lab.toggle_compare();
                if lab.is_comparing() {
                    speech::COMPARING
                } else {
                    speech::STOPPED_COMPARING
                }
                .to_owned()
            }
            PatchLabAction::SaveAs => return self.save_patch_lab(lab),
            PatchLabAction::Load(into) => self.load_a_sound(lab, into),
        };
        self.report(said);
    }

    /// Records or renders audio into oscillator A.
    fn sample_capture_controls(
        &mut self,
        ui: &mut egui::Ui,
        lab: &mut PatchLab,
    ) -> Option<PatchLabAction> {
        use crate::controls;
        use crate::speech::{Unavailable, synth as speech};
        let comparing = lab.is_comparing().then_some(Unavailable::ComparingPatches);
        let recording = lab.recording_active();
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let refused = comparing
                .or(recording.then_some(Unavailable::WhileTheMicrophoneRecords))
                .or(lab.refuses_a_recording());
            let name = speech::RESAMPLE_SECTION;
            let (button, pressed) =
                controls::command(ui, "resample", refused, egui::Button::new(name), name);
            if refused.is_none() {
                ui.ctx().accesskit_node_builder(button.id, |node| {
                    node.set_description(speech::RESAMPLE_HELP);
                });
                button.on_hover_text(speech::RESAMPLE_HELP);
            }
            if pressed {
                action = Some(PatchLabAction::ResampleSection);
            }
            if !crate::platform::shows(ui.ctx(), crate::platform::Shown::Microphone) {
                return;
            }
            // A recording can be ended whatever else is so.
            let refused = comparing
                .or(lab.refuses_a_recording())
                .filter(|_| !recording);
            let name = if recording {
                speech::STOP_MICROPHONE
            } else {
                speech::RECORD_MICROPHONE
            };
            let button = egui::Button::new(name).selected(recording);
            if controls::command(ui, "microphone", refused, button, name).1 {
                let done = if recording {
                    lab.stop_recording().map(|()| speech::MICROPHONE_KEPT)
                } else {
                    lab.start_recording().map(|()| speech::MICROPHONE_RECORDING)
                };
                match done {
                    Ok(said) => self.report(said),
                    Err(error) => self.report(speech::microphone_failed(&error)),
                }
            }
        });
        action
    }

    /// Play, as a person asks for it: refused aloud, and nothing rendered, when it is more than
    /// this platform renders. A render elsewhere says it has begun, since the page goes on
    /// answering meanwhile.
    fn play(&mut self, platform: crate::platform::Platform) {
        if let Some(sentence) = self.transport_refused_by_an_operation(false) {
            self.report(sentence);
        } else if !self.preview_unless_too_much(platform) {
            self.report(crate::speech::TOO_MUCH_TO_PLAY);
        } else if platform.renders_elsewhere()
            && self.render_job.is_some()
            && self.queued_render.is_none()
        {
            self.report(crate::speech::RENDERING_ELSEWHERE);
        }
    }

    /// Renders the transport's range to play, unless it is more than `platform` renders, when
    /// nothing is made; says whether it was not too much.
    fn preview_unless_too_much(&mut self, platform: crate::platform::Platform) -> bool {
        self.start_render_within(self.preview_action(), Some(platform))
    }

    #[cfg(test)]
    fn preview_project(&mut self) {
        self.start_render(self.preview_action());
    }

    fn preview_action(&self) -> PendingRender {
        let (start_tick, end_tick) = self.transport.range();
        PendingRender::Preview {
            start_tick,
            end_tick,
            repeat: self.transport.repeat,
            arrangement: self.mixer.arrangement(),
        }
    }

    fn queued_export_blocks_source_write(&self) -> bool {
        self.queued_render
            .as_ref()
            .is_some_and(|queued| queued.snapshot.is_resolving() || !queued.snapshot.is_resolved())
    }

    fn instrument_resolution_in_progress(&self) -> bool {
        self.render_job
            .as_ref()
            .is_some_and(|job| !job.is_cancelling() && job.is_resolving())
            || self.queued_export_blocks_source_write()
    }

    fn report_source_write_refusal(&mut self, target: &str) {
        if self
            .queued_render
            .as_ref()
            .is_some_and(|queued| Self::is_file_render(&queued.action))
        {
            self.report(format!(
                "Withdraw the queued WAV export before saving {target}"
            ));
        } else {
            self.report(format!(
                "Wait for render instrument resolution before saving {target}"
            ));
        }
    }

    fn file_export_in_progress(&self) -> bool {
        self.render_job.as_ref().is_some_and(|job| {
            self.pending_render
                .as_ref()
                .is_some_and(Self::is_file_render)
                && !job.is_cancelling()
        }) || self
            .queued_render
            .as_ref()
            .is_some_and(|queued| Self::is_file_render(&queued.action))
    }

    /// Whether a render writes a file: anything that is not played or resampled.
    fn is_file_render(action: &PendingRender) -> bool {
        !matches!(
            action,
            PendingRender::Preview { .. } | PendingRender::Resample { .. }
        )
    }

    fn render_output(action: &PendingRender) -> Option<PathBuf> {
        match action {
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::Wav(output) | PendingRender::RangeWav { output, .. } => {
                Some(output.clone())
            }
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::WavExport { current, queue } => Some(queue.output_for(current)),
            PendingRender::Preview { .. } | PendingRender::Resample { .. } => None,
        }
    }

    fn accept_render(&self, action: PendingRender) -> AcceptedRender {
        let range_snapshot = |start_tick: u64, end_tick: Option<u64>| {
            std::sync::Arc::new(evil_render::RenderSnapshot::with_range(
                self.project.clone(),
                self.instrument_sources(),
                start_tick,
                end_tick,
            ))
        };
        let place = match &action {
            PendingRender::Preview {
                start_tick,
                end_tick,
                ..
            }
            | PendingRender::Resample {
                start_tick,
                end_tick,
                ..
            } => self.place_of_a_range(*start_tick, *end_tick),
            #[cfg(not(target_arch = "wasm32"))]
            _ => WorkerPlace::Thread,
        };
        let snapshot = match &action {
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::WavExport { queue, .. } => queue.snapshot(),
            PendingRender::Preview {
                start_tick,
                end_tick,
                ..
            }
            | PendingRender::Resample {
                start_tick,
                end_tick,
                ..
            } => range_snapshot(*start_tick, *end_tick),
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::RangeWav {
                start_tick,
                end_tick,
                ..
            } => range_snapshot(*start_tick, *end_tick),
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::Wav(_) => std::sync::Arc::new(evil_render::RenderSnapshot::new(
                self.project.clone(),
                self.instrument_sources(),
            )),
        };
        AcceptedRender {
            action,
            snapshot,
            place,
        }
    }

    /// Where a render of a range runs: on a thread of its own, or, where the platform renders
    /// elsewhere, from the request gathered for it now.
    fn place_of_a_range(&self, start_tick: u64, end_tick: Option<u64>) -> WorkerPlace {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.platform().renders_elsewhere() {
            return WorkerPlace::Thread;
        }
        WorkerPlace::Elsewhere(crate::render_elsewhere::gather(
            &self.project,
            self.files.loaded(),
            start_tick,
            end_tick,
            self.files_broken(files_elsewhere::Broken::GatheredByMuteAlone),
        ))
    }

    #[cfg(any(test, not(target_arch = "wasm32")))]
    fn start_render(&mut self, action: PendingRender) {
        self.start_render_within(action, None);
    }

    /// Starts `action`; with `limit`, only if it is not more than that platform renders, which
    /// is judged on the request gathered for it and refused with nothing made. Says whether it
    /// was not refused for that.
    fn start_render_within(
        &mut self,
        action: PendingRender,
        limit: Option<crate::platform::Platform>,
    ) -> bool {
        if self.file_export_in_progress() {
            self.report("WAV export in progress; cancel it before requesting another render");
            return true;
        }
        // Before anything is ended, so a section refused leaves a take going on as it was.
        if let Some(refusal) = self.section_refused(&action) {
            self.report(refusal);
            return true;
        }
        let ends_a_take = Self::is_file_render(&action)
            || matches!(
                action,
                PendingRender::Resample { .. } | PendingRender::Preview { .. }
            );
        let accepted = match limit {
            // Judged before anything is ended, so a refused preview changes nothing: a take
            // goes on as it was. A take the preview does end is committed first and the
            // request gathered again, so that what is sent holds it.
            Some(platform) => {
                // Judged first on everything but the files' bytes, which gathering them asks the
                // renderer's rule for: a request too much without them is refused before that rule
                // lays out a single part.
                if self.is_too_much_before_its_files(&action, platform) {
                    return false;
                }
                let judged = self.accept_render(action);
                if self.is_too_much(&judged, platform) {
                    return false;
                }
                if ends_a_take && self.recorder.is_some() {
                    self.finish_recording();
                    // The project gathered now holds the take, which the first judgement did not
                    // see: it is judged again, and over, refused with the take kept.
                    let rejudged = self.accept_render(judged.action);
                    if !self.files_broken(files_elsewhere::Broken::TakeJudgedOnce) {
                        if let Some(refusal) = self.section_refused(&rejudged.action) {
                            self.report(refusal);
                            return true;
                        }
                        if self.is_too_much(&rejudged, platform) {
                            return false;
                        }
                    }
                    rejudged
                } else {
                    judged
                }
            }
            None => {
                if ends_a_take && self.recorder.is_some() {
                    self.finish_recording();
                    // The song holds the take now, and the section may be too long for it.
                    if let Some(refusal) = self.section_refused(&action) {
                        self.report(refusal);
                        return true;
                    }
                }
                self.accept_render(action)
            }
        };
        self.recording_commit_status = None;
        if self.render_job.is_some() {
            self.stop_preview();
            let file_outcome = Self::is_file_render(&accepted.action);
            self.queued_render = Some(accepted);
            if file_outcome {
                self.report("Cancelling current render; requested action queued…");
            } else {
                self.status = "Cancelling current render; requested action queued…".to_owned();
            }
            return true;
        }
        self.stop_preview();
        self.start_render_now(accepted);
        true
    }

    /// Whether a preview or a section is more than `platform` renders on its range alone, before any request
    /// is gathered for it: the files it would send can only add to that.
    fn is_too_much_before_its_files(
        &self,
        action: &PendingRender,
        platform: crate::platform::Platform,
    ) -> bool {
        let Some((end_tick, held_here)) = self.judged_range(action) else {
            return false;
        };
        platform.renders_too_much(
            &self.project,
            self.sound_files_judged(),
            end_tick,
            held_here,
            self.work_judged(),
        )
    }

    /// Whether a preview or a section is more than `platform` renders: the range to its end, and the bytes of
    /// the request that would be sent for it, which is exactly what the estimate counts.
    fn is_too_much(&self, accepted: &AcceptedRender, platform: crate::platform::Platform) -> bool {
        let Some((end_tick, held_here)) = self.judged_range(&accepted.action) else {
            return false;
        };
        let request_bytes = match &accepted.place {
            WorkerPlace::Elsewhere(Ok(request)) => self.request_bytes(request),
            _ => 0,
        };
        platform.renders_too_much(
            &self.project,
            self.sound_files_judged(),
            end_tick,
            request_bytes + held_here,
            self.work_judged(),
        )
    }

    /// Where a render that is judged ends, and the bytes of its sound the application holds beside
    /// it: a preview's are the front end's, and a section's are copied into the patch.
    fn judged_range(&self, action: &PendingRender) -> Option<(Option<u64>, usize)> {
        match *action {
            PendingRender::Preview { end_tick, .. } => Some((end_tick, 0)),
            PendingRender::Resample {
                start_tick,
                end_tick,
                ..
            } => Some((end_tick, self.section_bytes(start_tick, end_tick))),
            #[cfg(not(target_arch = "wasm32"))]
            _ => None,
        }
    }

    fn start_render_now(&mut self, accepted: AcceptedRender) {
        let AcceptedRender {
            action,
            snapshot,
            place,
        } = accepted;
        // A queued render may begin with no frame between it and the one it follows.
        self.rendering_last_said_at = None;
        let job = match &action {
            PendingRender::Preview {
                start_tick,
                end_tick,
                ..
            }
            | PendingRender::Resample {
                start_tick,
                end_tick,
                ..
            } => RenderJob::start_range(
                snapshot,
                *start_tick,
                *end_tick,
                &self.render_owner,
                place,
                self.render_elsewhere.as_mut(),
            ),
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::Wav(output) => {
                RenderJob::start_wav(snapshot, output.clone(), &self.render_owner)
            }
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::RangeWav {
                output,
                start_tick,
                end_tick,
            } => RenderJob::start_range_wav(
                snapshot,
                *start_tick,
                *end_tick,
                output.clone(),
                &self.render_owner,
            ),
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::WavExport { current, queue } => RenderJob::start_scoped_wav(
                snapshot,
                current.scope,
                queue.output_for(current),
                &self.render_owner,
            ),
        };
        self.render_job = Some(job);
        let status = match &action {
            PendingRender::Resample { .. } => crate::speech::synth::RESAMPLING.to_owned(),
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::WavExport { current, queue } => format!(
                "Rendering export {} of {}: {}…",
                queue.completed + 1,
                queue.total,
                current.file_name
            ),
            _ => "Rendering in the background…".to_owned(),
        };
        // A render the person asked for says it has begun; playback and the later items of an
        // export are the transport's and the queue's to show.
        let asked_for = match &action {
            #[cfg(not(target_arch = "wasm32"))]
            PendingRender::WavExport { queue, .. } => queue.completed == 0,
            PendingRender::Resample { .. } => true,
            _ => Self::is_file_render(&action),
        };
        if asked_for {
            self.report(status);
        } else {
            self.status = status;
        }
        self.pending_render = Some(action);
    }

    fn poll_render(&mut self) {
        let result = self.render_job.as_mut().and_then(RenderJob::try_finish);
        let Some(result) = result else {
            let detached = self.draining_render.is_none()
                && self
                    .render_job
                    .as_mut()
                    .is_some_and(RenderJob::detach_if_stalled);
            if detached {
                self.draining_render = self.render_job.take();
                self.draining_action = self.cancelled_render.take();
                if let Some(accepted) = self.queued_render.take() {
                    self.start_render_now(accepted);
                }
            } else {
                self.poll_draining_render();
            }
            if self.render_job.is_none()
                && self.draining_render.is_none()
                && self.queued_render.is_none()
            {
                self.compose_completed_cancelled_status();
            }
            return;
        };
        self.render_job = None;
        let action = self.pending_render.take();
        match (action, result) {
            (
                Some(PendingRender::Preview {
                    start_tick,
                    end_tick,
                    repeat,
                    arrangement,
                }),
                Ok(rendered),
            ) => {
                self.previewed_range = Some(PreviewedRange {
                    start_tick,
                    end_tick: end_tick.unwrap_or_else(|| self.project.end_tick()),
                    repeats: repeat && end_tick.is_some(),
                });
                let status = automation::render_status(
                    format!(
                        "Previewing {}",
                        crate::speech::notes_counted(rendered.note_count)
                    ),
                    rendered.unsupported_controller_events,
                    rendered.unsupported_mixer_automation_events,
                    rendered.skipped_drum_notes,
                );
                self.mixer.rendered(
                    rendered.mix_analysis.clone(),
                    rendered.channel_meters.clone(),
                    arrangement,
                );
                self.play_render(rendered, status, repeat);
            }
            (Some(PendingRender::Resample { into, .. }), Ok(rendered)) => {
                self.section_rendered(*into, rendered.sound);
            }
            #[cfg(not(target_arch = "wasm32"))]
            (
                Some(PendingRender::Wav(output) | PendingRender::RangeWav { output, .. }),
                Ok(rendered),
            ) => {
                self.report(automation::render_status(
                    format!(
                        "Rendered {} from {} to {}",
                        crate::speech::notes_counted(rendered.note_count),
                        crate::speech::counted(rendered.track_count, "track"),
                        output.file_name().map_or_else(
                            || output.display().to_string(),
                            |name| name.to_string_lossy().into_owned()
                        )
                    ),
                    rendered.unsupported_controller_events,
                    rendered.unsupported_mixer_automation_events,
                    rendered.skipped_drum_notes,
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            (
                Some(PendingRender::WavExport {
                    current: _,
                    mut queue,
                }),
                Ok(rendered),
            ) => {
                queue.complete_current();
                let warnings = (
                    rendered.unsupported_controller_events,
                    rendered.unsupported_mixer_automation_events,
                    rendered.skipped_drum_notes,
                );
                // Release the completed song buffer before starting the next worker.
                drop(rendered);
                if let Some(current) = queue.next_spec() {
                    let accepted = self.accept_render(PendingRender::WavExport { current, queue });
                    self.start_render_now(accepted);
                } else {
                    self.report(automation::render_status(
                        format!(
                            "Exported {} WAV file(s); skipped {} noteless item(s)",
                            queue.completed, queue.skipped
                        ),
                        warnings.0,
                        warnings.1,
                        warnings.2,
                    ));
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            (Some(PendingRender::WavExport { current, queue }), Err(error)) => {
                self.report(if error.stage == crate::render_job::RenderStage::Resolution && !error.cancelled
                {
                    format!("Export batch stopped before any output; {error}")
                } else {
                    format!(
                        "Export batch stopped before {} after completing {} of {} file(s): {error}",
                        queue.output_for(&current).display(),
                        queue.completed,
                        queue.total
                    )
                });
            }
            (None, result) => {
                let cancelled = self.cancelled_render.take();
                let file_outcome = cancelled.as_ref().is_some_and(Self::is_file_render);
                self.finish_cancelled_render(cancelled, result);
                if file_outcome && (self.queued_render.is_some() || self.draining_render.is_some())
                {
                    self.completed_cancelled_status = Some(self.status.clone());
                }
            }
            (_, Err(error)) => {
                self.report_no_preview(
                    &error.to_string(),
                    format!("Could not render audio: {error}"),
                );
            }
        }
        if let Some(accepted) = self.queued_render.take() {
            self.start_render_now(accepted);
        }
        self.poll_draining_render();
        if self.render_job.is_none()
            && self.draining_render.is_none()
            && self.queued_render.is_none()
        {
            self.compose_completed_cancelled_status();
        }
    }

    fn compose_completed_cancelled_status(&mut self) {
        if let Some(outcome) = self.completed_cancelled_status.take() {
            self.status = format!("{outcome}; {}", self.status);
        }
    }

    fn poll_draining_render(&mut self) {
        let Some(result) = self
            .draining_render
            .as_mut()
            .and_then(RenderJob::try_finish)
        else {
            return;
        };
        let active_status = self.status.clone();
        self.draining_render = None;
        let cancelled = self.draining_action.take();
        let file_outcome = cancelled.as_ref().is_some_and(Self::is_file_render);
        let previous_file_outcome = file_outcome
            .then(|| self.completed_cancelled_status.take())
            .flatten();
        self.finish_cancelled_render(cancelled, result);
        let outcome_status = self.status.clone();
        if file_outcome && outcome_status != active_status {
            self.status = previous_file_outcome.map_or_else(
                || outcome_status.clone(),
                |previous| format!("{outcome_status}; {previous}"),
            );
            if self.render_job.is_some() || self.queued_render.is_some() {
                self.completed_cancelled_status = Some(outcome_status);
            }
        }
    }

    /// Tells the front end that holds a render's sound that nothing will play it.
    fn let_go_of_a_sound_nobody_plays(&mut self, rendered: &RenderSuccess) {
        if let Some(held) = rendered.sound.held() {
            self.render_elsewhere.let_go(held);
        }
    }

    fn finish_cancelled_render(
        &mut self,
        cancelled: Option<PendingRender>,
        result: Result<RenderSuccess, crate::render_job::RenderError>,
    ) {
        if let Ok(rendered) = &result {
            self.let_go_of_a_sound_nobody_plays(rendered);
        }
        match (cancelled, result) {
            #[cfg(not(target_arch = "wasm32"))]
            (Some(PendingRender::WavExport { current, mut queue }), Ok(success))
                if success.published =>
            {
                queue.complete_current();
                self.report(format!(
                    "Published {} before cancelling the remaining batch; completed {} of {} file(s)",
                    queue.output_for(&current).display(),
                    queue.completed,
                    queue.total
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            (Some(PendingRender::WavExport { current, queue }), Err(error)) => {
                self.report(if error.stage == crate::render_job::RenderStage::Resolution && !error.cancelled
                {
                    format!("Export batch stopped before any output; {error}")
                } else {
                    format!(
                        "Export batch stopped before {} after completing {} of {} file(s): {error}",
                        queue.output_for(&current).display(),
                        queue.completed,
                        queue.total
                    )
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            (
                Some(PendingRender::Wav(output) | PendingRender::RangeWav { output, .. }),
                Ok(success),
            ) if success.published => {
                self.report(format!(
                    "Published WAV export to {} before cancellation",
                    output.display()
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            (
                Some(PendingRender::Wav(output) | PendingRender::RangeWav { output, .. }),
                Err(error),
            ) => {
                self.report(format!(
                    "Cancelled WAV export to {}; no file completed: {error}",
                    output.display()
                ));
            }
            (Some(PendingRender::Preview { .. } | PendingRender::Resample { .. }), _)
                if self.status == "Cancelling current render…" =>
            {
                match self.recording_commit_status.take() {
                    Some(status) => self.status = status,
                    // A render elsewhere stops at once, and the page that goes on answering says
                    // so; the desktop shows its word without saying it.
                    None if self.platform().renders_elsewhere() => {
                        self.report(crate::speech::RENDER_STOPPED);
                    }
                    None => self.status = "Stopped".to_owned(),
                }
            }
            (Some(PendingRender::Preview { .. } | PendingRender::Resample { .. }), _) => {}
            _ => {}
        }
    }

    fn play_render(&mut self, rendered: RenderSuccess, status: String, repeat: bool) {
        let held = rendered.sound.held();
        let result = self
            .preview_output
            .play(rendered.sound, rendered.channel_meters, repeat);
        match result {
            Ok(player) => {
                // A sound still being handed over is not yet heard: the status goes on saying a
                // render runs until it starts.
                if player.start() == PreviewStart::Started {
                    self.status = status;
                } else {
                    self.preview_status_once_started = Some(status);
                }
                self.preview = Some(player);
                self.preview_device_stopped_at = None;
            }
            Err(error) => {
                if let Some(held) = held {
                    self.render_elsewhere.let_go(held);
                }
                self.report_no_preview(&error, format!("Could not start audio preview: {error}"));
            }
        }
    }

    /// Follows a preview whose sound is still being handed over: once started the status says
    /// what plays; a hand-over that failed is said and the preview cleared. The front end asks
    /// for the frame that sees either, so the application does not repaint while it waits.
    fn poll_preview_start(&mut self) {
        let Some(start) = self.preview.as_ref().map(|preview| preview.start()) else {
            self.preview_status_once_started = None;
            return;
        };
        match start {
            PreviewStart::Starting => {}
            PreviewStart::Started => {
                if let Some(status) = self.preview_status_once_started.take() {
                    self.status = status;
                }
            }
            PreviewStart::Failed(reason) => {
                if let Some(preview) = self.preview.take() {
                    preview.stop();
                }
                self.preview_status_once_started = None;
                let sentence = crate::speech::hand_over_failed(&reason);
                self.report_no_preview(&sentence, format!("Could not render audio: {sentence}"));
            }
        }
    }

    /// Says that a preview could not be had: alone, `without_a_take`; while a take runs, which
    /// goes on by its own clock whatever happens to the sound, that the take goes on and why
    /// there is no sound — one sentence for every way a preview is lost.
    fn report_no_preview(&mut self, reason: &str, without_a_take: String) {
        if self.recorder.is_some() {
            self.report(crate::speech::recording_without_preview(reason));
        } else {
            self.report(without_a_take);
        }
    }

    /// Stops a preview whose device has not been running for three seconds, at its start or in
    /// its middle, and says so: its position stands still meanwhile, so the transport would go
    /// on saying it plays a song nobody hears. `now` is the frame's clock, in seconds.
    fn stop_a_preview_nobody_hears(&mut self, now: f64) {
        // A sound still being handed over has not reached the device, however long that takes.
        let watching_the_hand_over = self.watches_the_device_while_handing_over();
        let running = self.preview.as_ref().is_none_or(|preview| {
            (preview.start() != PreviewStart::Started && !watching_the_hand_over)
                || preview.device_running()
        });
        if running {
            self.preview_device_stopped_at = None;
            return;
        }
        let stopped_at = *self.preview_device_stopped_at.get_or_insert(now);
        if now - stopped_at < PREVIEW_DEVICE_PATIENCE_SECONDS {
            return;
        }
        if self.recorder.is_some() {
            // Only the sound is given up: the take goes on by its own clock.
            if let Some(preview) = self.preview.take() {
                preview.stop();
            }
            self.preview_device_stopped_at = None;
        } else {
            self.stop_preview();
        }
        self.report_no_preview(
            crate::speech::PREVIEW_DEVICE_NOT_RUNNING,
            crate::speech::PREVIEW_NOT_HEARD.to_owned(),
        );
    }

    fn withdraw_queued_render(&mut self) {
        let Some(withdrawn) = self.queued_render.take() else {
            return;
        };
        self.completed_cancelled_status = None;
        self.recording_commit_status = None;
        if let Some(output) = Self::render_output(&withdrawn.action) {
            self.report(format!(
                "Withdrew queued WAV export to {}",
                output.display()
            ));
        } else if self.status.starts_with("Cancelling current render") {
            self.status = "Stopped".to_owned();
        }
    }

    fn stop_preview(&mut self) {
        self.finish_recording();
        self.stop_keyboard();
        self.beats.stop();
        let preserve_job = self.render_job.as_ref().is_some_and(|job| {
            job.is_cancelling()
                || self
                    .pending_render
                    .as_ref()
                    .is_some_and(Self::is_file_render)
        });
        if !preserve_job {
            if self.render_job.is_some() {
                self.completed_cancelled_status = None;
            }
            if let Some(job) = &self.render_job {
                job.cancel();
            }
            self.pending_render = None;
        }
        let preserve_file_queue = self
            .queued_render
            .as_ref()
            .is_some_and(|queued| Self::is_file_render(&queued.action));
        if !preserve_file_queue {
            self.withdraw_queued_render();
        }
        if let Some(preview) = self.preview.take() {
            preview.stop();
        }
    }

    /// Stops the preview because a person asked: one whose sound was still being handed over
    /// says it was stopped, as a cancelled render does, since nothing was heard of it — unless
    /// the stop ended a take, which says so itself.
    pub(super) fn stop_preview_as_asked(&mut self) {
        let handing_over = self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.start() == PreviewStart::Starting);
        let ends_a_take = self.recorder.is_some();
        self.stop_preview();
        if handing_over && !ends_a_take {
            self.report(crate::speech::RENDER_STOPPED);
        }
    }

    /// Whether the device watch looks while a sound is still being handed over: only the gate's
    /// negative control, which shows its row would see the watch give up too soon, asks for it.
    #[cfg(not(feature = "gate"))]
    fn watches_the_device_while_handing_over(&self) -> bool {
        false
    }

    fn render_is_cancelling(&self) -> bool {
        self.render_job
            .as_ref()
            .is_some_and(RenderJob::is_cancelling)
    }

    fn cancel_active_render(&mut self) {
        let mut cancelled = None;
        if let Some(job) = &self.render_job {
            if !job.is_cancelling() {
                cancelled = self.pending_render.take();
                if cancelled
                    .as_ref()
                    .is_some_and(|action| !Self::is_file_render(action))
                {
                    self.completed_cancelled_status = None;
                }
                job.cancel();
            }
            self.pending_render = None;
            self.status = "Cancelling current render…".to_owned();
            // Work elsewhere has stopped already; the next frame says so.
            self.request_frame();
        }
        self.withdraw_queued_render();
        self.stop_preview();
        if cancelled.is_some() {
            self.cancelled_render = cancelled;
        }
    }

    fn shutdown_render_jobs(&mut self) {
        let jobs = [self.render_job.take(), self.draining_render.take()]
            .into_iter()
            .flatten()
            .collect();
        RenderJob::shutdown(jobs);
    }

    fn stop_transport(&mut self) {
        if self.queued_render.is_some() {
            self.withdraw_queued_render();
            self.stop_preview();
        } else if self.render_job.is_some() {
            if self
                .pending_render
                .as_ref()
                .is_some_and(Self::is_file_render)
            {
                let ended_take = self.recorder.is_some();
                self.stop_preview();
                if !ended_take && self.render_job.is_some() {
                    self.report("WAV export continues; explicit Cancel is required to stop it");
                }
            } else {
                self.cancel_active_render();
            }
        } else {
            self.stop_preview_as_asked();
        }
    }

    fn patch_base(&self) -> &Path {
        self.project_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|parent| !parent.as_os_str().is_empty())
            .or(self.project_base.as_deref())
            .unwrap_or_else(|| Path::new("."))
    }

    /// The sources the open document's references resolve against in the application: on the
    /// desktop the directory they are relative to, as always; in the browser, which has no
    /// directory, none but what is compiled in. A render there is given the loaded files instead,
    /// by `gather`, and the Keyboard reads the one it plays through `PatchReading`.
    fn instrument_sources(&self) -> std::sync::Arc<dyn InstrumentSources + Send + Sync> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.platform() == crate::platform::Platform::Desktop {
            return self.patch_base().shared();
        }
        MemorySources::default().shared()
    }

    /// The directory a sound the project names is found from; in the browser none, so each
    /// sound keeps the reference the project wrote, which is how its file was given.
    fn sound_base(&self) -> Option<&Path> {
        (self.platform() == crate::platform::Platform::Desktop).then(|| self.patch_base())
    }

    fn sync_beats_instrument(&mut self) {
        let track_index = self.roll.selected_track;
        let Some(source) = self
            .project
            .tracks
            .get(track_index)
            .and_then(|track| self.project.instruments.get(track.instrument))
            .and_then(|instrument| match &instrument.source {
                InstrumentSource::DrumKit { kit, .. } => Some(kit.clone()),
                InstrumentSource::Synth { .. } => None,
            })
        else {
            self.no_track_for_the_pads();
            return;
        };
        let binding = (track_index, source.clone());
        if self.platform().keeps_files_elsewhere() && !is_built_in(SourceKind::Kit, &source) {
            self.show_the_loaded_kit(binding);
            return;
        }
        if self.beats_binding.as_ref() == Some(&binding) || self.beats.has_unsaved_changes() {
            return;
        }
        match evil_render::load_drum_kit(&source, self.instrument_sources().as_ref()) {
            Ok(kit) => {
                let path = (!is_built_in(SourceKind::Kit, &source))
                    .then(|| self.patch_base().join(&source));
                self.beats.load_instrument(kit, path, track_index);
                self.status = format!("Pads linked to song track {:02}", track_index + 1);
            }
            Err(error) => self.report(crate::speech::pads::track_bank_not_loaded(
                &error.to_string(),
            )),
        }
        self.beats_binding = Some(binding);
    }

    fn save_beats_bank(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.save_the_bank_elsewhere();
            return;
        }
        if self.instrument_resolution_in_progress() {
            self.report_source_write_refusal("a bank");
            return;
        }
        if let Some(not_saved) = self.beats.save(self.dialogs.as_mut()) {
            self.report(not_saved);
        }
        self.link_saved_beats_bank();
    }

    fn link_saved_beats_bank(&mut self) {
        if self.instrument_resolution_in_progress() {
            return;
        }
        let Some((track_index, path)) = self.beats.take_saved_bank() else {
            return;
        };
        let Some(track_index) = track_index else {
            self.report(crate::speech::pads::bank_saved(&path, None));
            return;
        };
        let reference = portable_file_reference(&path, self.patch_base());
        let result = self
            .project
            .instrument_for_track_mut(track_index)
            .map_err(|error| error.to_string())
            .and_then(|instrument| match &mut instrument.source {
                InstrumentSource::DrumKit { kit, .. } => {
                    *kit = reference.clone();
                    Ok(())
                }
                InstrumentSource::Synth { .. } => {
                    Err("The linked track is no longer a drum instrument".to_owned())
                }
            });
        match result {
            Ok(()) => {
                self.beats_binding = Some((track_index, reference));
                self.sounds.remember(crate::instruments::Sound::file(
                    &path,
                    crate::instruments::SoundKind::Kit,
                ));
                self.dirty = true;
                self.report(crate::speech::pads::bank_saved(&path, Some(track_index)));
            }
            Err(error) => {
                self.report(crate::speech::pads::bank_saved_not_linked(&path, &error));
            }
        }
    }

    fn poll_instance(&mut self, context: &egui::Context) {
        for _ in 0..4 {
            let message = match &self.instance {
                Some(instance) => match instance.try_recv() {
                    Ok(message) => message,
                    Err(error) => {
                        self.status = format!("Could not receive launch request: {error}");
                        None
                    }
                },
                None => None,
            };
            let Some(options) = message else {
                break;
            };
            self.open_launch(options);
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
}

impl eframe::App for StudioApp {
    fn raw_input_hook(&mut self, context: &egui::Context, raw_input: &mut egui::RawInput) {
        self.take_up_carried_input(context, raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown_render_jobs();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.remembers_sounds() {
            self.sounds.save(storage);
        }
    }

    /// Before every frame, and when the window is hidden and a repaint was asked for. Only
    /// the window framework calls it, so a test never listens on a person's socket.
    #[cfg(all(feature = "harness", debug_assertions, unix))]
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.chat.listen_once(context);
        self.serve_control();
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::layout::within_the_safe_area(root, |root| self.draw(root));
    }
}

impl StudioApp {
    fn draw(&mut self, root: &mut egui::Ui) {
        let previous_base = self.patch_base().to_path_buf();
        crate::fingers::begin_frame(root.ctx());
        crate::layout::begin_frame(root);
        self.open_on_a_view();
        self.begin_project_frame();
        // Poll background renders, audio completion and incoming launch requests while idle.
        root.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));

        self.poll_render();
        // Before the frame's keys and clicks, so a question a settlement opens is already the
        // whole application for the input that arrived with it.
        self.poll_files();
        self.poll_the_section();
        self.poll_preview_start();
        self.begin_a_take_that_waits_for_its_song();
        self.say_a_long_render_goes_on(root.ctx().input(|input| input.time));
        self.poll_instance(root.ctx());
        self.poll_midi_input();
        self.sync_sound_drafts();
        #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
        if self.chat_panel(root.ctx()) {
            if self.chat.open {
                root.disable();
            }
        } else {
            self.dispatch_keys(root.ctx());
        }
        #[cfg(not(all(feature = "harness", debug_assertions, not(target_arch = "wasm32"))))]
        self.dispatch_keys(root.ctx());
        if self.question_holds_the_application() {
            // egui's modal keeps the pointer from what is behind it from the frame after it is
            // first drawn; in the frame a question opens, nothing behind it takes a click either.
            root.disable();
        }
        crate::controls::begin_frame(root.ctx(), self.document);
        if self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.is_finished())
        {
            self.preview = None;
        }
        self.stop_a_preview_nobody_hears(root.ctx().input(|input| input.time));
        self.bars(root);
        // A menu command can replace the document before its parameter fields are drawn.
        crate::controls::begin_frame(root.ctx(), self.document);
        self.status_bar(root);
        let covered = self.side_panel(root);
        if std::mem::replace(&mut self.side_panel_covers, covered) != covered {
            self.side_panel_covering_changed = true;
        }
        let taking_room = self.side_panel.map(|panel| (panel, covered));
        if std::mem::replace(&mut self.side_panel_took_room, taking_room) != taking_room {
            crate::layout::cut_the_press(root.ctx());
        }
        if self.view() != View::Pads {
            self.beats.stop();
        }
        if !matches!(self.view(), View::Synth | View::Keyboard) || self.project.tracks.is_empty() {
            self.leave_the_keyboard();
        }
        if matches!(self.view(), View::Synth | View::Keyboard | View::Pads)
            || self.recorder.is_some()
            || (self.view() == View::Mixer && self.preview.is_some())
        {
            root.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        // Set again as the lane is drawn.
        self.automation.editor.drawn = false;
        // The panels under the notes are drawn after the editor, because Tab follows the order
        // things are drawn in and the editor comes before them. So the editor leaves them the
        // height they took last frame, and a frame in which that changes asks for another.
        let whole = root.available_rect_before_wrap();
        let notes_shown = self.view() == View::Notes && !covered;
        let reserved = if notes_shown {
            self.height_under_the_notes
        } else {
            0.0
        };
        let mut above = whole;
        above.max.y = (whole.max.y - reserved).max(whole.min.y);
        if covered {
            self.play_the_covered_instrument(root);
        } else {
            // Under an id of its own: a panel shown or hidden above would otherwise shift every id
            // the editor's controls are given, and the control that showed it would lose the focus.
            root.scope_builder(
                egui::UiBuilder::new()
                    .scope_id(egui::Id::unique("editor"))
                    .max_rect(above),
                |root| {
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::new()
                                .fill(theme::BACKGROUND)
                                .inner_margin(crate::layout::of(root.ctx()).view_margin()),
                        )
                        .show(root, |ui| {
                            regions::group(ui, Region::Editor, |ui| self.editor(ui));
                        });
                },
            );
        }
        if notes_shown {
            let mut under = root.new_child(
                egui::UiBuilder::new()
                    .scope_id(egui::Id::unique("under-the-notes"))
                    .max_rect(whole),
            );
            self.note_bar(&mut under);
            self.automation_panel(&mut under);
            let taken = whole.height() - under.available_rect_before_wrap().height();
            if taken != self.height_under_the_notes {
                self.height_under_the_notes = taken;
                root.ctx().request_repaint();
            }
        }
        self.sync_sound_drafts();
        self.about_window(root.ctx());
        self.sound_browser(root.ctx());
        self.key_help_window(root.ctx());
        let question_drawn = self.question_window(root.ctx());
        self.recovery_window(root.ctx());
        if let Some(outcome) = self.recovery.take_outcome() {
            self.report(outcome);
        }
        self.give_focus_back_after_the_question(question_drawn);
        crate::layout::keep_the_focus(root.ctx(), self.shown_tab);
        #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
        self.chat.restore_focus(root.ctx());
        crate::accessibility::name_window(root.ctx());
        self.announcer.end_frame(root.ctx());
        regions::end_frame(root.ctx());
        crate::controls::escape_from_a_menu_goes_to_its_button(root.ctx());
        let has_focus = |widget: Option<egui::Id>| {
            widget.is_some_and(|widget| root.ctx().memory(|memory| memory.has_focus(widget)))
        };
        self.roll.had_focus = has_focus(self.roll.widget_id);
        self.remember_the_focus_in_the_side_panel(root.ctx());
        self.automation.editor.had_focus = has_focus(self.automation.editor.widget_id);
        self.song.had_focus = has_focus(self.song.widget_id);
        let parameter_was_held = self.parameter_gesture.is_some();
        self.parameter_gesture = crate::controls::project_gesture(root.ctx());
        if parameter_was_held && self.parameter_gesture.is_none() {
            self.history.end_gesture();
        }
        if let Some(start) = self.frame_start.take() {
            self.finish_project_frame(start, &previous_base);
        }
        self.say_the_completed_save();
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        if self.project.tracks.is_empty() && self.view() != View::Pads {
            ui.centered_and_justified(|ui| {
                if ui.button("+ Add a track to begin composing").clicked() {
                    self.add_track();
                }
            });
            return;
        }
        match self.view() {
            View::Song => self.song_view(ui),
            View::Notes => self.notes_view(ui),
            View::Mixer => {
                let meter = self
                    .preview
                    .as_ref()
                    .map_or(crate::preview_output::MeterSnapshot::default(), |preview| {
                        preview.meter()
                    });
                let channel_meters = self
                    .preview
                    .as_ref()
                    .map_or_else(Vec::new, |preview| preview.channel_meters());
                let outcome = mixer::mixer(
                    ui,
                    &mut self.project,
                    self.roll.selected_track,
                    &mut self.mixer,
                    &mut self.announcer,
                    meter,
                    &channel_meters,
                );
                self.mixer_outcome(outcome);
            }
            View::Synth => self.patch_lab_panel(ui),
            View::Keyboard => self.keyboard_panel(ui),
            View::Pads => self.pads_panel(ui, crate::beats::BeatsPage::show),
        }
    }

    /// The pads, `played` in their view or under a panel that covers it.
    fn pads_panel(
        &mut self,
        ui: &mut egui::Ui,
        played: impl FnOnce(
            &mut crate::beats::BeatsPage,
            &mut egui::Ui,
            crate::beats::Surroundings<'_>,
        ) -> crate::beats::Outcome,
    ) {
        self.sync_beats_instrument();
        let outcome = played(
            &mut self.beats,
            ui,
            crate::beats::Surroundings {
                tempo: self.project.tempo_bpm,
                dialogs: self.dialogs.as_mut(),
                announcer: &mut self.announcer,
                behind_a_popup: self.frame_began_behind_a_popup,
                output: self.live_output.as_mut(),
            },
        );
        if let Some(said) = outcome.said {
            self.report(said);
        }
        if let Some(command) = outcome.asked {
            self.bank_command(command);
        }
        self.link_saved_beats_bank();
        self.record_pad_hits(&outcome.hits);
    }

    /// A panel is in the view's place. What fingers and the pointer held on the instrument is let
    /// go; the letters, a device and the sustain are not on the screen, and play on.
    fn play_the_covered_instrument(&mut self, ui: &mut egui::Ui) {
        match self.view() {
            View::Synth | View::Keyboard if !self.project.tracks.is_empty() => {
                self.play_the_covered_keyboard(ui);
            }
            View::Pads => self.pads_panel(ui, crate::beats::BeatsPage::play_covered),
            _ => {}
        }
    }
}

/// The project track at a file's track index: through the import's record of where each
/// project track came from when there is one, else the index itself while it is in range.
fn track_position(
    file_index: usize,
    imported_track_indices: Option<&[usize]>,
    track_count: usize,
) -> Option<usize> {
    match imported_track_indices {
        Some(indices) => indices.iter().position(|&index| index == file_index),
        None => (file_index < track_count).then_some(file_index),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_queued_render() -> StudioApp {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.render_job = Some(RenderJob::cancelled_for_test());
        app.preview_project();
        assert!(app.queued_render.is_some());
        app
    }

    fn press_space(context: &egui::Context, app: &mut StudioApp) {
        let _ = crate::headless_frame::run(
            context,
            egui::RawInput {
                events: vec![
                    test_harness::press(egui::Key::Space, egui::Modifiers::NONE),
                    test_harness::release(egui::Key::Space),
                ],
                ..Default::default()
            },
            |ui| app.dispatch_keys(ui.ctx()),
        );
    }

    #[test]
    fn command_shift_z_redoes_without_first_undoing_another_edit() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.history
            .record(app.project.clone(), app.editor_selection(), None);
        app.project.name = "First edit".into();
        app.history
            .record(app.project.clone(), app.editor_selection(), None);
        app.project.name = "Second edit".into();
        app.undo();
        assert_eq!(app.project.name, "First edit");
        let modifiers = egui::Modifiers {
            command: true,
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        let _ = crate::headless_frame::run(
            &context,
            egui::RawInput {
                events: vec![
                    egui::Event::ModifiersChanged(modifiers),
                    egui::Event::Key {
                        key: egui::Key::Z,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    },
                ],
                ..Default::default()
            },
            |ui| app.dispatch_keys(ui.ctx()),
        );
        assert_eq!(app.project.name, "Second edit");
    }

    #[test]
    fn save_as_stays_clean_and_preserves_the_musical_undo_history() {
        let directory = tempfile::tempdir().unwrap();
        let old_base = directory.path().join("old");
        let new_base = directory.path().join("new");
        std::fs::create_dir(&old_base).unwrap();
        std::fs::create_dir(&new_base).unwrap();
        std::fs::write(
            old_base.join("lead.json"),
            evil_synth::Patch::default().to_json_pretty().unwrap(),
        )
        .unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project_path = Some(old_base.join("song.evil"));
        app.project.instruments[0].source = InstrumentSource::Synth {
            patch: "lead.json".into(),
        };
        app.history
            .record(app.project.clone(), app.editor_selection(), None);
        app.project.tracks[0]
            .notes
            .push(evil_project::Note::default());
        let previous = app.project.clone();
        let output = new_base.join("song.evil");
        app.save_to(output.clone());
        app.finish_project_frame(previous, &old_base);
        assert!(!app.dirty);
        assert_eq!(app.project, Project::load(&output).unwrap());
        app.undo();
        assert!(app.project.tracks[0].notes.is_empty());
        assert!(!app.history.can_undo(), "Save As must not add an undo step");
        assert!(
            evil_render::load_patch(app.project.instruments[0].patch().unwrap(), &new_base).is_ok()
        );
        app.redo();
        assert_eq!(app.project.tracks[0].notes.len(), 1);
        assert!(
            evil_render::load_patch(app.project.instruments[0].patch().unwrap(), &new_base).is_ok()
        );
    }

    #[test]
    fn save_during_a_take_ends_the_take_and_writes_it() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        let path = directory.path().join("song.evil");
        app.project_path = Some(path.clone());
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(64, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        let before = app.project.tracks[0].notes.len();
        app.save_project();
        assert!(app.recorder.is_none(), "Save ends the take");
        assert!(app.status.starts_with("Saved"), "{}", app.status);
        let written = Project::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(written.tracks[0].notes.len(), before + 1);
    }

    #[test]
    fn edits_in_the_save_frame_remain_undoable_and_post_save_edits_stay_dirty() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        let previous = app.project.clone();
        let base = app.patch_base().to_path_buf();
        app.project.name = "Before save".into();
        let path = directory.path().join("song.evil");
        app.save_to(path.clone());
        app.finish_project_frame(previous, &base);
        assert!(!app.dirty);
        app.undo();
        assert_eq!(app.project.name, "Untitled");
        app.redo();
        let previous = app.project.clone();
        app.finish_project_frame(previous, directory.path());

        let previous = app.project.clone();
        app.save_to(path.clone());
        app.project.name = "After save".into();
        app.finish_project_frame(previous, directory.path());
        assert!(app.dirty);
        assert_eq!(Project::load(&path).unwrap().name, "Before save");
        app.undo();
        assert_eq!(app.project.name, "Before save");
    }

    #[test]
    fn a_file_track_index_finds_the_project_track_past_the_tracks_the_import_dropped() {
        // A format-1 file whose track 0 held only the tempo and whose track 2 was a muted
        // track exported empty: the import kept file tracks 1, 3 and 4.
        let imported = [1, 3, 4];
        assert_eq!(track_position(3, Some(&imported), 3), Some(1));
        assert_eq!(track_position(4, Some(&imported), 3), Some(2));
        assert_eq!(
            track_position(0, Some(&imported), 3),
            None,
            "the tempo track was dropped"
        );
        assert_eq!(
            track_position(2, Some(&imported), 3),
            None,
            "the empty track was dropped"
        );
    }

    #[test]
    fn without_an_import_the_project_order_is_the_file_order() {
        assert_eq!(track_position(0, None, 2), Some(0));
        assert_eq!(track_position(1, None, 2), Some(1));
        assert_eq!(track_position(2, None, 2), None);
    }

    #[test]
    fn portable_references_work_with_relative_project_paths() {
        let base = Path::new("target/portable-reference");
        let path = std::path::absolute(base)
            .unwrap()
            .join("maxwell-kit.evilkit");
        assert_eq!(portable_file_reference(&path, base), "maxwell-kit.evilkit");
    }

    #[test]
    fn render_job_export_snapshot_survives_save_as_and_track_reordering() {
        let directory = tempfile::tempdir().unwrap();
        let old_base = directory.path().join("old");
        let new_base = directory.path().join("new");
        let exports = directory.path().join("exports");
        std::fs::create_dir(&old_base).unwrap();
        std::fs::create_dir(&new_base).unwrap();
        std::fs::create_dir(&exports).unwrap();
        let patch_path = old_base.join("shared.json");
        std::fs::write(
            &patch_path,
            evil_synth::Patch::default().to_json_pretty().unwrap(),
        )
        .unwrap();

        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project_path = Some(old_base.join("song.evil"));
        app.project.instruments[0].source = InstrumentSource::Synth {
            patch: "shared.json".to_owned(),
        };
        app.project.tracks[0].name = "First".to_owned();
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        app.project
            .add_track(Track {
                name: "Second".to_owned(),
                notes: vec![evil_project::Note {
                    pitch: 72,
                    ..evil_project::Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let expected_project = app.project.clone();
        for (track_index, name) in [(0, "first"), (1, "second")] {
            let expected = evil_render::render_project_scoped(
                &expected_project,
                &old_base,
                evil_render::RenderScope::Track { track_index },
            )
            .unwrap();
            expected
                .sound
                .write_wav(directory.path().join(format!("expected-{name}.wav")))
                .unwrap();
        }

        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        app.start_wav_export_plan(exports.clone(), plan);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.instrument_resolution_in_progress() && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(!app.instrument_resolution_in_progress());
        std::fs::remove_file(patch_path).unwrap();
        app.save_to(new_base.join("song.evil"));
        app.project.move_track(0, 1).unwrap();
        app.project.tracks[0].notes[0].pitch = 80;
        app.project.tracks[1].notes[0].pitch = 84;

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(
            app.render_job.is_none(),
            "export did not finish: {}",
            app.status
        );
        for (file_name, name) in [("01-first.wav", "first"), ("02-second.wav", "second")] {
            assert_eq!(
                std::fs::read(exports.join(file_name)).unwrap(),
                std::fs::read(directory.path().join(format!("expected-{name}.wav"))).unwrap()
            );
        }
    }

    #[test]
    fn render_job_stop_then_play_queues_until_the_cancelled_worker_drains() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.show_about = false;
        app.project.tracks[0].notes = vec![evil_project::Note {
            duration_ticks: 50_000,
            ..evil_project::Note::default()
        }];
        let owner = app.render_owner.clone();
        let gate = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let first_worker = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (entered_sender, entered_receiver) = std::sync::mpsc::channel();
        let gate_for_hook = gate.clone();
        let first_worker_for_hook = first_worker.clone();
        owner.set_worker_test_hook(move || {
            if !first_worker_for_hook.swap(true, std::sync::atomic::Ordering::AcqRel) {
                entered_sender.send(()).unwrap();
                let (lock, condition) = &*gate_for_hook;
                let mut allowed = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                while !*allowed {
                    allowed = condition
                        .wait(allowed)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            }
        });
        press_space(&context, &mut app);
        entered_receiver.recv().unwrap();
        assert_eq!(owner.worker_count(), 1);
        press_space(&context, &mut app);
        app.project.tracks[0].notes[0].duration_ticks = 480;
        press_space(&context, &mut app);
        assert!(app.queued_render.is_some());
        assert_eq!(owner.worker_count(), 1);
        assert!(app.status.contains("Cancelling"));

        let (lock, condition) = &*gate;
        *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        condition.notify_all();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while (app.render_job.is_some()
            || app.draining_render.is_some()
            || app.queued_render.is_some())
            && std::time::Instant::now() < deadline
        {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(app.queued_render.is_none());
        assert!(app.render_job.is_none());
        assert!(app.draining_render.is_none());
        assert_eq!(owner.worker_count(), 0);
        assert!(!app.status.contains("Already rendering"));

        app.project.tracks[0].notes[0].duration_ticks = 50_000;
        app.preview_project();
        drop(app);
        let retirement_deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while owner.worker_count() != 0 && std::time::Instant::now() < retirement_deadline {
            std::thread::yield_now();
        }
        assert_eq!(owner.worker_count(), 0);
    }

    #[test]
    fn render_job_cancel_drain_capacity_is_one_active_plus_one_draining() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.show_about = false;
        app.project.tracks[0].notes = vec![evil_project::Note {
            duration_ticks: 50_000,
            ..evil_project::Note::default()
        }];
        for _ in 0..15 {
            app.project
                .add_track(Track {
                    notes: vec![evil_project::Note {
                        duration_ticks: 50_000,
                        ..evil_project::Note::default()
                    }],
                    ..Track::default()
                })
                .unwrap();
        }
        let owner = app.render_owner.clone();
        let gate = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let first_result = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (entered_sender, entered_receiver) = std::sync::mpsc::channel();
        let gate_for_hook = gate.clone();
        let first_result_for_hook = first_result.clone();
        owner.set_result_test_hook(move || {
            if !first_result_for_hook.swap(true, std::sync::atomic::Ordering::AcqRel) {
                entered_sender.send(()).unwrap();
                let (lock, condition) = &*gate_for_hook;
                let mut allowed = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                while !*allowed {
                    allowed = condition
                        .wait(allowed)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            }
        });
        press_space(&context, &mut app);
        press_space(&context, &mut app);
        press_space(&context, &mut app);
        assert!(app.queued_render.is_some());
        entered_receiver.recv().unwrap();
        app.render_job.as_ref().unwrap().expire_cancellation_grace();
        app.poll_render();
        assert!(app.render_job.is_some());
        assert!(app.draining_render.is_some());
        assert!(owner.worker_count() <= 2);
        let (lock, condition) = &*gate;
        *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        condition.notify_all();

        for track in &mut app.project.tracks {
            track.notes[0].duration_ticks = 480;
        }
        press_space(&context, &mut app);
        press_space(&context, &mut app);
        assert!(app.queued_render.is_some());
        assert!(owner.worker_count() <= 2);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while (app.render_job.is_some()
            || app.draining_render.is_some()
            || app.queued_render.is_some())
            && std::time::Instant::now() < deadline
        {
            app.poll_render();
            assert!(owner.worker_count() <= 2);
            std::thread::yield_now();
        }
        assert!(app.queued_render.is_none());
        assert_eq!(
            owner.worker_count(),
            0,
            "status={} active={} draining={} queued={}",
            app.status,
            app.render_job.is_some(),
            app.draining_render.is_some(),
            app.queued_render.is_some()
        );
    }

    #[test]
    fn render_job_cancelled_publisher_detaches_and_queued_preview_starts() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("publisher.wav");
        std::fs::write(&output, b"original").unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note {
            duration_ticks: 50_000,
            ..evil_project::Note::default()
        }];
        let owner = app.render_owner.clone();
        let gate = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let gate_for_hook = gate.clone();
        let (entered_sender, entered_receiver) = std::sync::mpsc::channel();
        owner.set_publication_test_hook(&output, move |_, point| {
            if point == crate::render_job::PublicationTestPoint::BeforeWrite {
                entered_sender.send(()).unwrap();
                let (lock, condition) = &*gate_for_hook;
                let mut allowed = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                while !*allowed {
                    allowed = condition
                        .wait(allowed)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
            }
        });
        app.start_render(PendingRender::Wav(output));
        entered_receiver.recv().unwrap();
        app.cancel_active_render();
        app.preview_project();
        app.render_job.as_ref().unwrap().expire_cancellation_grace();

        app.poll_render();

        assert!(app.render_job.is_some());
        assert!(app.draining_render.is_some());
        assert!(owner.worker_count() <= 2);
        let (lock, condition) = &*gate;
        *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        condition.notify_all();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while (app.render_job.is_some() || app.draining_render.is_some())
            && std::time::Instant::now() < deadline
        {
            app.poll_render();
            std::thread::yield_now();
        }
        assert_eq!(owner.worker_count(), 0);
    }

    #[test]
    fn render_job_toolbar_restart_preserves_a_recorder_created_while_queued() {
        let tracks = vec![
            vec![evil_project::Note {
                duration_ticks: 50_000,
                ..evil_project::Note::default()
            }];
            16
        ];
        let track_notes: Vec<_> = tracks.iter().map(Vec::as_slice).collect();
        let project = test_harness::project_with(&track_notes);
        let mut harness = test_harness::Harness::new(project);
        let labels: Vec<_> = harness
            .nodes()
            .into_iter()
            .filter_map(|node| node.label().map(str::to_owned))
            .collect();
        assert!(
            labels.iter().any(|label| label == "Play"),
            "available controls: {labels:?}"
        );
        let play_node = harness.node("Play").0;
        harness.action(play_node, eframe::egui::accesskit::Action::Click, None);
        let owner = harness.app.render_owner.clone();
        assert_eq!(owner.worker_count(), 1);
        harness.run(vec![]);
        assert!(harness.app.render_job.is_some(), "{}", harness.app.status);
        harness.toolbar_click_without_polling(play_node);
        assert!(harness.app.render_is_cancelling());
        harness.toolbar_click_without_polling(play_node);
        assert!(
            harness.app.queued_render.is_some(),
            "status={} cancelling={} workers={}",
            harness.app.status,
            harness.app.render_is_cancelling(),
            owner.worker_count()
        );

        for track in &mut harness.app.project.tracks {
            track.notes[0].duration_ticks = 480;
        }
        harness
            .app
            .toggle_recording(crate::platform::Platform::Desktop);
        assert!(harness.app.recorder.is_some());
        assert!(harness.app.queued_render.is_some());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while (harness.app.render_job.is_some() || harness.app.queued_render.is_some())
            && std::time::Instant::now() < deadline
        {
            harness.run(vec![]);
        }
        assert!(harness.app.recorder.is_some());
        assert_eq!(owner.worker_count(), 0);
    }

    #[test]
    fn render_job_file_export_teardown_requires_explicit_cancel_and_reports_progress() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note {
            duration_ticks: 50_000,
            ..evil_project::Note::default()
        }];
        app.project
            .add_track(Track {
                name: "Second".to_owned(),
                notes: vec![evil_project::Note {
                    duration_ticks: 50_000,
                    ..evil_project::Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        app.start_wav_export_plan(directory.path().to_path_buf(), plan);
        app.stop_preview();
        assert!(!app.render_is_cancelling());
        app.preview_project();
        assert!(!app.render_is_cancelling());
        assert!(app.queued_render.is_none());
        assert!(app.status.contains("WAV export in progress"));

        app.cancel_active_render();
        assert_eq!(
            app.transport_state().playing,
            crate::speech::PlayingState::Cancelling
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(app.status.contains("0 of 2"), "{}", app.status);
        assert!(app.status.contains("01-track-1.wav"), "{}", app.status);
        assert_eq!(
            app.transport_state().playing,
            crate::speech::PlayingState::Stopped
        );
    }

    #[test]
    fn render_job_file_export_refusal_does_not_commit_active_take() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note {
            duration_ticks: 50_000,
            ..evil_project::Note::default()
        }];
        app.start_render(PendingRender::Wav(directory.path().join("active.wav")));
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(60, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.preview_project();
        assert!(app.recorder.is_some());
        assert!(app.status.contains("WAV export in progress"));
    }

    #[test]
    fn render_job_queued_actions_are_withdrawn_by_stop_and_document_or_transport_changes() {
        let directory = tempfile::tempdir().unwrap();
        let project_path = directory.path().join("open.evil");
        Project::new("Open").save(&project_path).unwrap();
        let mut midi_project = Project::new("MIDI");
        midi_project
            .add_track(Track {
                notes: vec![evil_project::Note::default()],
                ..Track::default()
            })
            .unwrap();
        let midi_path = directory.path().join("import.mid");
        evil_exports::export_native_project_to_path(&midi_project, directory.path(), &midi_path)
            .unwrap();

        for operation in ["new", "transport", "open", "midi"] {
            let mut app = app_with_queued_render();
            app.recording_commit_status = Some("old recording".to_owned());
            match operation {
                "new" => app.new_project(),
                "transport" => app.stop_preview(),
                "open" => app.open_project_path(&project_path),
                "midi" => app.import_midi_path(&midi_path),
                _ => unreachable!(),
            }
            assert!(app.queued_render.is_none(), "{operation}");
            assert!(
                app.render_job.is_some(),
                "{operation} retained cleanup only"
            );
            app.poll_render();
            assert!(!app.status.contains("old recording"), "{operation}");
        }

        let context = egui::Context::default();
        let mut app = app_with_queued_render();
        press_space(&context, &mut app);
        assert!(app.queued_render.is_none());
        assert_eq!(app.status, "Stopped");
    }

    #[test]
    fn render_job_queued_wav_withdrawal_reports_output_and_commits_recording() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("queued.wav");
        let mut app = app_with_queued_render();
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(60, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.start_render(PendingRender::Wav(output.clone()));
        assert!(app.recorder.is_none());
        app.stop_transport();
        assert!(app.queued_render.is_none());
        assert!(app.status.contains("Withdrew queued WAV export"));
        assert!(app.status.contains("queued.wav"));
        assert_eq!(app.project.tracks[0].notes.len(), 1);
    }

    #[test]
    fn render_job_queued_file_refuses_preview_but_recording_continues_independently() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("queued-refusal.wav");
        let mut app = app_with_queued_render();
        let accepted = app.accept_render(PendingRender::Wav(output));
        app.queued_render = Some(accepted);

        app.preview_project();
        assert!(app.queued_render.is_some());
        assert!(app.status.contains("WAV export in progress"));

        app.toggle_recording(crate::platform::Platform::Desktop);
        assert!(app.queued_render.is_some());
        assert!(app.recorder.is_some());
        assert!(app.status.contains("independent recording clock"));
    }

    #[test]
    fn render_job_document_replacement_withdraws_queued_wav() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("document.wav");
        let mut app = app_with_queued_render();
        let accepted = app.accept_render(PendingRender::Wav(output));
        app.queued_render = Some(accepted);
        assert!(app.instrument_resolution_in_progress());
        app.new_project();
        assert!(app.queued_render.is_none());
        assert!(!app.instrument_resolution_in_progress());
        assert!(!app.status.contains("requested action queued"));
    }

    #[test]
    fn render_job_failed_document_open_preserves_queued_wav_and_current_document() {
        let directory = tempfile::tempdir().unwrap();
        let mut app = app_with_queued_render();
        let accepted = app.accept_render(PendingRender::Wav(directory.path().join("queued.wav")));
        app.queued_render = Some(accepted);
        app.completed_cancelled_status = Some("Published old-export.wav".to_owned());
        let project = app.project.clone();

        app.open_project_path(&directory.path().join("missing.evil"));

        assert!(app.queued_render.is_some());
        assert_eq!(app.project, project);
        assert!(app.completed_cancelled_status.is_some());
        assert!(app.status.contains("Could not open missing.evil"));
    }

    #[test]
    fn render_job_incidental_loop_sound_and_undo_edits_preserve_queued_wav() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("queued-loop.wav");
        let mut project = test_harness::project_with(&[&[evil_project::Note::default()]]);
        let pattern = project
            .add_pattern(evil_project::Pattern {
                length_ticks: 480,
                notes: vec![evil_project::Note::default()],
                ..evil_project::Pattern::default()
            })
            .unwrap();
        project
            .add_part(
                0,
                evil_project::Part {
                    pattern,
                    start_tick: 0,
                    length_ticks: 480,
                },
            )
            .unwrap();
        let mut harness = test_harness::Harness::new(project);
        harness.app.render_job = Some(RenderJob::cancelled_for_test());
        harness.app.preview_project();
        let accepted = harness
            .app
            .accept_render(PendingRender::Wav(output.clone()));
        harness.app.queued_render = Some(accepted);
        harness.app.completed_cancelled_status = Some("stale queued outcome".to_owned());
        harness.app.status = "Cancelling current render; requested action queued…".to_owned();
        harness.app.roll.select_part(0, Some(0));
        assert!(harness.app.instrument_resolution_in_progress());

        harness
            .app
            .run_song_command(crate::arranger::edits::SongCommand::LoopPart);

        assert!(harness.app.queued_render.is_some());
        assert!(harness.app.completed_cancelled_status.is_some());
        assert!(harness.app.instrument_resolution_in_progress());
        assert!(!harness.app.status.contains("Withdrew queued WAV"));
        harness.app.status = "Cancelling current render; requested action queued…".to_owned();
        harness.app.stop_preview();
        assert!(harness.app.status.contains("requested action queued"));

        harness.app.cycle_sound(false);
        assert!(harness.app.queued_render.is_some());
        assert!(harness.app.instrument_resolution_in_progress());

        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(64, 100, 0, &harness.app.project);
        harness.app.recorder = Some(recorder);
        harness.app.recording_started_at = Some(std::time::Instant::now());
        harness.app.undo();
        assert!(harness.app.queued_render.is_some());
        assert!(harness.app.instrument_resolution_in_progress());
    }

    #[test]
    fn render_job_file_export_commits_an_empty_before_take_project_before_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.project.tracks[0].notes.is_empty());
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(60, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.start_render(PendingRender::Wav(directory.path().join("take.wav")));
        assert!(app.recorder.is_none());
        assert_eq!(app.project.tracks[0].notes.len(), 1);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let rendered = loop {
            if let Some(result) = app.render_job.as_mut().and_then(RenderJob::try_finish) {
                break result.unwrap();
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(rendered.note_count, 1);
        assert!(rendered.published);

        app.render_job = None;
        app.pending_render = None;
        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        app.project.tracks[0].notes.clear();
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(64, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.start_wav_export_plan(directory.path().to_path_buf(), plan);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let rendered = loop {
            if let Some(result) = app.render_job.as_mut().and_then(RenderJob::try_finish) {
                break result.unwrap();
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(rendered.note_count, 1);
    }

    #[test]
    fn render_job_document_result_does_not_repeat_announced_export_outcome() {
        let directory = tempfile::tempdir().unwrap();
        let project_path = directory.path().join("opened.evil");
        Project::new("Opened").save(&project_path).unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        app.preview_project();
        app.completed_cancelled_status = Some("Published old-export.wav".to_owned());

        app.open_project_path(&project_path);

        assert!(app.completed_cancelled_status.is_none());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(
            app.status.starts_with("Opened opened.evil"),
            "{}",
            app.status
        );
        assert!(!app.status.contains("old-export.wav"), "{}", app.status);
    }

    #[test]
    fn render_job_document_replacement_clears_status_with_only_draining_worker() {
        let directory = tempfile::tempdir().unwrap();
        let project_path = directory.path().join("opened.evil");
        Project::new("Opened").save(&project_path).unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.draining_render = Some(RenderJob::cancelled_for_test());
        app.completed_cancelled_status = Some("Published old-export.wav".to_owned());

        app.open_project_path(&project_path);

        assert!(app.completed_cancelled_status.is_none());
        assert!(app.status.starts_with("Opened opened.evil"));
    }

    #[test]
    fn render_job_space_and_toolbar_clear_completed_nonfile_outcomes() {
        for toolbar in [false, true] {
            let mut harness = test_harness::Harness::new(test_harness::project_with(&[&[
                evil_project::Note::default(),
            ]]));
            harness.app.preview_project();
            harness.app.completed_cancelled_status = Some("Published old-export.wav".to_owned());
            if toolbar {
                harness.run(vec![]);
                let cancel = harness.node("Cancel the work").0;
                harness.toolbar_click_without_polling(cancel);
            } else {
                harness.run(vec![
                    test_harness::press(egui::Key::Space, egui::Modifiers::NONE),
                    test_harness::release(egui::Key::Space),
                ]);
            }
            assert!(
                harness.app.completed_cancelled_status.is_none(),
                "{toolbar}"
            );
        }
    }

    #[test]
    fn render_job_next_batch_stem_preserves_a_recorder_created_between_jobs() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        app.project
            .add_track(Track {
                name: "Second".to_owned(),
                notes: vec![evil_project::Note::default()],
                ..Track::default()
            })
            .unwrap();
        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        let first = directory.path().join(&plan.exports[0].file_name);
        app.start_wav_export_plan(directory.path().to_path_buf(), plan);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !first.exists() && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(first.exists());
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(64, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.poll_render();
            if matches!(
                &app.pending_render,
                Some(PendingRender::WavExport { queue, .. }) if queue.completed == 1
            ) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "next stem did not start"
            );
            std::thread::yield_now();
        }
        assert!(app.recorder.is_some());
        app.cancel_active_render();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
    }

    #[test]
    fn render_job_deferred_preview_drain_preserves_unrelated_later_status() {
        for status in ["Opened later.evil, 1 track.", "Previewing a later render"] {
            let context = egui::Context::default();
            let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
            app.render_job = Some(RenderJob::cancelled_for_test());
            app.cancelled_render = Some(PendingRender::Preview {
                start_tick: 0,
                end_tick: None,
                repeat: false,
                arrangement: 0,
            });
            app.status = status.to_owned();
            app.poll_render();
            assert_eq!(app.status, status);
            assert!(app.completed_cancelled_status.is_none());
        }
    }

    #[test]
    fn render_job_empty_project_take_then_immediate_play_commits_before_preview() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.project.tracks[0].notes.is_empty());
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(60, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.preview_project();
        assert!(app.recorder.is_none());
        assert_eq!(app.project.tracks[0].notes.len(), 1);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let rendered = loop {
            if let Some(result) = app.render_job.as_mut().and_then(RenderJob::try_finish) {
                break result.unwrap();
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(rendered.note_count, 1);
    }

    #[test]
    fn render_job_resample_commits_active_take_before_snapshot() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(60, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.start_render(PendingRender::Resample {
            into: Box::new(ResampleFor::draft(&mut PatchLab::new_preset(0))),
            start_tick: 0,
            end_tick: Some(480),
        });
        assert!(app.recorder.is_none());
        assert_eq!(app.project.tracks[0].notes.len(), 1);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let rendered = loop {
            if let Some(result) = app.render_job.as_mut().and_then(RenderJob::try_finish) {
                break result.unwrap();
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(rendered.note_count, 1);
    }

    #[test]
    fn render_job_space_ends_take_without_cancelling_file_export() {
        for recording in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let output = directory.path().join("transport.wav");
            let context = egui::Context::default();
            let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
            app.project.tracks[0].notes = vec![evil_project::Note::default()];
            app.start_render(PendingRender::Wav(output.clone()));
            if recording {
                let mut recorder = crate::recording::Recorder::new(
                    crate::recording::RecordingTarget::Track(0),
                    0,
                    1_920,
                    None,
                );
                recorder.hit(64, 100, 0, &app.project);
                app.recorder = Some(recorder);
                app.recording_started_at = Some(std::time::Instant::now());
            }

            press_space(&context, &mut app);

            assert!(app.render_job.is_some());
            assert!(!app.render_is_cancelling());
            assert!(app.recorder.is_none());
            if recording {
                assert!(app.status.contains("Recorded 1 note"), "{}", app.status);
            } else {
                assert!(app.status.contains("export continues"), "{}", app.status);
                assert!(app.status.contains("explicit Cancel"), "{}", app.status);
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while app.render_job.is_some() && std::time::Instant::now() < deadline {
                app.poll_render();
                std::thread::yield_now();
            }
            assert!(output.exists());
            assert_eq!(
                app.project.tracks[0].notes.len(),
                if recording { 2 } else { 1 }
            );
        }
    }

    #[test]
    fn render_job_stop_preserves_recording_commit_status() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        app.preview_project();
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            1_920,
            None,
        );
        recorder.hit(64, 100, 0, &app.project);
        app.recorder = Some(recorder);
        app.recording_started_at = Some(std::time::Instant::now());
        app.finish_recording();
        assert!(app.status.contains("Recorded 1 note"));
        app.cancel_active_render();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(app.status.contains("Recorded 1 note"), "{}", app.status);
    }

    #[test]
    fn render_job_two_cancelled_exports_keep_distinct_outcomes_in_both_orders() {
        for first_publishes in [true, false] {
            let directory = tempfile::tempdir().unwrap();
            let first = directory.path().join("first.wav");
            let second = directory.path().join("second.wav");
            let context = egui::Context::default();
            let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
            let gate =
                std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
            let first_worker = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (entered_sender, entered_receiver) = std::sync::mpsc::channel();
            let gate_for_hook = gate.clone();
            let first_worker_for_hook = first_worker.clone();
            app.render_owner.set_result_test_hook(move || {
                if !first_worker_for_hook.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    entered_sender.send(()).unwrap();
                    let (lock, condition) = &*gate_for_hook;
                    let mut allowed = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    while !*allowed {
                        allowed = condition
                            .wait(allowed)
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                    }
                }
            });
            app.project.tracks[0].notes = vec![evil_project::Note {
                duration_ticks: if first_publishes { 480 } else { 50_000 },
                ..evil_project::Note::default()
            }];
            app.start_render(PendingRender::Wav(first.clone()));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            if first_publishes {
                while !first.exists() && std::time::Instant::now() < deadline {
                    std::thread::yield_now();
                }
                assert!(first.exists());
            }
            app.cancel_active_render();
            app.project.tracks[0].notes[0].duration_ticks =
                if first_publishes { 50_000 } else { 480 };
            app.start_render(PendingRender::Wav(second.clone()));
            entered_receiver.recv().unwrap();
            app.render_job.as_ref().unwrap().expire_cancellation_grace();
            app.poll_render();
            assert!(app.draining_render.is_some());

            if first_publishes {
                let (lock, condition) = &*gate;
                *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
                condition.notify_all();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while app.draining_render.is_some() && std::time::Instant::now() < deadline {
                    app.poll_render();
                    std::thread::yield_now();
                }
                assert!(app.draining_render.is_none());
                assert!(app.render_job.is_some());
                app.cancel_active_render();
            } else {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while !second.exists() && std::time::Instant::now() < deadline {
                    std::thread::yield_now();
                }
                assert!(second.exists());
                app.cancel_active_render();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while app.render_job.is_some() && std::time::Instant::now() < deadline {
                    app.poll_render();
                    std::thread::yield_now();
                }
                assert!(app.render_job.is_none());
                assert!(app.draining_render.is_some());
                let (lock, condition) = &*gate;
                *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
                condition.notify_all();
            }

            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while (app.render_job.is_some() || app.draining_render.is_some())
                && std::time::Instant::now() < deadline
            {
                app.poll_render();
                std::thread::yield_now();
            }
            assert!(app.status.contains("first.wav"), "{}", app.status);
            assert!(app.status.contains("second.wav"), "{}", app.status);
            assert_eq!(first.exists(), first_publishes);
            assert_eq!(second.exists(), !first_publishes);
            let (published, cancelled) = if first_publishes {
                (&first, &second)
            } else {
                (&second, &first)
            };
            let published_outcome = format!("Published WAV export to {}", published.display());
            let cancelled_outcome = format!("Cancelled WAV export to {}", cancelled.display());
            assert!(app.status.contains(&published_outcome), "{}", app.status);
            assert!(app.status.contains(&cancelled_outcome), "{}", app.status);
        }
    }

    #[test]
    fn render_job_fail_fast_resolution_names_source_not_valid_output() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        let missing = app
            .project
            .add_instrument(Instrument::synth("Missing", "missing.json"))
            .unwrap();
        app.project
            .add_track(Track {
                instrument: missing,
                notes: vec![evil_project::Note::default()],
                ..Track::default()
            })
            .unwrap();
        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        app.start_wav_export_plan(directory.path().to_path_buf(), plan);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.render_job.is_some() && std::time::Instant::now() < deadline {
            app.poll_render();
            std::thread::yield_now();
        }
        assert!(app.status.contains("before any output"), "{}", app.status);
        assert!(app.status.contains("missing.json"), "{}", app.status);
        assert!(!app.status.contains("01-track-1.wav"), "{}", app.status);
        assert!(!directory.path().join("01-track-1.wav").exists());
    }

    #[test]
    fn render_job_cancel_after_publication_counts_completed_file_and_cancels_only_remainder() {
        let directory = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project.tracks[0].notes = vec![evil_project::Note::default()];
        app.project
            .add_track(Track {
                name: "Second".to_owned(),
                notes: vec![evil_project::Note::default()],
                ..Track::default()
            })
            .unwrap();
        let plan = evil_render::stem_export_plan(&app.project, None).unwrap();
        app.start_wav_export_plan(directory.path().to_path_buf(), plan);
        let first = directory.path().join("01-track-1.wav");
        // Polling would start the second stem before we can cancel the batch.
        app.render_job.as_mut().unwrap().join_worker_for_test();
        assert!(first.exists());
        app.cancel_active_render();
        app.stop_preview();
        app.preview_project();
        assert!(app.cancelled_render.is_some());
        app.poll_render();
        app.render_job.as_mut().unwrap().join_worker_for_test();
        app.poll_render();
        assert!(app.render_job.is_none());
        assert!(app.draining_render.is_none());
        assert!(app.status.contains("Published"), "{}", app.status);
        assert!(app.status.contains("1 of 2"), "{}", app.status);
        assert!(!directory.path().join("02-second.wav").exists());
    }

    #[test]
    fn render_job_resolution_blocks_shared_bank_shortcut_writes() {
        let directory = tempfile::tempdir().unwrap();
        let bank_path = directory.path().join("shared.evilkit");
        let bank = evil_beats::maxwell_kit().unwrap();
        std::fs::write(&bank_path, bank.to_json().unwrap()).unwrap();
        let original = std::fs::read(&bank_path).unwrap();
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.project_path = Some(directory.path().join("song.evil"));
        app.project.instruments[0].source = InstrumentSource::DrumKit {
            kit: "shared.evilkit".to_owned(),
            base_note: 36,
        };
        let shared = app
            .project
            .add_instrument(Instrument::drum_kit("Also shared", "shared.evilkit"))
            .unwrap();
        app.project
            .add_track(Track {
                instrument: shared,
                notes: vec![evil_project::Note {
                    pitch: 36,
                    ..evil_project::Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let project = app.project.clone();
        app.select_view(View::Pads);
        app.render_job = Some(RenderJob::resolving_for_test());

        app.save_beats_bank();

        assert_eq!(std::fs::read(&bank_path).unwrap(), original);
        assert_eq!(app.project, project);
        assert!(app.status.contains("instrument resolution"));

        app.render_job = Some(RenderJob::cancelled_for_test());
        app.preview_project();
        assert!(app.queued_render.is_some());
        assert!(!app.render_job.as_ref().is_some_and(RenderJob::is_resolving));
        assert!(app.instrument_resolution_in_progress());
        app.save_beats_bank();
        assert_eq!(std::fs::read(&bank_path).unwrap(), original);
        assert_eq!(app.project, project);
        assert!(app.status.contains("Wait for render instrument resolution"));
    }

    #[test]
    fn render_job_subprocess_exit_cleanup() {
        const FIXTURE_DIRECTORY: &str = "MIDI_EVIL_EXIT_FIXTURE_DIRECTORY";
        if let Some(directory) = std::env::var_os(FIXTURE_DIRECTORY) {
            let context = egui::Context::default();
            let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
            app.project.tracks[0].notes = vec![evil_project::Note {
                duration_ticks: 50_000,
                ..evil_project::Note::default()
            }];
            let output = std::path::PathBuf::from(directory).join("shutdown.wav");
            app.start_render(PendingRender::Wav(output));
            app.shutdown_render_jobs();
            return;
        }

        let directory = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("app::tests::render_job_subprocess_exit_cleanup")
            .arg("--nocapture")
            .env(FIXTURE_DIRECTORY, directory.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let leftovers: Vec<_> = std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with(".midi-evil-"))
            })
            .collect();
        assert!(leftovers.is_empty(), "shutdown leftovers: {leftovers:?}");
    }
}
