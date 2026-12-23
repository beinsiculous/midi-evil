//! The local socket a terminal session's tool server reaches the application through. One
//! request per connection, one connection at a time, each handed to the frame thread through a
//! single slot. What a request means is `commands`' business, not this file's.

use std::io::{ErrorKind, Read, Result as IoResult, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SOCKET_NAME: &str = "midi-evil-harness.sock";
const MAX_REQUEST_BYTES: usize = 1024 * 1024;
// Short under test, so the tests of a client or a frame that never comes do not wait out the
// real patience.
const CLIENT_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 500 } else { 2_000 });
const FRAME_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 500 } else { 5_000 });

struct Pending {
    line: String,
    reply: Sender<String>,
}

type Slot = Arc<Mutex<Option<Pending>>>;

pub(super) struct Control {
    slot: Slot,
    path: PathBuf,
    closed: Arc<AtomicBool>,
}

/// A refusal in the shape every answer has, for the transport's own failures and the commands'.
pub(super) fn refusal(code: &str, message: impl std::fmt::Display) -> String {
    serde_json::json!({"ok": false, "error": code, "message": message.to_string()}).to_string()
}

impl Control {
    /// Listens in the user's runtime directory, which only that user can open. `None` without
    /// one: there is no shared-directory fallback. `wake` asks for a frame, from any thread.
    pub(super) fn start(wake: impl Fn() + Send + 'static) -> IoResult<Option<Self>> {
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(directory) if !directory.is_empty() => {
                Self::start_at(Path::new(&directory).join(SOCKET_NAME), wake)
            }
            _ => Ok(None),
        }
    }

    /// `None` when another process already answers at `path`; a file nothing answers at is a
    /// crashed process's and is replaced.
    pub(super) fn start_at(
        path: PathBuf,
        wake: impl Fn() + Send + 'static,
    ) -> IoResult<Option<Self>> {
        if UnixStream::connect(&path).is_ok() {
            return Ok(None);
        }
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        let slot = Slot::default();
        let closed = Arc::new(AtomicBool::new(false));
        let (thread_slot, thread_closed) = (slot.clone(), closed.clone());
        std::thread::Builder::new()
            .name("harness-control".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if thread_closed.load(Ordering::Relaxed) {
                        break;
                    }
                    match stream {
                        Ok(stream) => converse(stream, &thread_slot, &wake),
                        // A failing accept must not spin the thread.
                        Err(_) => std::thread::sleep(Duration::from_millis(100)),
                    }
                }
            })?;
        Ok(Some(Self { slot, path, closed }))
    }

    /// Offers the waiting request, if there is one, to `answer` on the frame thread. `None`
    /// from `answer` leaves the request waiting for a later frame, and `serve` says so.
    pub(super) fn serve(&self, answer: impl FnOnce(&str) -> Option<String>) -> bool {
        let mut slot = lock(&self.slot);
        // Out of the slot while it is handled: if `answer` panics, the reply's sender drops
        // with it and the caller hears that the outcome is unknown, never that nothing ran.
        let Some(pending) = slot.take() else {
            return false;
        };
        match answer(&pending.line) {
            Some(text) => {
                let _ = pending.reply.send(text);
                false
            }
            None => {
                *slot = Some(pending);
                true
            }
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Relaxed);
        // Unblocks the accept so the thread sees it is closed.
        let _ = UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

/// A frame that panicked mid-request poisons the slot, which then holds nothing.
fn lock(slot: &Slot) -> MutexGuard<'_, Option<Pending>> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn converse(mut stream: UnixStream, slot: &Slot, wake: &impl Fn()) {
    let _ = stream.set_read_timeout(Some(CLIENT_PATIENCE));
    let _ = stream.set_write_timeout(Some(CLIENT_PATIENCE));
    let answer = match read_request(&mut stream) {
        // A connection that says nothing is a probe for whether anyone listens here.
        Ok(line) if line.is_empty() => return,
        Ok(line) => ask_the_frame(line, slot, wake),
        Err(message) => refusal("invalid", message),
    };
    let _ = stream.write_all(answer.as_bytes());
    let _ = stream.write_all(b"\n");
}

/// One line, bounded in size and in time whatever the client sends or withholds.
fn read_request(stream: &mut impl Read) -> Result<String, &'static str> {
    let deadline = Instant::now() + CLIENT_PATIENCE;
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let read = match stream.read(&mut chunk) {
            Ok(read) => read,
            Err(_) => return Err("The request did not arrive in time."),
        };
        // Scan only new bytes. Rescanning the entire prefix can exhaust the client deadline.
        let end = chunk[..read].iter().position(|&byte| byte == b'\n');
        let count = end.unwrap_or(read);
        if bytes.len() + count > MAX_REQUEST_BYTES {
            return Err("The request is larger than 1 MiB.");
        }
        bytes.extend_from_slice(&chunk[..count]);
        if read == 0 || end.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            return Err("The request did not arrive in time.");
        }
    }
    String::from_utf8(bytes).map_err(|_| "The request is not UTF-8.")
}

