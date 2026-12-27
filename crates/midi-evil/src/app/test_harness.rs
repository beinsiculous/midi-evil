//! A whole application driven frame by frame for the keyboard tests, read back from the
//! accessibility tree egui builds, and the scripted dialogs it answers its dialogs with.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use eframe::{App as _, egui::accesskit};

use super::*;

/// Which dialog was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DialogKind {
    PickFile,
    PickFiles,
    PickFolder,
    SaveFile,
    Confirm,
}

/// What one dialog was asked, as the scripted dialogs record it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) kind: DialogKind,
    pub(super) title: Option<String>,
    pub(super) description: Option<String>,
    pub(super) filters: Vec<(String, Vec<String>)>,
    pub(super) directory: Option<PathBuf>,
    pub(super) file_name: Option<String>,
}

impl Asked {
    /// A file dialog with no title, asked with one filter.
    pub(super) fn file(
        kind: DialogKind,
        filter: (&str, &[&str]),
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Self {
        let (name, extensions) = filter;
        Self {
            kind,
            title: None,
            description: None,
            filters: vec![(
                name.to_owned(),
                extensions
                    .iter()
                    .map(|extension| (*extension).to_owned())
                    .collect(),
            )],
            directory: directory.map(Path::to_path_buf),
            file_name: file_name.map(str::to_owned),
        }
    }

    pub(super) fn confirm(title: &str, description: &str) -> Self {
        Self {
            kind: DialogKind::Confirm,
            title: Some(title.to_owned()),
            description: Some(description.to_owned()),
            filters: Vec::new(),
            directory: None,
            file_name: None,
        }
    }
}

/// The answer a test queues for the next dialog asked.
#[derive(Debug)]
pub(super) enum Answer {
    Paths(Vec<PathBuf>),
    Nothing,
    Yes,
    No,
}

#[derive(Default)]
struct Script {
    answers: VecDeque<Answer>,
    asked: Vec<Asked>,
}

/// Dialogs a test answers: every request is recorded, and each takes the next queued answer. A
/// dialog asked with nothing queued fails the test, where a real one would have hung it.
#[derive(Clone, Default)]
pub(super) struct ScriptedDialogs(Rc<RefCell<Script>>);

impl ScriptedDialogs {
    pub(super) fn answer(&self, answer: Answer) {
        self.0.borrow_mut().answers.push_back(answer);
    }

    /// Every request since the last call, oldest first.
    pub(super) fn take_asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.0.borrow_mut().asked)
    }

    fn ask(&self, asked: Asked) -> Answer {
        let mut script = self.0.borrow_mut();
        let answer = script
            .answers
            .pop_front()
            .unwrap_or_else(|| panic!("a dialog was asked with no answer queued: {asked:?}"));
        script.asked.push(asked);
        answer
    }

    fn ask_for_paths(
        &self,
        kind: DialogKind,
        filters: &[(String, Vec<String>)],
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Option<Vec<PathBuf>> {
        let asked = Asked {
            kind,
            title: None,
            description: None,
            filters: filters.to_vec(),
            directory: directory.map(Path::to_path_buf),
            file_name: file_name.map(str::to_owned),
        };
        match self.ask(asked) {
            Answer::Paths(paths) => Some(paths),
            Answer::Nothing => None,
            answer => panic!("a file dialog was answered {answer:?}"),
        }
    }
}

