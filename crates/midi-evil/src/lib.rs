//! MIDI Evil, the workstation, as a library: the desktop binary is a `main` that calls
//! `run_native`, and a browser build constructs `StudioApp` itself and asks it, after each
//! frame, what the frame says. The public surface is that constructor, that question and the
//! types they name; every module stays private to the crate.

mod accessibility;
mod announcer;
mod app;
mod arranger;
mod art;
mod automation;
mod beats;
mod beats_player;
mod controls;
mod cursor_keeper;
mod custom_editors;
#[cfg(not(target_arch = "wasm32"))]
mod desktop_midi;
mod dialogs;
mod effect_ui;
mod escape;
mod file_names;
mod files_elsewhere;
mod fingers;
#[cfg(test)]
mod headless_frame;
mod history;
mod instance;
mod instruments;
mod key_help;
mod keyboard;
mod lane;
mod launch;
mod layout;
mod live_output;
mod live_player;
mod live_sound;
mod midi_input;
mod midi_ports;
mod mixer;
mod mixer_automation;
mod note_sources;
mod patch_lab;
mod piano_roll;
mod platform;
#[cfg(not(target_arch = "wasm32"))]
mod preview;
mod preview_meter;
mod preview_output;
mod recording;
mod recovery;
mod regions;
mod render_elsewhere;
mod render_job;
#[cfg(not(target_arch = "wasm32"))]
mod sample_recorder;
#[cfg(target_arch = "wasm32")]
#[path = "sample_recorder_unavailable.rs"]
mod sample_recorder;
mod speech;
mod spoken;
mod theme;
mod transport;
mod worker_conversation;
mod workspace;

#[cfg(feature = "gate")]
pub use app::FilesBroken;
pub use app::StudioApp;
pub use dialogs::Dialogs;
pub use evil_render::RenderProgress;
pub use evil_synth::{ChannelMeter, StereoSound};
pub use files_elsewhere::{
    AbandonedWrite, FileKind, FileStamp, FilesElsewhere, HeldFile, IMPORT_LIMIT_BYTES,
    IMPORT_TRACK_LIMIT, InspectHandle, Inspected, LIVE_BANK_SAMPLE_LIMIT_BYTES,
    LIVE_SAMPLE_LIMIT_BYTES, LOADED_LIMIT_BYTES, LOADED_PICK_LIMIT, OPEN_LIMIT_BYTES, PickHandle,
    Picked, RECOVER_LIMIT_BYTES, RECOVER_LIMIT_FRAMES, ReadAnswer, ReadHandle, SaveAnswer,
    SaveBody, SaveHandle, SavePlace, SaveTo, SaveWants, SavesBy, project_file_name,
    unchanged_since_chosen, unchanged_since_written,
};
pub use fingers::{FingerFeed, FingerPhase, feed as finger_feed};
pub use instance::SingleInstance;
pub use launch::LaunchOptions;
pub use layout::main_pointer_is_a_finger;
pub use live_output::{
    LiveInstrument, LiveOutput, LivePads, LiveRefusal, LiveState, PadStrike, RepeatHit,
};
pub use midi_ports::{
    MidiConnection, MidiConnectionState, MidiMessageHandler, MidiPort, MidiPorts, MidiStanding,
};
#[cfg(feature = "gate")]
pub use mixer::painted_bars;
pub use note_sources::NoteEvent;
pub use preview_meter::{MeasuredSound, PositionMeter, PreviewLevels};
pub use preview_output::{
    HeldSound, MeterSnapshot, PlayingPreview, PreviewOutput, PreviewSound, PreviewStart,
};
pub use render_elsewhere::{
    DraftFigures, DraftHandle, Drafted, FailedDraft, FileHandle, FileMade, FileNotMade, LocalTime,
    Made, PostedFile, RenderElsewhere, RenderHandle, RenderRequest, SentFile, TempoCandidate,
    ZipBatch, ZipOrder, ZipRefusal,
};
pub use render_job::{RenderError, RenderStage, RenderSuccess};
pub use speech::files::zip_not_taken;
pub use speech::keyboard::LiveFailure;
pub use speech::recovery::{draft_too_large, draft_worker_failure, recording_too_long};
pub use speech::sounds::{INSPECTION_UNREAD, loaded_file_unread};
pub use speech::{
    PlayingState, RenderWorkerFailure, hand_over_failed, render_worker_failure, start_failure,
};
pub use spoken::{FocusedControl, Happened, KeyTable, SpokenFrame};
pub use worker_conversation::inspection_deadline;
pub use worker_conversation::{
    WorkerConversation, WorkerEvent, WorkerStep, bundle_file_address, read_deadline,
};

/// The desktop application: reads the command line, hands the launch to a running copy when
/// there is one, and otherwise opens the window and runs until it closes.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_native() -> Result<(), Box<dyn std::error::Error>> {
    use instance::InstanceStart;

    let options = LaunchOptions::parse()?;
    if options.help {
        println!(
            "midi-evil [--project <dir>] [--track <name>] [--track-index <n>] <file.mid|project.evil>"
        );
        return Ok(());
    }
    let instance = match SingleInstance::start(&options)? {
        InstanceStart::Primary(instance) => instance,
        InstanceStart::Secondary => return Ok(()),
    };
    let dialogs = Box::new(dialogs::DesktopDialogs);
    let preview_output = Box::new(preview::DesktopPreviewOutput);
    let midi_ports = Box::new(desktop_midi::DesktopMidiPorts::default());
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        accessibility::WINDOW_TITLE,
        native_options,
        Box::new(move |context| {
            Ok(Box::new(StudioApp::new(
                context,
                options,
                Some(instance),
                dialogs,
                preview_output,
                midi_ports,
                Box::new(()),
            )))
        }),
    )?;
    Ok(())
}
