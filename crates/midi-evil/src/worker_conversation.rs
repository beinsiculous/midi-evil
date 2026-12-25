//! What a page hears from one render worker over its life, in order, and what each thing heard
//! means for the render: send the request now, wait, read the answer, or fail with which failure
//! it was. A worker's life is short and has one order — made, ready, sent its request, started,
//! answered — so anything heard out of that order is a failure of its own, and anything heard
//! once the render is over changes nothing. A draft's worker reads the recording it was handed,
//! and a worker given loaded files reads each in turn, between starting and answering, and says
//! whether it read each and how much. It names no browser
//! API: the front end turns what the browser hands it into these events, and the order is held
//! here, where it is tested.

use std::time::Duration;

use evil_render::RenderProgress;

use crate::speech::RenderWorkerFailure;

/// A slow disk's rate of reading a recording, and not a write's: a read is given a second more
/// than the machine's deadline for each of these mebibytes of the recording.
pub const READ_MEBIBYTES_A_SECOND: u64 = 5;

/// How long a draft's worker has to read a recording of `size` bytes once it has started: the
/// machine's deadline, and a second more for each `READ_MEBIBYTES_A_SECOND` mebibytes of it,
/// rounded up.
pub fn read_deadline(machine: Duration, size: u64) -> Duration {
    machine + Duration::from_secs(size.div_ceil(READ_MEBIBYTES_A_SECOND * 1_048_576))
}

/// A slow machine's rate of parsing a loaded file: an inspection is given a second more than its
/// read's deadline for each of these mebibytes. Measured, a 64 MiB kit parsed in three seconds in
/// Firefox and a third of that in Chromium.
pub const INSPECT_MEBIBYTES_A_SECOND: u64 = 1;

/// How long an inspection of a file of `size` bytes has, from its start to its answer: its read's
/// deadline, and a second more for each `INSPECT_MEBIBYTES_A_SECOND` mebibytes, rounded up.
pub fn inspection_deadline(machine: Duration, size: u64) -> Duration {
    read_deadline(machine, size)
        + Duration::from_secs(size.div_ceil(INSPECT_MEBIBYTES_A_SECOND * 1_048_576))
}

/// Where a file of the page's bundle that is not loaded with the page is — the render worker's
/// script, the live sound's script and its module — with this release in its query so a cache
/// holding another release's file is never asked for this one. A worker's address is resolved against
/// the page's document, not against the bundle, so a page that loads its bundle from another
/// directory names that directory, as an address ending in `/`; a page that names none, or an
/// empty one, has its bundle beside it. Any other address is refused with the reason, which the
/// start says.
pub fn bundle_file_address(
    bundle_base: Option<&str>,
    file: &str,
    identity: &str,
) -> Result<String, String> {
    let base = match bundle_base {
        None | Some("") => "./",
        Some(base) if base.ends_with('/') => base,
        Some(base) => return Err(crate::speech::bundle_base_without_slash(base)),
    };
    Ok(format!("{base}{file}?{identity}"))
}

/// Something the page heard from or about its worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerEvent {
    /// Its module is ready, built from the release `identity` names.
    Ready { identity: String },
    /// Its script could not load its glue or its module, for this reason.
    CouldNotLoad { reason: String },
    /// Its script and its module belong to different releases.
    AnotherRelease,
    /// It has the request and has begun on it.
    Started,
    /// The worker read this many bytes of its recording, or of the next file it was given.
    Read { bytes: u64 },
    /// The worker could not read its recording, or the next file it was given.
    CouldNotReadRecording,
    /// How far its render has got, said while it goes on.
    Progress(RenderProgress),
    /// It stopped in the middle of the render; with the panic's own message, when one was
    /// handed over before the stop.
    Stopped { panic: Option<String> },
    /// Its answer arrived, for the front end to read.
    Answer,
    /// It said something that is none of the above, or that could not be read.
    Unreadable,
    /// The browser said the worker failed, with or without a message: a script that never
    /// loaded says nothing.
    Error { message: Option<String> },
    /// The worker's deadline for what it was to say next has passed.
    Deadline,
    /// The page was left, which ends its workers; a page kept for going back comes back to a
    /// render that will never answer.
    PageLeft,
}