impl crate::dialogs::Dialogs for ScriptedDialogs {
    fn pick_file(
        &mut self,
        title: Option<&str>,
        filters: &[(String, Vec<String>)],
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Option<PathBuf> {
        assert_eq!(title, None, "no dialog is asked with a title");
        self.ask_for_paths(DialogKind::PickFile, filters, directory, file_name)
            .and_then(|paths| paths.into_iter().next())
    }

    fn pick_files(
        &mut self,
        title: Option<&str>,
        filters: &[(String, Vec<String>)],
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Option<Vec<PathBuf>> {
        assert_eq!(title, None, "no dialog is asked with a title");
        self.ask_for_paths(DialogKind::PickFiles, filters, directory, file_name)
    }

    fn pick_folder(
        &mut self,
        title: Option<&str>,
        filters: &[(String, Vec<String>)],
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Option<PathBuf> {
        assert_eq!(title, None, "no dialog is asked with a title");
        self.ask_for_paths(DialogKind::PickFolder, filters, directory, file_name)
            .and_then(|paths| paths.into_iter().next())
    }

    fn save_file(
        &mut self,
        title: Option<&str>,
        filters: &[(String, Vec<String>)],
        directory: Option<&Path>,
        file_name: Option<&str>,
    ) -> Option<PathBuf> {
        assert_eq!(title, None, "no dialog is asked with a title");
        self.ask_for_paths(DialogKind::SaveFile, filters, directory, file_name)
            .and_then(|paths| paths.into_iter().next())
    }

    fn confirm(&mut self, title: &str, description: &str) -> bool {
        match self.ask(Asked::confirm(title, description)) {
            Answer::Yes => true,
            Answer::No => false,
            answer => panic!("a confirm was answered {answer:?}"),
        }
    }
}

#[derive(Default)]
struct OutputScript {
    plays: usize,
    device_stopped: bool,
    refusal: Option<String>,
}

/// An output a test plays previews on: nothing is heard, every play is counted, and the test
/// says whether its device can be opened and whether it is running.
#[derive(Clone, Default)]
pub(super) struct ScriptedOutput(Rc<RefCell<OutputScript>>);

impl ScriptedOutput {
    pub(super) fn plays(&self) -> usize {
        self.0.borrow().plays
    }

    /// Whether the device of every preview, playing or to come, is running.
    pub(super) fn set_device_running(&self, running: bool) {
        self.0.borrow_mut().device_stopped = !running;
    }

    /// Why the next previews cannot start, or `None` for them to start.
    pub(super) fn refuse_with(&self, refusal: Option<&str>) {
        self.0.borrow_mut().refusal = refusal.map(str::to_owned);
    }
}

impl crate::preview_output::PreviewOutput for ScriptedOutput {
    fn play(
        &mut self,
        _sound: crate::preview_output::PreviewSound,
        _channel_meters: Vec<(usize, evil_synth::ChannelMeter)>,
        _repeats: bool,
    ) -> Result<Box<dyn PlayingPreview>, String> {
        let mut script = self.0.borrow_mut();
        if let Some(refusal) = &script.refusal {
            return Err(refusal.clone());
        }
        script.plays += 1;
        Ok(Box::new(ScriptedPlaying(Rc::clone(&self.0))))
    }
}

struct ScriptedPlaying(Rc<RefCell<OutputScript>>);

impl PlayingPreview for ScriptedPlaying {
    fn stop(&self) {}

    fn is_finished(&self) -> bool {
        false
    }

    fn position(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }

    fn device_running(&self) -> bool {
        !self.0.borrow().device_stopped
    }
}

/// Renders elsewhere as the browser's worker does — the request through the wire to the
/// worker's own work, on a thread of its own, and the answer through the wire back — so that the
/// browser's paths run natively on the sound its worker would give. Nothing is held: the sound
/// comes back as samples.
#[derive(Clone, Copy, Default)]
pub(super) struct WorkerInThisProcess;

impl crate::render_elsewhere::RenderElsewhere for WorkerInThisProcess {
    fn begin(
        &mut self,
        request: crate::render_elsewhere::RenderRequest,
    ) -> Box<dyn crate::render_elsewhere::RenderHandle> {
        use evil_render_worker::wire;
        let (files, names) = match given_in_this_process(&request) {
            Ok(given) => given,
            Err(unread) => {
                return Box::new(crate::render_elsewhere::Answered(Some(Err(unread))));
            }
        };
        let request = wire::Request::Render {
            project_text: request.project_text,
            start_tick: request.start_tick,
            end_tick: request.end_tick,
            files,
        };
        let encoded = wire::encode_request(&request);
        let form = encoded.form.clone();
        let buffers: Vec<Vec<u8>> = encoded
            .buffers
            .iter()
            .map(|buffer| buffer.to_vec())
            .collect();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let request = wire::decode_request(&form, buffers).expect("the request reads back");
            let _ = sender.send(wire::encode_answer(evil_render_worker::work::answer(
                request,
            )));
        });
        Box::new(RenderInThisProcess {
            receiver,
            asked: false,
            names,
        })
    }

    fn let_go(&mut self, _sound: crate::preview_output::HeldSound) {}

    fn take(
        &mut self,
        _sound: crate::preview_output::HeldSound,
    ) -> Option<evil_synth::StereoSound> {
        None
    }

    /// The file made by the worker's own work, through the wire both ways, on a thread; its bytes
    /// kept by this thread under the held file's number, as the page holds the file.
    fn begin_file(
        &mut self,
        request: crate::render_elsewhere::RenderRequest,
        made: crate::render_elsewhere::FileMade,
    ) -> Box<dyn crate::render_elsewhere::FileHandle> {
        use evil_render_worker::wire;
        let (files, names) = match given_in_this_process(&request) {
            Ok(given) => given,
            Err(unread) => return crate::render_elsewhere::FailedFile::boxed(unread),
        };
        let request = match made {
            crate::render_elsewhere::FileMade::Wav => wire::Request::RenderWav {
                project_text: request.project_text,
                start_tick: request.start_tick,
                end_tick: request.end_tick,
                files,
            },
            crate::render_elsewhere::FileMade::Midi => wire::Request::ExportMidi {
                project_text: request.project_text,
                start_tick: request.start_tick,
                end_tick: request.end_tick,
                files,
            },
            crate::render_elsewhere::FileMade::Zip(order) => {
                let time = order.modified;
                wire::Request::RenderZip {
                    project_text: request.project_text,
                    files,
                    batch: match order.batch {
                        crate::render_elsewhere::ZipBatch::Stems => wire::ZipBatch::Stems,
                        crate::render_elsewhere::ZipBatch::Parts => wire::ZipBatch::Parts,
                    },
                    modified: wire::DosTime::of(
                        time.year,
                        time.month,
                        time.day,
                        time.hour,
                        time.minute,
                        time.second,
                    ),
                    limit_bytes: order.limit_bytes,
                    limit_entries: order.limit_entries,
                    file_name: "made-in-this-process.zip".to_owned(),
                }
            }
        };
        let encoded = wire::encode_request(&request);
        let form = encoded.form.clone();
        let buffers: Vec<Vec<u8>> = encoded
            .buffers
            .iter()
            .map(|buffer| buffer.to_vec())
            .collect();
        let (sender, receiver) = std::sync::mpsc::channel();
        // A zip's bytes are kept as the sink concatenates them, as the page's private file holds
        // them, and handed back where a made file's bytes travel.
        std::thread::spawn(move || {
            let request = wire::decode_request(&form, buffers).expect("the request reads back");
            let mut sink = evil_render_worker::work::Concatenating::default();
            let answer = evil_render_worker::work::answer_into(
                request,
                &mut sink,
                evil_render_worker::work::ZipBreakage::default(),
            );
            let mut encoded = wire::encode_answer(answer);
            if encoded.file.is_empty() {
                encoded.file = sink.0;
            }
            let _ = sender.send(encoded);
        });
        Box::new(FileInThisProcess {
            receiver,
            asked: false,
            names,
        })
    }

    /// The draft made by the worker's own work, through the wire both ways, on a thread, from the
    /// recording this process holds under the held file's number, at the limits the page names.
    fn begin_draft(
        &mut self,
        recording: &crate::files_elsewhere::HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn crate::render_elsewhere::DraftHandle> {
        use evil_render_worker::wire;
        let name = recording.name.clone();
        let Some(bytes) = recording_in_this_process(recording.number) else {
            return crate::render_elsewhere::FailedDraft::boxed(crate::render_job::RenderError {
                stage: crate::render_job::RenderStage::Render,
                message: crate::speech::recovery::recording_changed(&name),
                cancelled: false,
            });
        };
        let request = wire::Request::Draft {
            file_name: name.clone(),
            recording: bytes,
            beats_per_minute,
            grid,
            limits: wire::DraftLimits {
                frames: crate::files_elsewhere::RECOVER_LIMIT_FRAMES,
                text_bytes: crate::files_elsewhere::OPEN_LIMIT_BYTES,
            },
        };
        let encoded = wire::encode_request(&request);
        let form = encoded.form.clone();
        let buffers: Vec<Vec<u8>> = encoded
            .buffers
            .iter()
            .map(|buffer| buffer.to_vec())
            .collect();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let request = wire::decode_request(&form, buffers).expect("the request reads back");
            let _ = sender.send(wire::encode_answer(evil_render_worker::work::answer(
                request,
            )));
        });
        Box::new(DraftInThisProcess {
            name,
            receiver,
            asked: false,
        })
    }
}

thread_local! {
    /// The bytes of each file a test holds, by its held number, as the page holds a file: the
    /// latest for a number is what its file now is.
    static FILES_IN_THIS_PROCESS: RefCell<Vec<(u64, Option<Vec<u8>>)>> =
        const { RefCell::new(Vec::new()) };
}

/// Holds `bytes` as the recording picked as `number`, for the worker in this process to draft.
pub(super) fn hold_recording_in_this_process(number: u64, bytes: Vec<u8>) {
    hold_file_in_this_process(number, bytes);
}

/// Holds `bytes` as the file picked as `number`, or changes what that file now is.
pub(super) fn hold_file_in_this_process(number: u64, bytes: Vec<u8>) {
    FILES_IN_THIS_PROCESS.with(|files| files.borrow_mut().push((number, Some(bytes))));
}

/// The file picked as `number` removed from where it was picked: reading it fails.
pub(super) fn remove_file_in_this_process(number: u64) {
    FILES_IN_THIS_PROCESS.with(|files| files.borrow_mut().push((number, None)));
}

fn recording_in_this_process(number: u64) -> Option<Vec<u8>> {
    FILES_IN_THIS_PROCESS.with(|files| {
        files
            .borrow()
            .iter()
            .rev()
            .find(|(held, _)| *held == number)
            .and_then(|(_, bytes)| bytes.clone())
    })
}

/// The files a request posts, read as the page's script reads them: each at its picked size and
/// a byte, a read of any other length the failure of the file at that place, named. Answers the
/// files and their names in the order they are posted.
fn given_in_this_process(
    request: &crate::render_elsewhere::RenderRequest,
) -> Result<(Vec<evil_render_worker::wire::GivenFile>, Vec<String>), crate::render_job::RenderError>
{
    let mut given = Vec::new();
    let mut names = Vec::new();
    for posted in request.posted() {
        let bytes = recording_in_this_process(posted.held.number)
            .filter(|bytes| bytes.len() as u64 == posted.held.size)
            .ok_or_else(|| loaded_file_unread(&posted.held.name))?;
        given.push(evil_render_worker::wire::GivenFile {
            kind: posted.kind,
            references: posted
                .references
                .iter()
                .map(|reference| (*reference).to_owned())
                .collect(),
            size: posted.held.size,
            crc: posted.crc,
            bytes,
        });
        names.push(posted.held.name.clone());
    }
    Ok((given, names))
}

