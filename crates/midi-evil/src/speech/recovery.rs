//! What Recover rhythm from WAV says, on either road: the desktop's sentences, which the browser's
//! road says too, and the browser's own, for a recording read and drafted in a worker of its own
//! and a draft adopted from the page rather than opened from a file.

/// The recording chosen, by the name the platform gives it: a path on the desktop, a file's name
/// in the browser.
pub fn chose(name: &str) -> String {
    format!("Chose {name}.")
}

/// A browser's chooser that said it was cancelled.
pub const NOTHING_CHOSEN: &str = "Nothing chosen.";

/// Said once the draft is begun.
pub const ANALYZING: &str = "Analyzing the audio and creating the draft…";

/// Shown beside the spinner while the draft is made.
pub const ANALYZING_LABEL: &str = "Analyzing audio and creating the draft…";

pub fn draft_created(note_count: usize, beats_per_minute: f64) -> String {
    format!(
        "Draft created: {} at {beats_per_minute:.1} beats per minute; Open \
         recovered draft opens it.",
        super::notes_counted(note_count)
    )
}

/// The draft failed, with its cause as the analyzer, the worker or the read gives it.
pub fn could_not_create_the_draft(cause: &str) -> String {
    format!("Could not create the draft: {cause}")
}

/// The report's line under the window's controls.
pub fn report_line(note_count: usize, beats_per_minute: f64, grid: u8) -> String {
    format!(
        "{} · {beats_per_minute:.1} BPM · 1/{grid} grid",
        super::notes_counted(note_count)
    )
}

/// The window's Cancel, Play's button or Space while the draft is made.
pub const DRAFT_CANCELLED: &str = "Draft cancelled.";

/// The refusal of a file command, a render or a take while the draft is made.
pub const STILL_DRAFTING: &str = "Creating the draft; cancel it or wait for it to finish.";

/// A recording picked by its name, whatever its letters' case, that is not a WAV: refused unread,
/// since the browser's filter is advice.
pub fn not_a_wav_name(name: &str) -> String {
    format!("Could not recover a rhythm from {name}: it is not a .wav file.")
}

/// The cause of a draft whose recording the worker could not read, read shorter or longer than
/// it was picked, or that the page no longer holds.
pub fn recording_changed(name: &str) -> String {
    format!("{name} has changed or cannot be read; choose it again.")
}

/// The cause of a draft whose recording was not read within its deadline.
pub fn recording_not_read_in_time(name: &str) -> String {
    format!("{name} was not read in time.")
}

/// The cause of a draft whose recording holds more frames than the worker decodes: the limit is
/// in frames, said as the whole minutes it is at the recording's own rate.
pub fn recording_too_long(name: &str, frame_limit: u64, sample_rate: u32) -> String {
    let minutes = frame_limit / (u64::from(sample_rate.max(1)) * 60);
    format!("{name} is longer than the browser recovers from ({minutes} minutes at its rate).")
}

/// The cause of a draft whose project's text is more than the browser opens.
pub fn draft_too_large(limit_bytes: u64) -> String {
    format!(
        "it is larger than the browser opens ({} MiB).",
        limit_bytes / 1_048_576
    )
}

/// The cause of a draft that failed in its worker, the read's two failures named by the
/// recording; every other failure is a render's, in its words.
pub fn draft_worker_failure(name: &str, failure: &super::RenderWorkerFailure) -> String {
    match failure {
        super::RenderWorkerFailure::RecordingUnread => recording_changed(name),
        super::RenderWorkerFailure::RecordingReadLate => recording_not_read_in_time(name),
        other => super::render_worker_failure(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_sentences_are_its_own_words() {
        assert_eq!(chose("/music/take.wav"), "Chose /music/take.wav.");
        assert_eq!(
            draft_created(5, 60.09),
            "Draft created: 5 notes at 60.1 beats per minute; Open recovered draft opens it."
        );
        assert_eq!(
            could_not_create_the_draft("no onsets were detected"),
            "Could not create the draft: no onsets were detected"
        );
        assert_eq!(report_line(5, 120.0, 16), "5 notes · 120.0 BPM · 1/16 grid");
    }

    #[test]
    fn the_browsers_causes_name_the_recording_and_the_limits() {
        assert_eq!(
            could_not_create_the_draft(&recording_changed("take.wav")),
            "Could not create the draft: take.wav has changed or cannot be read; choose it again."
        );
        assert_eq!(
            could_not_create_the_draft(&recording_not_read_in_time("take.wav")),
            "Could not create the draft: take.wav was not read in time."
        );
        let thirty_minutes_at_48_khz = 30 * 60 * 48_000;
        assert_eq!(
            recording_too_long("take.wav", thirty_minutes_at_48_khz, 48_000),
            "take.wav is longer than the browser recovers from (30 minutes at its rate)."
        );
        assert_eq!(
            recording_too_long("take.wav", thirty_minutes_at_48_khz, 44_100),
            "take.wav is longer than the browser recovers from (32 minutes at its rate).",
            "whole minutes, rounded down, at the recording's own rate"
        );
        assert_eq!(
            could_not_create_the_draft(&draft_too_large(19 * 1_048_576)),
            "Could not create the draft: it is larger than the browser opens (19 MiB)."
        );
        assert_eq!(
            super::super::files::Reading::Recording.too_large("take.wav", 64 * 1_048_576),
            "Could not recover a rhythm from take.wav: it is larger than the browser recovers \
             from (64 MiB)."
        );
        assert_eq!(
            not_a_wav_name("take.mp3"),
            "Could not recover a rhythm from take.mp3: it is not a .wav file."
        );
        assert_eq!(
            draft_worker_failure(
                "take.wav",
                &super::super::RenderWorkerFailure::RecordingUnread
            ),
            recording_changed("take.wav")
        );
        assert_eq!(
            draft_worker_failure(
                "take.wav",
                &super::super::RenderWorkerFailure::StoppedUnexpectedly
            ),
            "the render ran out of memory or stopped unexpectedly"
        );
    }
}