/// What to do about what was heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerStep {
    /// Post the request: the worker is ready for it.
    SendRequest,
    /// Nothing yet; the render goes on.
    Wait,
    /// Read the answer; the render is over.
    ReadAnswer,
    /// The render failed, and is over.
    Fail(RenderWorkerFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Made, and not yet ready.
    Made,
    /// Ready, and sent its request.
    Sent,
    /// Begun, and reading its recording or its files within the read's deadline.
    Reading,
    /// Begun on its request, which has no deadline: a slow machine is not a broken one.
    Started,
    Over,
}

/// What a worker reads between starting and answering, each at the size it was picked with,
/// which is what must be read: a file that has grown, shrunk or gone is not the one chosen.
#[derive(Debug, Clone)]
enum Reads {
    Nothing,
    /// A draft's recording.
    Recording(u64),
    /// Loaded files, by name and size, in the order the request counts them, and how many have
    /// been read.
    Files {
        files: Vec<(String, u64)>,
        read: usize,
    },
}

/// The page's side of one worker's life.
#[derive(Debug, Clone)]
pub struct WorkerConversation {
    phase: Phase,
    /// The page's own release, which a ready worker must be of.
    identity: String,
    reads: Reads,
    /// An inspection's whole work has a deadline, which a render's does not.
    inspecting: bool,
}

impl WorkerConversation {
    /// A conversation with a worker just made by a page of the release `identity` names.
    pub fn new(identity: impl Into<String>) -> Self {
        Self {
            phase: Phase::Made,
            identity: identity.into(),
            reads: Reads::Nothing,
            inspecting: false,
        }
    }

    /// A conversation with a draft's worker, which is to read a recording picked at
    /// `recording_size` bytes before it drafts it.
    pub fn drafting(identity: impl Into<String>, recording_size: u64) -> Self {
        Self {
            reads: Reads::Recording(recording_size),
            ..Self::new(identity)
        }
    }

    /// A conversation with a worker given loaded files, each named and picked at a size, which it
    /// reads in turn before it begins its work. None is a render's ordinary conversation.
    pub fn given(identity: impl Into<String>, files: Vec<(String, u64)>) -> Self {
        Self {
            reads: if files.is_empty() {
                Reads::Nothing
            } else {
                Reads::Files { files, read: 0 }
            },
            ..Self::new(identity)
        }
    }

    /// A conversation with a worker inspecting the file `name`, picked at `size` bytes: it reads
    /// the file, and its whole work has a deadline.
    pub fn inspecting(identity: impl Into<String>, name: impl Into<String>, size: u64) -> Self {
        Self {
            inspecting: true,
            ..Self::given(identity, vec![(name.into(), size)])
        }
    }

    /// The bytes the worker is to read, all told: what its read's deadline is counted from.
    pub fn reading_bytes(&self) -> u64 {
        match &self.reads {
            Reads::Nothing => 0,
            Reads::Recording(size) => *size,
            Reads::Files { files, .. } => files.iter().map(|(_, size)| size).sum(),
        }
    }

    /// The name of the given file at `place`, in the order the request counts them: what a
    /// worker's answer that the file there changed is said by.
    pub fn given_name(&self, place: usize) -> Option<&str> {
        match &self.reads {
            Reads::Files { files, .. } => files.get(place).map(|(name, _)| name.as_str()),
            Reads::Nothing | Reads::Recording(_) => None,
        }
    }

    /// The size of what is to be read next, if anything is.
    fn next_size(&self) -> Option<u64> {
        match &self.reads {
            Reads::Nothing => None,
            Reads::Recording(size) => Some(*size),
            Reads::Files { files, read } => files.get(*read).map(|(_, size)| *size),
        }
    }

    /// Notes one read done: whether anything is left to read.
    fn read_one(&mut self) -> bool {
        match &mut self.reads {
            Reads::Nothing => false,
            Reads::Recording(_) => {
                self.reads = Reads::Nothing;
                false
            }
            Reads::Files { files, read } => {
                *read += 1;
                *read < files.len()
            }
        }
    }

    /// What a read that failed, or did not end in time, means.
    fn unread(&self, late: bool) -> RenderWorkerFailure {
        match &self.reads {
            Reads::Recording(_) if late => RenderWorkerFailure::RecordingReadLate,
            Reads::Files { files, read } => RenderWorkerFailure::GivenFileUnread {
                name: files
                    .get(*read)
                    .map(|(name, _)| name.clone())
                    .unwrap_or_default(),
            },
            Reads::Recording(_) | Reads::Nothing => RenderWorkerFailure::RecordingUnread,
        }
    }