/// Loads `bytes` for the visit as the file `name`, held as `number`, as a load whose inspection
/// the worker's own made: what the gate's stand-in and a test give a render.
pub(super) fn give_loaded_in_this_process(
    app: &mut StudioApp,
    number: u64,
    kind: evil_render::SourceKind,
    name: &str,
    bytes: Vec<u8>,
) {
    let held = crate::files_elsewhere::HeldFile {
        number,
        name: name.to_owned(),
        size: bytes.len() as u64,
    };
    hold_file_in_this_process(number, bytes);
    let inspected = inspected_in_this_process(&held, kind).expect("the file inspects");
    app.hold_loaded(kind, held, inspected);
}

/// What a render whose given file changed or went says.
fn loaded_file_unread(name: &str) -> crate::render_job::RenderError {
    crate::render_job::RenderError {
        stage: crate::render_job::RenderStage::Resolution,
        message: crate::speech::sounds::loaded_file_unread(name),
        cancelled: false,
    }
}

/// The failure of a given file at `place`, by the name posted there.
fn file_changed(names: &[String], place: usize) -> crate::render_job::RenderError {
    loaded_file_unread(names.get(place).map_or("a loaded file", String::as_str))
}

/// What the worker's own inspection makes of the file this process holds as `file`'s number,
/// read at its picked size as the page reads it.
pub(super) fn inspected_in_this_process(
    file: &crate::files_elsewhere::HeldFile,
    kind: evil_render::SourceKind,
) -> Result<crate::files_elsewhere::Inspected, String> {
    use evil_render_worker::wire;
    let bytes = recording_in_this_process(file.number)
        .filter(|bytes| bytes.len() as u64 == file.size)
        .ok_or_else(|| crate::speech::sounds::INSPECTION_UNREAD.to_owned())?;
    let request = wire::Request::Inspect {
        kind,
        file_name: file.name.clone(),
        bytes,
    };
    let encoded = wire::encode_request(&request);
    let buffers = encoded
        .buffers
        .iter()
        .map(|buffer| buffer.to_vec())
        .collect();
    let request = wire::decode_request(&encoded.form, buffers).expect("the request reads back");
    let answer = wire::encode_answer(evil_render_worker::work::answer(request));
    match wire::decode_answer(
        &answer.form,
        wire::AnswerBuffers {
            left: 0,
            right: 0,
            meter_blocks: 0,
        },
    )
    .expect("the answer reads back")
    .form
    {
        wire::AnswerForm::Inspected(inspection) => Ok(crate::files_elsewhere::Inspected {
            name: inspection.name,
            midi_program: inspection.midi_program,
            send_gains: inspection.send_gains,
            crc: inspection.crc,
            costs: inspection.costs,
        }),
        wire::AnswerForm::Failed(failure) => Err(failure.message),
        other => panic!("an inspection was answered with {other:?}"),
    }
}

/// A draft being made on its thread; like a worker's, never had in the frame it was begun.
struct DraftInThisProcess {
    name: String,
    receiver: std::sync::mpsc::Receiver<evil_render_worker::wire::EncodedAnswer>,
    asked: bool,
}

impl crate::render_elsewhere::DraftHandle for DraftInThisProcess {
    fn answer(
        &mut self,
    ) -> Option<Result<crate::render_elsewhere::Drafted, crate::render_job::RenderError>> {
        use evil_render_worker::wire;
        if !std::mem::replace(&mut self.asked, true) {
            return None;
        }
        let encoded = self.receiver.try_recv().ok()?;
        let decoded = wire::decode_answer(
            &encoded.form,
            wire::AnswerBuffers {
                left: 0,
                right: 0,
                meter_blocks: 0,
            },
        )
        .expect("the answer reads back");
        let failure = |message: String| crate::render_job::RenderError {
            stage: crate::render_job::RenderStage::Render,
            message,
            cancelled: false,
        };
        Some(match decoded.form {
            wire::AnswerForm::Drafted {
                project_text,
                figures,
            } => Ok(crate::render_elsewhere::Drafted {
                project_text,
                figures: crate::render_elsewhere::DraftFigures {
                    beats_per_minute: figures.beats_per_minute,
                    grid: figures.grid,
                    note_count: figures.note_count,
                    quantization_origin_seconds: figures.quantization_origin_seconds,
                    tempo_candidates: figures
                        .tempo_candidates
                        .iter()
                        .map(|candidate| crate::render_elsewhere::TempoCandidate {
                            beats_per_minute: candidate.beats_per_minute,
                            score: candidate.score,
                        })
                        .collect(),
                },
            }),
            wire::AnswerForm::DraftRefused(wire::DraftRefusal::TooLong {
                frame_limit,
                sample_rate,
            }) => Err(failure(crate::speech::recovery::recording_too_long(
                &self.name,
                frame_limit,
                sample_rate,
            ))),
            wire::AnswerForm::DraftRefused(wire::DraftRefusal::TextTooLarge { limit_bytes }) => {
                Err(failure(crate::speech::recovery::draft_too_large(
                    limit_bytes,
                )))
            }
            wire::AnswerForm::Failed(returned) => Err(failure(returned.message)),
            other => panic!("a draft was answered with {other:?}"),
        })
    }

    fn cancel(&mut self) {}
}