fn ask_the_frame(line: String, slot: &Slot, wake: &impl Fn()) -> String {
    let (reply, answers) = mpsc::channel();
    *lock(slot) = Some(Pending { line, reply });
    wake();
    // An error here is the patience running out, or the frame panicking with the request.
    if let Ok(answer) = answers.recv_timeout(FRAME_PATIENCE) {
        return answer;
    }
    // Still in the slot: it was never begun, and taking it back means it never will be.
    if lock(slot).take().is_some() {
        return refusal(
            "busy",
            "MIDI Evil did not take the request within 5 seconds, and nothing was changed. \
             Bring its window into view, or finish what it is waiting on, and try again.",
        );
    }
    // Begun on the frame thread: its answer is the truth, however late.
    answers.recv().unwrap_or_else(|_| {
        refusal(
            "unknown_outcome",
            "MIDI Evil stopped while handling the request. Read the song again before \
             changing anything.",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    fn started(directory: &tempfile::TempDir) -> (Control, PathBuf) {
        let path = directory.path().join("control.sock");
        let control = Control::start_at(path.clone(), || {}).unwrap().unwrap();
        (control, path)
    }

    fn send(path: &Path, request: &[u8]) -> std::thread::JoinHandle<String> {
        let mut stream = UnixStream::connect(path).unwrap();
        stream.write_all(request).unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        std::thread::spawn(move || {
            let mut line = String::new();
            std::io::BufReader::new(stream)
                .read_line(&mut line)
                .unwrap();
            line.trim_end().to_owned()
        })
    }

    fn serve_once(control: &Control, answer: impl Fn(&str) -> Option<String>) {
        for _ in 0..200 {
            let mut served = false;
            control.serve(|line| {
                served = true;
                answer(line)
            });
            if served {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no request reached the slot");
    }

    #[test]
    fn a_request_is_answered_on_the_serving_thread_and_a_deferred_one_waits() {
        let directory = tempfile::tempdir().unwrap();
        let (control, path) = started(&directory);
        let client = send(&path, b"first\nignored tail");
        serve_once(&control, |_| None);
        serve_once(&control, |line| Some(format!("answered {line}")));
        assert_eq!(client.join().unwrap(), "answered first");
        let mut offered = false;
        control.serve(|_| {
            offered = true;
            None
        });
        assert!(!offered, "an answered request leaves the slot");
    }

    #[test]
    fn a_request_nobody_takes_is_taken_back_and_can_never_run() {
        let directory = tempfile::tempdir().unwrap();
        let (control, path) = started(&directory);
        let client = send(&path, b"late\n");
        let answer = client.join().unwrap();
        assert!(answer.contains(r#""error":"busy""#), "{answer}");
        let mut offered = false;
        control.serve(|_| {
            offered = true;
            Some("applied".into())
        });
        assert!(!offered, "a request answered busy is gone from the slot");
    }

    #[test]
    fn a_frame_that_panics_with_a_request_leaves_its_outcome_unknown() {
        let directory = tempfile::tempdir().unwrap();
        let (control, path) = started(&directory);
        let client = send(&path, b"doomed\n");
        for _ in 0..200 {
            let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                control.serve(|_| panic!("the frame fails with the request in hand"))
            }));
            if served.is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let answer = client.join().unwrap();
        assert!(answer.contains(r#""error":"unknown_outcome""#), "{answer}");
        assert!(!control.serve(|_| Some("applied".into())), "it is gone");
    }

    #[test]
    fn line_limit_excludes_the_delimiter_and_applies_even_in_the_last_chunk() {
        let mut request = vec![b'a'; MAX_REQUEST_BYTES];
        request.extend_from_slice(b"\ntrailing");
        assert_eq!(
            read_request(&mut request.as_slice()).unwrap().len(),
            MAX_REQUEST_BYTES
        );
        request.insert(MAX_REQUEST_BYTES, b'a');
        assert_eq!(
            read_request(&mut request.as_slice()).err(),
            Some("The request is larger than 1 MiB.")
        );
    }

    #[test]
    fn oversized_and_malformed_requests_never_reach_the_slot() {
        let directory = tempfile::tempdir().unwrap();
        let (control, path) = started(&directory);
        // One byte over, so the listener has read every byte before it refuses.
        let oversized = send(&path, &vec![b'a'; MAX_REQUEST_BYTES + 1]);
        assert!(oversized.join().unwrap().contains("larger than 1 MiB"));
        let malformed = send(&path, b"\xff\xfe\n");
        assert!(malformed.join().unwrap().contains("not UTF-8"));
        let mut offered = false;
        control.serve(|_| {
            offered = true;
            None
        });
        assert!(!offered);
    }

    #[test]
    fn a_silent_client_is_dropped_and_the_next_is_served() {
        let directory = tempfile::tempdir().unwrap();
        let (control, path) = started(&directory);
        let silent = UnixStream::connect(&path).unwrap();
        let client = send(&path, b"after\n");
        serve_once(&control, |line| Some(line.to_owned()));
        assert_eq!(client.join().unwrap(), "after");
        drop(silent);
    }

    #[test]
    fn a_stale_file_is_replaced_and_a_live_listener_is_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("control.sock");
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists(), "the crashed process left its file");
        let control = Control::start_at(path.clone(), || {}).unwrap().unwrap();
        assert!(Control::start_at(path.clone(), || {}).unwrap().is_none());
        let client = send(&path, b"still mine\n");
        serve_once(&control, |line| Some(line.to_owned()));
        assert_eq!(client.join().unwrap(), "still mine");
        drop(control);
        assert!(!path.exists());
    }
}