    /// Whether the worker is reading its recording: the read's deadline, not the start's, is
    /// the one the front end counts.
    pub fn is_reading(&self) -> bool {
        self.phase == Phase::Reading
    }

    /// Whether the render is over, answered or failed; nothing heard after changes anything.
    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// What `event` means now.
    pub fn hear(&mut self, event: WorkerEvent) -> WorkerStep {
        let step = match (self.phase, event) {
            (Phase::Over, _) => return WorkerStep::Wait,
            (_, WorkerEvent::PageLeft) => RenderWorkerFailure::PageLeft,
            (Phase::Made, WorkerEvent::Ready { identity }) if identity == self.identity => {
                self.phase = Phase::Sent;
                return WorkerStep::SendRequest;
            }
            (Phase::Made, WorkerEvent::Ready { .. } | WorkerEvent::AnotherRelease) => {
                RenderWorkerFailure::AnotherRelease
            }
            (Phase::Made, WorkerEvent::CouldNotLoad { reason }) => {
                RenderWorkerFailure::CouldNotLoad(Some(reason))
            }
            // A script that never loaded, or never got as far as its module, fails before it
            // can say anything of its own.
            (Phase::Made, WorkerEvent::Error { message }) => {
                RenderWorkerFailure::CouldNotLoad(message)
            }
            (Phase::Made | Phase::Sent, WorkerEvent::Deadline) => {
                RenderWorkerFailure::DidNotStartInTime
            }
            (Phase::Sent, WorkerEvent::Started) => {
                self.phase = if self.next_size().is_some() {
                    Phase::Reading
                } else {
                    Phase::Started
                };
                return WorkerStep::Wait;
            }
            (Phase::Reading, WorkerEvent::Read { bytes }) if Some(bytes) == self.next_size() => {
                if !self.read_one() {
                    self.phase = Phase::Started;
                }
                return WorkerStep::Wait;
            }
            (Phase::Reading, WorkerEvent::Read { .. } | WorkerEvent::CouldNotReadRecording) => {
                self.unread(false)
            }
            (Phase::Reading, WorkerEvent::Deadline) => self.unread(true),
            (Phase::Started, WorkerEvent::Deadline) if self.inspecting => {
                RenderWorkerFailure::InspectionTooLong
            }
            (Phase::Started, WorkerEvent::Answer) => {
                self.phase = Phase::Over;
                return WorkerStep::ReadAnswer;
            }
            (Phase::Reading | Phase::Started, WorkerEvent::Stopped { panic: Some(panic) }) => {
                RenderWorkerFailure::Panicked(panic)
            }
            (Phase::Reading | Phase::Started, WorkerEvent::Stopped { panic: None })
            | (Phase::Sent | Phase::Reading | Phase::Started, WorkerEvent::Error { .. }) => {
                RenderWorkerFailure::StoppedUnexpectedly
            }
            (Phase::Started, WorkerEvent::Progress(_)) => return WorkerStep::Wait,
            // A deadline that came round after the start belongs to no one.
            (Phase::Started, WorkerEvent::Deadline) => return WorkerStep::Wait,
            _ => RenderWorkerFailure::CouldNotRead,
        };
        self.phase = Phase::Over;
        WorkerStep::Fail(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "midi-evil-build-page";

    fn ready() -> WorkerEvent {
        WorkerEvent::Ready {
            identity: PAGE.to_owned(),
        }
    }

    fn started() -> WorkerConversation {
        let mut conversation = WorkerConversation::new(PAGE);
        assert_eq!(conversation.hear(ready()), WorkerStep::SendRequest);
        assert_eq!(conversation.hear(WorkerEvent::Started), WorkerStep::Wait);
        conversation
    }

    #[test]
    fn progress_is_heard_only_while_the_render_goes_on() {
        let progress = || {
            WorkerEvent::Progress(RenderProgress {
                rendered_tracks: 1,
                tracks: 2,
            })
        };
        let mut conversation = WorkerConversation::new(PAGE);
        conversation.hear(ready());
        assert_eq!(
            conversation.clone().hear(progress()),
            WorkerStep::Fail(RenderWorkerFailure::CouldNotRead),
            "before it said it had started"
        );
        conversation.hear(WorkerEvent::Started);
        assert_eq!(conversation.hear(progress()), WorkerStep::Wait);
        assert_eq!(
            conversation.hear(WorkerEvent::Answer),
            WorkerStep::ReadAnswer
        );
        assert_eq!(conversation.hear(progress()), WorkerStep::Wait);
    }

    #[test]
    fn a_page_that_names_no_bundle_or_an_empty_one_finds_its_worker_beside_it() {
        for named in [None, Some("")] {
            assert_eq!(
                bundle_file_address(named, "worker.js", PAGE).unwrap(),
                "./worker.js?midi-evil-build-page"
            );
        }
    }

    #[test]
    fn a_page_that_names_its_bundle_finds_its_worker_there() {
        assert_eq!(
            bundle_file_address(Some("/midi-evil/v1/"), "worker.js", PAGE).unwrap(),
            "/midi-evil/v1/worker.js?midi-evil-build-page"
        );
    }

    #[test]
    fn a_bundle_named_without_its_slash_is_refused_in_words() {
        let refused = bundle_file_address(Some("/midi-evil/v1"), "worker.js", PAGE).unwrap_err();
        assert_eq!(
            refused,
            "the bundle address the page names, /midi-evil/v1, does not end in a slash"
        );
        assert_eq!(
            crate::speech::start_failure(&refused),
            "MIDI Evil did not start: the bundle address the page names, /midi-evil/v1, does not \
             end in a slash"
        );
    }

    #[test]
    fn a_worker_that_readies_starts_and_answers_is_sent_its_request_then_read() {
        let mut conversation = started();
        assert_eq!(conversation.hear(WorkerEvent::Deadline), WorkerStep::Wait);
        assert_eq!(
            conversation.hear(WorkerEvent::Answer),
            WorkerStep::ReadAnswer
        );
        assert!(conversation.is_over());
        // An event already on its way when the render ended changes nothing.
        assert_eq!(conversation.hear(WorkerEvent::Answer), WorkerStep::Wait);
        assert_eq!(
            conversation.hear(WorkerEvent::Error { message: None }),
            WorkerStep::Wait
        );
    }

    #[test]
    fn each_thing_the_script_says_of_its_own_ends_the_render_with_its_failure() {
        let fail = |events: Vec<WorkerEvent>| {
            let mut conversation = WorkerConversation::new(PAGE);
            let mut last = WorkerStep::Wait;
            for event in events {
                last = conversation.hear(event);
            }
            assert!(conversation.is_over(), "{last:?}");
            last
        };
        assert_eq!(
            fail(vec![WorkerEvent::CouldNotLoad {
                reason: "the glue: 404".to_owned()
            }]),
            WorkerStep::Fail(RenderWorkerFailure::CouldNotLoad(Some(
                "the glue: 404".to_owned()
            )))
        );
        assert_eq!(
            fail(vec![WorkerEvent::AnotherRelease]),
            WorkerStep::Fail(RenderWorkerFailure::AnotherRelease)
        );
        assert_eq!(
            fail(vec![WorkerEvent::Ready {
                identity: "midi-evil-build-another".to_owned()
            }]),
            WorkerStep::Fail(RenderWorkerFailure::AnotherRelease)
        );
        assert_eq!(
            fail(vec![WorkerEvent::Error { message: None }]),
            WorkerStep::Fail(RenderWorkerFailure::CouldNotLoad(None))
        );
        assert_eq!(
            fail(vec![WorkerEvent::Deadline]),
            WorkerStep::Fail(RenderWorkerFailure::DidNotStartInTime)
        );
        assert_eq!(
            fail(vec![ready(), WorkerEvent::Deadline]),
            WorkerStep::Fail(RenderWorkerFailure::DidNotStartInTime)
        );
        assert_eq!(
            fail(vec![
                ready(),
                WorkerEvent::Started,
                WorkerEvent::Stopped {
                    panic: Some("index out of bounds".to_owned())
                }
            ]),
            WorkerStep::Fail(RenderWorkerFailure::Panicked(
                "index out of bounds".to_owned()
            ))
        );
        assert_eq!(
            fail(vec![
                ready(),
                WorkerEvent::Started,
                WorkerEvent::Stopped { panic: None }
            ]),
            WorkerStep::Fail(RenderWorkerFailure::StoppedUnexpectedly)
        );
        assert_eq!(
            fail(vec![
                ready(),
                WorkerEvent::Started,
                WorkerEvent::Error {
                    message: Some("RuntimeError: unreachable".to_owned())
                }
            ]),
            WorkerStep::Fail(RenderWorkerFailure::StoppedUnexpectedly)
        );
        assert_eq!(
            fail(vec![ready(), WorkerEvent::Started, WorkerEvent::Unreadable]),
            WorkerStep::Fail(RenderWorkerFailure::CouldNotRead)
        );
    }

    #[test]
    fn leaving_the_page_ends_a_render_wherever_it_was_with_its_own_failure() {
        let page_left = WorkerStep::Fail(RenderWorkerFailure::PageLeft);
        let mut made = WorkerConversation::new(PAGE);
        assert_eq!(made.hear(WorkerEvent::PageLeft), page_left);
        let mut sent = WorkerConversation::new(PAGE);
        sent.hear(ready());
        assert_eq!(sent.hear(WorkerEvent::PageLeft), page_left);
        let mut begun = started();
        assert_eq!(begun.hear(WorkerEvent::PageLeft), page_left);
        assert!(begun.is_over());
        // A render already answered is over; leaving changes nothing of it here.
        let mut answered = started();
        answered.hear(WorkerEvent::Answer);
        assert_eq!(answered.hear(WorkerEvent::PageLeft), WorkerStep::Wait);
    }

    fn reading(size: u64) -> WorkerConversation {
        let mut conversation = WorkerConversation::drafting(PAGE, size);
        assert_eq!(conversation.hear(ready()), WorkerStep::SendRequest);
        assert!(!conversation.is_reading());
        assert_eq!(conversation.hear(WorkerEvent::Started), WorkerStep::Wait);
        assert!(conversation.is_reading());
        conversation
    }

    #[test]
    fn a_drafts_worker_reads_its_recording_at_its_picked_size_before_it_answers() {
        let mut conversation = reading(1_000);
        assert_eq!(
            conversation.hear(WorkerEvent::Read { bytes: 1_000 }),
            WorkerStep::Wait
        );
        assert!(!conversation.is_reading());
        // The read's deadline was the last; one after it belongs to no one.
        assert_eq!(conversation.hear(WorkerEvent::Deadline), WorkerStep::Wait);
        assert_eq!(
            conversation.hear(WorkerEvent::Answer),
            WorkerStep::ReadAnswer
        );
    }

    #[test]
    fn a_recording_read_short_long_not_at_all_or_late_ends_the_draft_with_its_failure() {
        let unread = WorkerStep::Fail(RenderWorkerFailure::RecordingUnread);
        for bytes in [999, 1_001, 0] {
            let mut conversation = reading(1_000);
            assert_eq!(conversation.hear(WorkerEvent::Read { bytes }), unread);
            assert!(conversation.is_over());
        }
        let mut conversation = reading(1_000);
        assert_eq!(
            conversation.hear(WorkerEvent::CouldNotReadRecording),
            unread
        );
        let mut conversation = reading(1_000);
        assert_eq!(
            conversation.hear(WorkerEvent::Deadline),
            WorkerStep::Fail(RenderWorkerFailure::RecordingReadLate)
        );
        let mut conversation = reading(1_000);
        assert_eq!(
            conversation.hear(WorkerEvent::Stopped { panic: None }),
            WorkerStep::Fail(RenderWorkerFailure::StoppedUnexpectedly)
        );
    }

    #[test]
    fn a_read_out_of_its_order_is_one_that_could_not_be_read() {
        let could_not_read = WorkerStep::Fail(RenderWorkerFailure::CouldNotRead);
        // A render's worker reads nothing.
        let mut render = started();
        assert_eq!(render.hear(WorkerEvent::Read { bytes: 0 }), could_not_read);
        // A draft's answers only once it has read, and reads once.
        let mut unread = reading(10);
        assert_eq!(unread.hear(WorkerEvent::Answer), could_not_read);
        let mut read_twice = reading(10);
        read_twice.hear(WorkerEvent::Read { bytes: 10 });
        assert_eq!(
            read_twice.hear(WorkerEvent::Read { bytes: 10 }),
            could_not_read
        );
        let mut before_starting = WorkerConversation::drafting(PAGE, 10);
        before_starting.hear(ready());
        assert_eq!(
            before_starting.hear(WorkerEvent::Read { bytes: 10 }),
            could_not_read
        );
    }

    #[test]
    fn a_workers_given_files_are_read_in_order_and_the_first_unread_is_named() {
        let files = || {
            vec![
                ("lead.json".to_owned(), 10),
                ("drums.evilkit".to_owned(), 20),
            ]
        };
        let mut conversation = WorkerConversation::given(PAGE, files());
        assert_eq!(conversation.reading_bytes(), 30);
        assert_eq!(conversation.given_name(1), Some("drums.evilkit"));
        assert_eq!(conversation.given_name(2), None);
        conversation.hear(ready());
        conversation.hear(WorkerEvent::Started);
        assert!(conversation.is_reading());
        assert_eq!(
            conversation.hear(WorkerEvent::Read { bytes: 10 }),
            WorkerStep::Wait
        );
        assert!(conversation.is_reading(), "the second is still to read");
        assert_eq!(
            conversation.hear(WorkerEvent::Read { bytes: 20 }),
            WorkerStep::Wait
        );
        assert!(!conversation.is_reading());
        assert_eq!(conversation.hear(WorkerEvent::Deadline), WorkerStep::Wait);
        assert_eq!(
            conversation.hear(WorkerEvent::Answer),
            WorkerStep::ReadAnswer
        );
        let second = WorkerStep::Fail(RenderWorkerFailure::GivenFileUnread {
            name: "drums.evilkit".to_owned(),
        });
        for last in [
            WorkerEvent::Read { bytes: 21 },
            WorkerEvent::CouldNotReadRecording,
            WorkerEvent::Deadline,
        ] {
            let mut conversation = WorkerConversation::given(PAGE, files());
            conversation.hear(ready());
            conversation.hear(WorkerEvent::Started);
            conversation.hear(WorkerEvent::Read { bytes: 10 });
            assert_eq!(conversation.hear(last), second);
        }
        let mut nothing_given = WorkerConversation::given(PAGE, Vec::new());
        nothing_given.hear(ready());
        nothing_given.hear(WorkerEvent::Started);
        assert!(
            !nothing_given.is_reading(),
            "a render of built-in sounds reads nothing"
        );
    }

    #[test]
    fn an_inspection_has_a_deadline_for_its_whole_work_and_a_render_has_none() {
        let mut inspection = WorkerConversation::inspecting(PAGE, "kit.evilkit", 5);
        inspection.hear(ready());
        inspection.hear(WorkerEvent::Started);
        inspection.hear(WorkerEvent::Read { bytes: 5 });
        assert_eq!(
            inspection.hear(WorkerEvent::Deadline),
            WorkerStep::Fail(RenderWorkerFailure::InspectionTooLong)
        );
        let machine = Duration::from_secs(30);
        assert_eq!(
            inspection_deadline(machine, 64 * 1_048_576),
            machine + Duration::from_secs(13 + 64)
        );
    }

    #[test]
    fn a_reads_deadline_grows_a_second_for_each_slow_disks_share_of_the_recording() {
        let machine = Duration::from_secs(30);
        let share = READ_MEBIBYTES_A_SECOND * 1_048_576;
        assert_eq!(read_deadline(machine, 0), machine);
        assert_eq!(read_deadline(machine, 1), machine + Duration::from_secs(1));
        assert_eq!(
            read_deadline(machine, share),
            machine + Duration::from_secs(1)
        );
        assert_eq!(
            read_deadline(machine, 64 * 1_048_576),
            machine + Duration::from_secs(13)
        );
    }

    #[test]
    fn a_message_out_of_its_order_is_one_that_could_not_be_read() {
        for events in [
            vec![WorkerEvent::Answer],
            vec![WorkerEvent::Started],
            vec![ready(), WorkerEvent::Answer],
            vec![ready(), ready()],
            vec![ready(), WorkerEvent::Started, ready()],
            vec![ready(), WorkerEvent::Started, WorkerEvent::Started],
            vec![ready(), WorkerEvent::Started, WorkerEvent::AnotherRelease],
            vec![
                ready(),
                WorkerEvent::Stopped {
                    panic: Some("before it started".to_owned()),
                },
            ],
            vec![ready(), WorkerEvent::Stopped { panic: None }],
        ] {
            let mut conversation = WorkerConversation::new(PAGE);
            let steps: Vec<_> = events
                .iter()
                .cloned()
                .map(|event| conversation.hear(event))
                .collect();
            assert_eq!(
                steps.last(),
                Some(&WorkerStep::Fail(RenderWorkerFailure::CouldNotRead)),
                "{events:?}: {steps:?}"
            );
        }
    }
}