thread_local! {
    /// The bytes of each file made in this process, by its held number.
    static MADE_IN_THIS_PROCESS: RefCell<Vec<(u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

/// The bytes of the file made in this process that is held as `number`.
pub(super) fn made_in_this_process(number: u64) -> Option<Vec<u8>> {
    MADE_IN_THIS_PROCESS.with(|made| {
        made.borrow()
            .iter()
            .find(|(held, _)| *held == number)
            .map(|(_, bytes)| bytes.clone())
    })
}

/// A file being made on its thread; like a worker's, never had in the frame it was begun.
struct FileInThisProcess {
    receiver: std::sync::mpsc::Receiver<evil_render_worker::wire::EncodedAnswer>,
    asked: bool,
    /// The names of the files posted with it, by place.
    names: Vec<String>,
}

impl crate::render_elsewhere::FileHandle for FileInThisProcess {
    fn answer(
        &mut self,
    ) -> Option<Result<crate::render_elsewhere::Made, crate::render_elsewhere::FileNotMade>> {
        use evil_render_worker::wire;
        if !std::mem::replace(&mut self.asked, true) {
            return None;
        }
        let encoded = self.receiver.try_recv().ok()?;
        let decoded = wire::decode_answer(
            &encoded.form,
            wire::AnswerBuffers {
                left: 0,
                right: 0,
                meter_blocks: 0,
            },
        )
        .expect("the answer reads back");
        Some(match decoded.form {
            wire::AnswerForm::Made { figures, size } => {
                assert_eq!(size, encoded.file.len());
                let number = MADE_IN_THIS_PROCESS.with(|made| {
                    let mut made = made.borrow_mut();
                    let number = 1_000 + made.len() as u64;
                    made.push((number, encoded.file));
                    number
                });
                let (entries_made, entries_skipped) = match figures.kind {
                    wire::MadeKind::Zip {
                        entries_made,
                        entries_skipped,
                    } => (entries_made, entries_skipped),
                    wire::MadeKind::Wav | wire::MadeKind::Midi => (0, 0),
                };
                Ok(crate::render_elsewhere::Made {
                    file: crate::files_elsewhere::HeldFile {
                        number,
                        name: String::new(),
                        size: size as u64,
                    },
                    note_count: figures.note_count,
                    track_count: figures.track_count,
                    native_only_automation_events: figures.native_only_automation_events,
                    unsupported_controller_events: figures.unsupported_controller_events,
                    unsupported_mixer_automation_events: figures
                        .unsupported_mixer_automation_events,
                    skipped_drum_notes: figures.skipped_drum_notes,
                    entries_made,
                    entries_skipped,
                })
            }
            wire::AnswerForm::ZipRefused(refusal) => {
                use crate::render_elsewhere::ZipRefusal;
                Err(crate::render_elsewhere::FileNotMade::Refused(
                    match refusal {
                        wire::ZipRefusal::TooLarge { limit_bytes } => {
                            ZipRefusal::TooLarge { limit_bytes }
                        }
                        wire::ZipRefusal::TooManyEntries { limit } => {
                            ZipRefusal::TooManyEntries { limit }
                        }
                        wire::ZipRefusal::NothingToExport => ZipRefusal::NothingToExport,
                        wire::ZipRefusal::NoRoom => ZipRefusal::NoRoom,
                        wire::ZipRefusal::NoStore => ZipRefusal::NoStore,
                    },
                ))
            }
            wire::AnswerForm::Failed(failure) => Err(crate::render_elsewhere::FileNotMade::Failed(
                crate::render_job::RenderError {
                    stage: crate::render_job::RenderStage::Render,
                    message: failure.message,
                    cancelled: failure.cancelled,
                },
            )),
            wire::AnswerForm::FileChanged { place } => Err(
                crate::render_elsewhere::FileNotMade::Failed(file_changed(&self.names, place)),
            ),
            other => panic!("a file was answered with {other:?}"),
        })
    }

    fn cancel(&mut self) {}
}

/// Files made elsewhere when a test says: each one begun is recorded with what it was to make,
/// answered with what the test gives, and its cancellations counted. A render begun through it
/// never answers.
#[derive(Clone, Default)]
pub(super) struct ScriptedMaker(pub(super) Rc<RefCell<MakerScript>>);

#[derive(Default)]
pub(super) struct MakerScript {
    pub(super) begun: Vec<(
        crate::render_elsewhere::RenderRequest,
        crate::render_elsewhere::FileMade,
    )>,
    answer: Option<Result<crate::render_elsewhere::Made, crate::render_elsewhere::FileNotMade>>,
    /// How far the file being made has said it has got.
    pub(super) progress: Option<evil_render::RenderProgress>,
    pub(super) cancelled: usize,
    /// The page has found it keeps no store for zips, or, with `store_unknown`, has not yet
    /// found out.
    pub(super) no_store: bool,
    pub(super) store_unknown: bool,
    pub(super) renders: usize,
    /// Each draft begun: its recording, its tempo and its grid.
    pub(super) drafts: Vec<(crate::files_elsewhere::HeldFile, Option<f64>, u8)>,
    draft_answer: Option<Result<crate::render_elsewhere::Drafted, crate::render_job::RenderError>>,
    pub(super) drafts_cancelled: usize,
}

impl ScriptedMaker {
    pub(super) fn script(&self) -> std::cell::RefMut<'_, MakerScript> {
        self.0.borrow_mut()
    }

    /// The file being made answers with a file held as `number`, of `size` bytes, of `notes`
    /// notes from `tracks` tracks.
    pub(super) fn made(&self, number: u64, size: u64, notes: usize, tracks: usize) {
        self.script().answer = Some(Ok(crate::render_elsewhere::Made {
            file: crate::files_elsewhere::HeldFile {
                number,
                name: String::new(),
                size,
            },
            note_count: notes,
            track_count: tracks,
            native_only_automation_events: 0,
            unsupported_controller_events: 0,
            unsupported_mixer_automation_events: 0,
            skipped_drum_notes: 0,
            entries_made: 0,
            entries_skipped: 0,
        }));
    }

    /// The zip being made answers with a file held as `number`, of `size` bytes, of
    /// `entries_made` entries and `entries_skipped` skipped, and `unsupported_controller_events`
    /// its renders left out.
    pub(super) fn zipped(
        &self,
        number: u64,
        size: u64,
        entries_made: usize,
        entries_skipped: usize,
        unsupported_controller_events: usize,
    ) {
        self.script().answer = Some(Ok(crate::render_elsewhere::Made {
            file: crate::files_elsewhere::HeldFile {
                number,
                name: String::new(),
                size,
            },
            note_count: 0,
            track_count: 0,
            native_only_automation_events: 0,
            unsupported_controller_events,
            unsupported_mixer_automation_events: 0,
            skipped_drum_notes: 0,
            entries_made,
            entries_skipped,
        }));
    }

    pub(super) fn fail(&self, message: &str) {
        self.script().answer = Some(Err(crate::render_elsewhere::FileNotMade::Failed(
            crate::render_job::RenderError {
                stage: crate::render_job::RenderStage::Render,
                message: message.to_owned(),
                cancelled: false,
            },
        )));
    }

    /// The zip being made is refused by its worker.
    pub(super) fn refuse(&self, refusal: crate::render_elsewhere::ZipRefusal) {
        self.script().answer = Some(Err(crate::render_elsewhere::FileNotMade::Refused(refusal)));
    }

    /// The draft being made answers with `project` and `note_count` notes at
    /// `beats_per_minute`, quantized to `grid`.
    pub(super) fn drafted(
        &self,
        project: &Project,
        note_count: usize,
        beats_per_minute: f64,
        grid: u8,
    ) {
        self.script().draft_answer = Some(Ok(crate::render_elsewhere::Drafted {
            project_text: project.to_json_pretty().unwrap(),
            figures: crate::render_elsewhere::DraftFigures {
                beats_per_minute,
                grid,
                note_count,
                quantization_origin_seconds: 0.0,
                tempo_candidates: Vec::new(),
            },
        }));
    }

    /// The draft being made fails with `cause`.
    pub(super) fn draft_fails(&self, cause: &str) {
        self.script().draft_answer = Some(Err(crate::render_job::RenderError {
            stage: crate::render_job::RenderStage::Render,
            message: cause.to_owned(),
            cancelled: false,
        }));
    }
}

impl crate::render_elsewhere::RenderElsewhere for ScriptedMaker {
    fn begin(
        &mut self,
        _request: crate::render_elsewhere::RenderRequest,
    ) -> Box<dyn crate::render_elsewhere::RenderHandle> {
        self.script().renders += 1;
        Box::new(crate::render_elsewhere::Answered(None))
    }

    fn let_go(&mut self, _sound: crate::preview_output::HeldSound) {}

    fn take(
        &mut self,
        _sound: crate::preview_output::HeldSound,
    ) -> Option<evil_synth::StereoSound> {
        None
    }

    fn begin_file(
        &mut self,
        request: crate::render_elsewhere::RenderRequest,
        made: crate::render_elsewhere::FileMade,
    ) -> Box<dyn crate::render_elsewhere::FileHandle> {
        self.script().begun.push((request, made));
        Box::new(ScriptedMade(self.clone()))
    }

    fn begin_draft(
        &mut self,
        recording: &crate::files_elsewhere::HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn crate::render_elsewhere::DraftHandle> {
        self.script()
            .drafts
            .push((recording.clone(), beats_per_minute, grid));
        Box::new(ScriptedDraft(self.clone()))
    }

    fn keeps_zips(&self) -> Option<bool> {
        let script = self.0.borrow();
        (!script.store_unknown).then_some(!script.no_store)
    }
}

struct ScriptedDraft(ScriptedMaker);

impl crate::render_elsewhere::DraftHandle for ScriptedDraft {
    fn answer(
        &mut self,
    ) -> Option<Result<crate::render_elsewhere::Drafted, crate::render_job::RenderError>> {
        self.0.script().draft_answer.take()
    }

    fn cancel(&mut self) {
        self.0.script().drafts_cancelled += 1;
    }
}

struct ScriptedMade(ScriptedMaker);

impl crate::render_elsewhere::FileHandle for ScriptedMade {
    fn answer(
        &mut self,
    ) -> Option<Result<crate::render_elsewhere::Made, crate::render_elsewhere::FileNotMade>> {
        self.0.script().answer.take()
    }

    fn progress(&self) -> Option<evil_render::RenderProgress> {
        self.0.script().progress
    }

    fn cancel(&mut self) {
        self.0.script().cancelled += 1;
    }
}

/// A render on its thread. Like a worker's, its answer is never had in the frame it was begun:
/// a worker's message arrives in a later task of the page's.
struct RenderInThisProcess {
    receiver: std::sync::mpsc::Receiver<evil_render_worker::wire::EncodedAnswer>,
    asked: bool,
    /// The names of the files posted with it, by place.
    names: Vec<String>,
}

impl crate::render_elsewhere::RenderHandle for RenderInThisProcess {
    fn answer(
        &mut self,
    ) -> Option<Result<crate::render_job::RenderSuccess, crate::render_job::RenderError>> {
        use evil_render_worker::wire;
        if !std::mem::replace(&mut self.asked, true) {
            return None;
        }
        let encoded = match self.receiver.try_recv() {
            Ok(encoded) => encoded,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            // A thread that ended without answering is a render that failed, not one still
            // running.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Some(Err(crate::render_job::RenderError {
                    stage: crate::render_job::RenderStage::Render,
                    message: "the render's thread ended without an answer".to_owned(),
                    cancelled: false,
                }));
            }
        };
        let lengths = wire::AnswerBuffers {
            left: encoded.left.len(),
            right: encoded.right.len(),
            meter_blocks: encoded.meter_blocks.len(),
        };
        let decoded = wire::decode_answer(&encoded.form, lengths).expect("the answer reads back");
        Some(match decoded.form {
            wire::AnswerForm::Rendered(form) => Ok(crate::render_job::RenderSuccess::of(
                form.into_output(encoded.left, encoded.right, &encoded.meter_blocks)
                    .expect("the answer's buffers are its own"),
                false,
            )),
            wire::AnswerForm::Failed(failure) => Err(crate::render_job::RenderError {
                stage: match failure.stage {
                    wire::FailureStage::Resolution => crate::render_job::RenderStage::Resolution,
                    wire::FailureStage::Render => crate::render_job::RenderStage::Render,
                },
                message: failure.message,
                cancelled: failure.cancelled,
            }),
            wire::AnswerForm::FileChanged { place } => Err(file_changed(&self.names, place)),
            wire::AnswerForm::Drafted { .. }
            | wire::AnswerForm::DraftRefused(_)
            | wire::AnswerForm::ZipRefused(_)
            | wire::AnswerForm::Made { .. }
            | wire::AnswerForm::Inspected(_) => panic!("a render answered something else"),
        })
    }

    fn cancel(&mut self) {}
}

