//! What a page hears from one render worker over its life, in order, and what each thing heard
//! means for the render: send the request now, wait, read the answer, or fail with which failure
//! it was. A worker's life is short and has one order — made, ready, sent its request, started,
//! answered — so anything heard out of that order is a failure of its own, and anything heard
//! once the render is over changes nothing. It names no browser API: the front end turns what the
//! browser hands it into these events, and the order is held here, where it is tested.

use crate::speech::RenderWorkerFailure;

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
    /// Begun on its request, which has no deadline: a slow machine is not a broken one.
    Started,
    Over,
}

/// The page's side of one worker's life.
#[derive(Debug, Clone)]
pub struct WorkerConversation {
    phase: Phase,
    /// The page's own release, which a ready worker must be of.
    identity: String,
}

impl WorkerConversation {
    /// A conversation with a worker just made by a page of the release `identity` names.
    pub fn new(identity: impl Into<String>) -> Self {
        Self {
            phase: Phase::Made,
            identity: identity.into(),
        }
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
                self.phase = Phase::Started;
                return WorkerStep::Wait;
            }
            (Phase::Started, WorkerEvent::Answer) => {
                self.phase = Phase::Over;
                return WorkerStep::ReadAnswer;
            }
            (Phase::Started, WorkerEvent::Stopped { panic: Some(panic) }) => {
                RenderWorkerFailure::Panicked(panic)
            }
            (Phase::Started, WorkerEvent::Stopped { panic: None })
            | (Phase::Sent | Phase::Started, WorkerEvent::Error { .. }) => {
                RenderWorkerFailure::StoppedUnexpectedly
            }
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