#[test]
fn a_render_whose_thread_ended_without_an_answer_fails_rather_than_renders_on() {
    use crate::render_elsewhere::RenderHandle;
    let (sender, receiver) = std::sync::mpsc::channel();
    drop(sender);
    let mut render = RenderInThisProcess {
        receiver,
        asked: false,
        names: Vec::new(),
    };
    assert!(
        render.answer().is_none(),
        "nothing is had in the frame it began"
    );
    let failed = render
        .answer()
        .expect("an answer")
        .err()
        .expect("a failure");
    assert_eq!(failed.stage, crate::render_job::RenderStage::Render);
}

impl StudioApp {
    /// An application whose dialogs fail the test if one is asked; `Harness` answers them. It
    /// plays on the desktop's device and reads the desktop's MIDI ports, as the desktop does, and
    /// renders what the browser renders elsewhere through its worker, run in this process.
    pub(super) fn create(
        context: &egui::Context,
        storage: Option<&dyn eframe::Storage>,
        options: LaunchOptions,
        instance: Option<SingleInstance>,
    ) -> Self {
        let dialogs = Box::new(ScriptedDialogs::default());
        let preview_output = Box::new(crate::preview::DesktopPreviewOutput);
        let midi_ports = Box::new(crate::desktop_midi::DesktopMidiPorts::default());
        Self::with_dialogs(
            context,
            storage,
            options,
            instance,
            dialogs,
            preview_output,
            midi_ports,
            Box::new(WorkerInThisProcess),
        )
    }
}

pub(super) const CONTROL: egui::Modifiers = egui::Modifiers {
    alt: false,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};

pub(super) struct Harness {
    pub(super) context: egui::Context,
    pub(super) app: StudioApp,
    pub(super) frame: eframe::Frame,
    pub(super) time: f64,
    pub(super) output: egui::FullOutput,
    /// The window's width in points; the narrowest the window allows is 900.
    pub(super) width: f32,
    pub(super) height: f32,
    /// The application's dialogs: what each was asked, and the answers queued for the next.
    pub(super) dialogs: ScriptedDialogs,
}

pub(super) fn note_at(pitch: u8, start_tick: u64, duration_ticks: u64) -> evil_project::Note {
    evil_project::Note {
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

pub(super) fn project_with(tracks: &[&[evil_project::Note]]) -> Project {
    let mut project = Project::new("Keys");
    for (index, notes) in tracks.iter().enumerate() {
        let name = format!("Track {}", index + 1);
        let instrument = project
            .add_instrument(Instrument::synth(&name, "lead"))
            .unwrap();
        project
            .add_track(Track {
                name,
                instrument,
                notes: notes.to_vec(),
                ..Track::default()
            })
            .unwrap();
    }
    project
}

pub(super) fn press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

pub(super) fn repeat(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: egui::Modifiers::NONE,
    }
}

pub(super) fn release(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

pub(super) fn plain(key: egui::Key) -> egui::Event {
    press(key, egui::Modifiers::NONE)
}

impl Harness {
    pub(super) fn new(project: Project) -> Self {
        let mut harness = Self::unopened(project);
        harness.app.select_view(View::Notes);
        harness.run(vec![]);
        harness.run(vec![]);
        harness
    }

    /// Before its first frame, with no view asked for.
    pub(super) fn unopened(project: Project) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let dialogs = ScriptedDialogs::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.dialogs = Box::new(dialogs.clone());
        app.project = project;
        app.reset_history();
        app.roll = RollState::default();
        app.show_about = false;
        Self {
            context,
            app,
            frame: eframe::Frame::_new_kittest(),
            time: 0.0,
            output: egui::FullOutput::default(),
            width: 1440.0,
            height: 900.0,
            dialogs,
        }
    }

    /// One frame. Every first press in it is released at the end of the frame, as a tap is:
    /// egui counts a press of a key still down as a repeat.
    pub(super) fn run(&mut self, mut events: Vec<egui::Event>) {
        let releases: Vec<_> = events
            .iter()
            .filter_map(|event| match *event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers,
                }),
                _ => None,
            })
            .collect();
        events.extend(releases);
        self.run_holding(events);
    }

    /// One frame whose keys stay down: the first press of a hold.
    pub(super) fn run_holding(&mut self, events: Vec<egui::Event>) {
        self.time += 0.1;
        let Self {
            context,
            app,
            frame,
            time,
            width,
            height,
            ..
        } = self;
        let mut raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(*width, *height),
            )),
            time: Some(*time),
            events,
            ..Default::default()
        };
        // As eframe does before every frame.
        eframe::App::raw_input_hook(app, context, &mut raw_input);
        self.output = crate::headless_frame::run(context, raw_input, |ui| app.ui(ui, frame));
    }

    /// A key, then the frame its name waits for.
    pub(super) fn key(&mut self, event: egui::Event) {
        self.run(vec![event]);
        self.run(vec![]);
    }

    /// F6 until the roll has focus: three presses from nothing focused, fewer from a region.
    pub(super) fn focus_roll(&mut self) {
        for _ in 0..3 {
            if self.roll_focused() {
                break;
            }
            self.run(vec![plain(egui::Key::F6)]);
        }
        assert!(self.roll_focused(), "F6 reaches the roll");
    }

    pub(super) fn roll_focused(&self) -> bool {
        self.app.roll.widget_id.is_some() && self.focused() == self.app.roll.widget_id
    }

    pub(super) fn focused(&self) -> Option<egui::Id> {
        self.context.memory(|memory| memory.focused())
    }

    pub(super) fn cursor(&self) -> Option<usize> {
        let context =
            piano_roll::sequence_context(&self.app.project, &self.app.roll, self.app.document);
        self.app.roll.cursor.index(context)
    }

    /// Every selected note of the sequence the roll shows.
    pub(super) fn selected(&self) -> Vec<usize> {
        let context =
            piano_roll::sequence_context(&self.app.project, &self.app.roll, self.app.document);
        self.app.roll.cursor.selection(context).notes().to_vec()
    }

    pub(super) fn notes(&self, track: usize) -> &[evil_project::Note] {
        &self.app.project.tracks[track].notes
    }

    pub(super) fn nodes(&self) -> Vec<accesskit::Node> {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter().map(|(_, node)| node.clone()))
            .collect()
    }

    pub(super) fn roll_name(&self) -> String {
        self.nodes()
            .into_iter()
            .find(|node| node.role() == accesskit::Role::Canvas)
            .and_then(|node| node.label().map(str::to_owned))
            .unwrap_or_default()
    }

    pub(super) fn announcements(&self) -> Vec<String> {
        self.nodes()
            .into_iter()
            .filter(|node| node.live() == Some(accesskit::Live::Polite))
            .filter_map(|node| node.value().map(str::to_owned))
            .collect()
    }

    /// A node of last frame's accessibility tree, by its name.
    pub(super) fn node(&self, label: &str) -> (accesskit::NodeId, accesskit::Node) {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(_, node)| node.label() == Some(label))
            .cloned()
            .unwrap_or_else(|| panic!("no node named {label:?}"))
    }

    /// A node of last frame's accessibility tree, by its widget.
    pub(super) fn node_of(&self, widget: egui::Id) -> Option<accesskit::Node> {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(id, _)| *id == widget.accesskit_id())
            .map(|(_, node)| node.clone())
    }

    pub(super) fn enabled(&self, label: &str) -> bool {
        !self.node(label).1.is_disabled()
    }

    pub(super) fn node_with_value(&self, value: f64) -> accesskit::NodeId {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(_, node)| node.numeric_value() == Some(value))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no value box holding {value}"))
    }

    pub(super) fn action(
        &mut self,
        node: accesskit::NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) {
        self.run(vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node: node,
                data,
            },
        )]);
    }

    /// Clicks the one node with this name. A name two nodes carry is refused: which of them
    /// the tree lists first is not something a test may lean on.
    pub(super) fn click(&mut self, label: &str) {
        let carrying = self
            .output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .filter(|(_, node)| node.label() == Some(label))
            .count();
        assert!(carrying <= 1, "{carrying} nodes are named {label:?}");
        let node = self.node(label).0;
        self.action(node, accesskit::Action::Click, None);
    }

    /// Clicks one of several nodes that share a name, counted from 0 in reading order: top to
    /// bottom, then left to right.
    pub(super) fn click_in_reading_order(&mut self, label: &str, position: usize) {
        let mut carrying: Vec<(accesskit::NodeId, accesskit::Rect)> = self
            .output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .filter(|(_, node)| node.label() == Some(label))
            .map(|(id, node)| (*id, node.bounds().unwrap_or_default()))
            .collect();
        carrying.sort_by(|(_, first), (_, second)| {
            first
                .y0
                .total_cmp(&second.y0)
                .then(first.x0.total_cmp(&second.x0))
        });
        let node = carrying
            .get(position)
            .unwrap_or_else(|| panic!("{} nodes are named {label:?}", carrying.len()))
            .0;
        self.action(node, accesskit::Action::Click, None);
    }

    pub(super) fn toolbar_click_without_polling(&mut self, node: accesskit::NodeId) {
        let _ = crate::headless_frame::run(
            &self.context,
            egui::RawInput {
                events: vec![egui::Event::AccessKitActionRequest(
                    accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: node,
                        data: None,
                    },
                )],
                ..Default::default()
            },
            |ui| crate::layout::within_the_safe_area(ui, |ui| self.app.bars(ui)),
        );
    }

    pub(super) fn node_with_role(&self, role: accesskit::Role) -> accesskit::NodeId {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(_, node)| node.role() == role)
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no {role:?} node"))
    }

    /// Previews from now on play on a scripted output, which the test holds.
    pub(super) fn play_on_a_scripted_output(&mut self) -> ScriptedOutput {
        let output = ScriptedOutput::default();
        self.app.preview_output = Box::new(output.clone());
        output
    }

    /// The MIDI input from now on reads its ports from `midi`, which the test holds.
    pub(super) fn read_midi_from(&mut self, midi: &crate::midi_input::scripted::ScriptedMidi) {
        self.app.midi_input = crate::midi_input::MidiInput::new(Box::new(midi.clone()));
    }

    /// Whether the transport started; stopped again at once, so a test never reaches audio.
    pub(super) fn transport_started_then_stopped(&mut self) -> bool {
        let started = self.app.render_job.is_some() || self.app.preview.is_some();
        self.app.stop_preview();
        started
    }
}

/// What the scripted files were asked, and what they answer next. Each pick, read, save and
/// abandoned write is a handle of its own, numbered as it is begun: an answer goes to the one
/// handle the test means and to no other, and at most one pick, one read and one save may be held
/// at once, so a handle the application forgot to drop, or polled after replacing it, fails.
#[derive(Default)]
pub(super) struct FilesScript {
    pub(super) writes: bool,
    /// The front end's clock, which a test moves.
    pub(super) local_time: crate::render_elsewhere::LocalTime,
    /// A picker refused to open: a new file is downloaded, one already chosen still written.
    pub(super) picker_refused: bool,
    /// Each pick begun: the extensions it was for.
    pub(super) picks: Vec<Vec<String>>,
    next_handle: usize,
    live_pick: Option<usize>,
    pick_answer: Option<(usize, crate::files_elsewhere::Picked)>,
    /// Picks and reads dropped before they answered.
    pub(super) dropped_picks: usize,
    pub(super) dropped_reads: usize,
    /// Each read begun: the file and the most it was to read.
    pub(super) reads: Vec<(crate::files_elsewhere::HeldFile, u64)>,
    live_read: Option<usize>,
    read_answer: Option<(usize, crate::files_elsewhere::ReadAnswer)>,
    pub(super) let_go: Vec<crate::files_elsewhere::HeldFile>,
    /// Each file the application made and had held, with its bytes.
    pub(super) held: Vec<(crate::files_elsewhere::HeldFile, Vec<u8>)>,
    /// Each save begun: where, and the name offered; and the kind of file each was for.
    pub(super) saves: Vec<(crate::files_elsewhere::SaveTo, String)>,
    pub(super) save_kinds: Vec<crate::files_elsewhere::FileKind>,
    /// Each held file given as a body.
    pub(super) held_bodies: Vec<crate::files_elsewhere::HeldFile>,
    live_save: Option<usize>,
    save_wants: Option<(usize, crate::files_elsewhere::SaveWants)>,
    save_chosen: Option<(usize, String)>,
    save_answer: Option<(usize, crate::files_elsewhere::SaveAnswer)>,
    /// Each body given, as text.
    pub(super) bodies: Vec<String>,
    pub(super) replaced: usize,
    /// Saves dropped before they answered, and those abandoned after their body was given.
    pub(super) dropped_saves: usize,
    pub(super) abandoned: usize,
    /// Abandoned writes not yet settled, oldest first.
    live_abandoned: Vec<usize>,
    abandoned_settles: Option<(usize, bool)>,
    pub(super) forgotten: Vec<crate::files_elsewhere::SavePlace>,
    /// Each pick of several begun: the kind it was for.
    pub(super) several_picks: Vec<crate::files_elsewhere::FileKind>,
    /// Each inspection begun: the file and the kind it was to be inspected as.
    pub(super) inspections: Vec<(crate::files_elsewhere::HeldFile, evil_render::SourceKind)>,
    live_inspection: Option<usize>,
    inspection_answer: Option<(usize, Result<crate::files_elsewhere::Inspected, String>)>,
    /// Inspections dropped before they answered.
    pub(super) dropped_inspections: usize,
    /// Each inspection is answered at once by the worker's own, from the bytes this process
    /// holds for the file, rather than when the test says.
    pub(super) inspects_in_this_process: bool,
}

impl FilesScript {
    fn number_a_handle(&mut self) -> usize {
        self.next_handle += 1;
        self.next_handle
    }
}

/// Files a test chooses, reads and writes for the application, as a page would, answering when
/// the test says.
#[derive(Clone, Default)]
pub(super) struct ScriptedFiles(pub(super) Rc<RefCell<FilesScript>>);

impl ScriptedFiles {
    pub(super) fn script(&self) -> std::cell::RefMut<'_, FilesScript> {
        self.0.borrow_mut()
    }

    /// Answers the pick that is held.
    pub(super) fn answer_pick(&self, answer: crate::files_elsewhere::Picked) {
        let held = self.0.borrow().live_pick.expect("no pick is held");
        self.script().pick_answer = Some((held, answer));
    }

    /// Picks a file of `text`, held as number `number`, its size the text's.
    pub(super) fn pick_text(&self, number: u64, name: &str, text: &str) {
        self.answer_pick(crate::files_elsewhere::Picked::Picked(
            crate::files_elsewhere::HeldFile {
                number,
                name: name.to_owned(),
                size: text.len() as u64,
            },
        ));
    }

    /// Answers the read that is held.
    pub(super) fn answer_read(&self, answer: crate::files_elsewhere::ReadAnswer) {
        let held = self.0.borrow().live_read.expect("no read is held");
        self.script().read_answer = Some((held, answer));
    }

    /// Says what the save that is held wants.
    pub(super) fn want(&self, wants: crate::files_elsewhere::SaveWants) {
        let held = self.0.borrow().live_save.expect("no save is held");
        self.script().save_wants = Some((held, wants));
    }

    /// Says the held save's place was chosen, as the file `name`.
    pub(super) fn choose(&self, name: &str) {
        let held = self.0.borrow().live_save.expect("no save is held");
        self.script().save_chosen = Some((held, name.to_owned()));
    }

    /// Answers the save that is held.
    pub(super) fn answer_save(&self, answer: crate::files_elsewhere::SaveAnswer) {
        let held = self.0.borrow().live_save.expect("no save is held");
        self.script().save_answer = Some((held, answer));
    }

    /// Settles the oldest abandoned write that has not settled.
    pub(super) fn settle_abandoned(&self, landed: bool) {
        let oldest = *self
            .0
            .borrow()
            .live_abandoned
            .first()
            .expect("no abandoned write is unsettled");
        self.script().abandoned_settles = Some((oldest, landed));
    }

    /// Answers the inspection that is held.
    pub(super) fn answer_inspection(
        &self,
        answer: Result<crate::files_elsewhere::Inspected, String>,
    ) {
        let held = self
            .0
            .borrow()
            .live_inspection
            .expect("no inspection is held");
        self.script().inspection_answer = Some((held, answer));
    }

    pub(super) fn inspection_held(&self) -> bool {
        self.0.borrow().live_inspection.is_some()
    }

    pub(super) fn pick_held(&self) -> bool {
        self.0.borrow().live_pick.is_some()
    }

    pub(super) fn read_held(&self) -> bool {
        self.0.borrow().live_read.is_some()
    }

    pub(super) fn save_held(&self) -> bool {
        self.0.borrow().live_save.is_some()
    }

    /// Abandoned writes that have not settled.
    pub(super) fn abandoned_unsettled(&self) -> usize {
        self.0.borrow().live_abandoned.len()
    }
}

/// An answer for handle `number`, taken only by that handle.
fn take_for<Answer>(slot: &mut Option<(usize, Answer)>, number: usize) -> Option<Answer> {
    match slot.take() {
        Some((meant, answer)) if meant == number => Some(answer),
        other => {
            *slot = other;
            None
        }
    }
}

impl crate::files_elsewhere::FilesElsewhere for ScriptedFiles {
    fn pick(
        &mut self,
        kind: crate::files_elsewhere::FileKind,
    ) -> Box<dyn crate::files_elsewhere::PickHandle> {
        let mut script = self.script();
        assert!(
            script.live_pick.is_none(),
            "a pick was begun while another was held"
        );
        script.picks.push(
            kind.extensions()
                .iter()
                .map(|extension| (*extension).to_owned())
                .collect(),
        );
        let number = script.number_a_handle();
        script.live_pick = Some(number);
        Box::new(ScriptedPick {
            files: self.clone(),
            number,
            answered: false,
        })
    }

    fn pick_several(
        &mut self,
        kind: crate::files_elsewhere::FileKind,
    ) -> Box<dyn crate::files_elsewhere::PickHandle> {
        let handle = self.pick(kind);
        self.script().several_picks.push(kind);
        handle
    }

    fn inspect(
        &mut self,
        file: &crate::files_elsewhere::HeldFile,
        kind: evil_render::SourceKind,
    ) -> Box<dyn crate::files_elsewhere::InspectHandle> {
        let mut script = self.script();
        assert!(
            script.live_inspection.is_none(),
            "an inspection was begun while another was held"
        );
        script.inspections.push((file.clone(), kind));
        let number = script.number_a_handle();
        script.live_inspection = Some(number);
        if script.inspects_in_this_process {
            script.inspection_answer = Some((number, inspected_in_this_process(file, kind)));
        }
        Box::new(ScriptedInspection {
            files: self.clone(),
            number,
            answered: false,
        })
    }

    fn read(
        &mut self,
        file: &crate::files_elsewhere::HeldFile,
        at_most: u64,
    ) -> Box<dyn crate::files_elsewhere::ReadHandle> {
        let mut script = self.script();
        assert!(
            script.live_read.is_none(),
            "a read was begun while another was held"
        );
        script.reads.push((file.clone(), at_most));
        let number = script.number_a_handle();
        script.live_read = Some(number);
        Box::new(ScriptedRead {
            files: self.clone(),
            number,
            answered: false,
        })
    }

    fn hold(&mut self, name: &str, bytes: Vec<u8>) -> crate::files_elsewhere::HeldFile {
        let mut script = self.script();
        let file = crate::files_elsewhere::HeldFile {
            // Apart from the numbers the tests give the files they pick.
            number: 1_000 + script.number_a_handle() as u64,
            name: name.to_owned(),
            size: bytes.len() as u64,
        };
        hold_file_in_this_process(file.number, bytes.clone());
        script.held.push((file.clone(), bytes));
        file
    }

    fn let_go(&mut self, file: crate::files_elsewhere::HeldFile) {
        self.script().let_go.push(file);
    }

    fn save(
        &mut self,
        to: crate::files_elsewhere::SaveTo,
        name: &str,
        kind: crate::files_elsewhere::FileKind,
    ) -> Box<dyn crate::files_elsewhere::SaveHandle> {
        let mut script = self.script();
        assert!(
            script.live_save.is_none(),
            "a save was begun while another was held"
        );
        script.saves.push((to, name.to_owned()));
        script.save_kinds.push(kind);
        let number = script.number_a_handle();
        script.live_save = Some(number);
        Box::new(ScriptedSave {
            files: self.clone(),
            number,
            answered: false,
            abandoned: false,
        })
    }

    fn forget(&mut self, place: crate::files_elsewhere::SavePlace) {
        self.script().forgotten.push(place);
    }

    fn local_time(&self) -> crate::render_elsewhere::LocalTime {
        self.0.borrow().local_time
    }

    fn saves_by(&self) -> crate::files_elsewhere::SavesBy {
        let script = self.0.borrow();
        if script.picker_refused {
            crate::files_elsewhere::SavesBy::DownloadingNewFiles
        } else if script.writes {
            crate::files_elsewhere::SavesBy::Writing
        } else {
            crate::files_elsewhere::SavesBy::Downloading
        }
    }
}

struct ScriptedPick {
    files: ScriptedFiles,
    number: usize,
    answered: bool,
}

impl crate::files_elsewhere::PickHandle for ScriptedPick {
    fn answer(&mut self) -> Option<crate::files_elsewhere::Picked> {
        let answer = take_for(&mut self.files.script().pick_answer, self.number);
        self.answered |= answer.is_some();
        answer
    }
}

impl Drop for ScriptedPick {
    fn drop(&mut self) {
        let mut script = self.files.script();
        if script.live_pick == Some(self.number) {
            script.live_pick = None;
        }
        take_for(&mut script.pick_answer, self.number);
        if !self.answered {
            script.dropped_picks += 1;
        }
    }
}

struct ScriptedInspection {
    files: ScriptedFiles,
    number: usize,
    answered: bool,
}

impl crate::files_elsewhere::InspectHandle for ScriptedInspection {
    fn answer(&mut self) -> Option<Result<crate::files_elsewhere::Inspected, String>> {
        let answer = take_for(&mut self.files.script().inspection_answer, self.number);
        self.answered |= answer.is_some();
        answer
    }
}

impl Drop for ScriptedInspection {
    fn drop(&mut self) {
        let mut script = self.files.script();
        if script.live_inspection == Some(self.number) {
            script.live_inspection = None;
        }
        take_for(&mut script.inspection_answer, self.number);
        if !self.answered {
            script.dropped_inspections += 1;
        }
    }
}

struct ScriptedRead {
    files: ScriptedFiles,
    number: usize,
    answered: bool,
}

impl crate::files_elsewhere::ReadHandle for ScriptedRead {
    fn answer(&mut self) -> Option<crate::files_elsewhere::ReadAnswer> {
        let answer = take_for(&mut self.files.script().read_answer, self.number);
        self.answered |= answer.is_some();
        answer
    }
}

impl Drop for ScriptedRead {
    fn drop(&mut self) {
        let mut script = self.files.script();
        if script.live_read == Some(self.number) {
            script.live_read = None;
        }
        take_for(&mut script.read_answer, self.number);
        if !self.answered {
            script.dropped_reads += 1;
        }
    }
}

struct ScriptedSave {
    files: ScriptedFiles,
    number: usize,
    answered: bool,
    abandoned: bool,
}

impl crate::files_elsewhere::SaveHandle for ScriptedSave {
    fn wants(&mut self) -> Option<crate::files_elsewhere::SaveWants> {
        take_for(&mut self.files.script().save_wants, self.number)
    }

    fn chosen(&mut self) -> Option<String> {
        take_for(&mut self.files.script().save_chosen, self.number)
    }

    fn give(&mut self, body: crate::files_elsewhere::SaveBody) {
        let mut script = self.files.script();
        match body {
            crate::files_elsewhere::SaveBody::Bytes(bytes) => script
                .bodies
                .push(String::from_utf8(bytes).expect("a project is text")),
            crate::files_elsewhere::SaveBody::Held(file) => script.held_bodies.push(file),
        }
    }

    fn replace(&mut self) {
        self.files.script().replaced += 1;
    }

    fn answer(&mut self) -> Option<crate::files_elsewhere::SaveAnswer> {
        let answer = take_for(&mut self.files.script().save_answer, self.number);
        self.answered |= answer.is_some();
        answer
    }

    fn abandon(mut self: Box<Self>) -> Box<dyn crate::files_elsewhere::AbandonedWrite> {
        self.abandoned = true;
        let mut script = self.files.script();
        script.abandoned += 1;
        script.live_abandoned.push(self.number);
        drop(script);
        Box::new(ScriptedAbandoned {
            files: self.files.clone(),
            number: self.number,
        })
    }
}

impl Drop for ScriptedSave {
    fn drop(&mut self) {
        let mut script = self.files.script();
        if script.live_save == Some(self.number) {
            script.live_save = None;
        }
        if !self.abandoned && !self.answered {
            script.dropped_saves += 1;
        }
        take_for(&mut script.save_wants, self.number);
        take_for(&mut script.save_chosen, self.number);
        take_for(&mut script.save_answer, self.number);
    }
}

struct ScriptedAbandoned {
    files: ScriptedFiles,
    number: usize,
}

impl crate::files_elsewhere::AbandonedWrite for ScriptedAbandoned {
    fn settled(&mut self) -> Option<bool> {
        let mut script = self.files.script();
        let landed = take_for(&mut script.abandoned_settles, self.number);
        if landed.is_some() {
            script
                .live_abandoned
                .retain(|number| *number != self.number);
        }
        landed
    }
}

/// A take of the shown track that began `ago`.
pub(super) fn begin_a_take(harness: &mut Harness, ago: std::time::Duration) -> web_time::Instant {
    let started_at = web_time::Instant::now() - ago;
    harness.app.recorder = Some(crate::recording::Recorder::new(
        crate::recording::RecordingTarget::Track(0),
        0,
        96_000,
        None,
    ));
    harness.app.recording_snapshot = Some(harness.app.editor_snapshot());
    harness.app.transport.start_tick = 0;
    harness.app.transport.end_tick = 96_000;
    harness.app.recording_started_at = Some(started_at);
    started_at
}
