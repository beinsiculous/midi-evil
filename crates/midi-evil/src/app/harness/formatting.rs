//! Format one reviewed Rust file in memory. Only the source review can publish its output.
use super::{
    markdown::Reference,
    proposal::{Excerpt, Review, Workflow},
    source::{LIMIT, Original},
};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
const FAILED: &str = "Formatting failed. Check rustfmt and the Rust 2024 syntax.";
const ARGS: [&str; 6] = [
    "--edition",
    "2024",
    "--emit",
    "stdout",
    "--config",
    "skip_children=true,newline_style=Unix",
];
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Format {
    source: Arc<Original>,
    target: Reference,
    pending: Option<Receiver<Result<Workflow>>>,
    cancel: Option<mpsc::Sender<()>>,
}
impl Format {
    pub fn new(source: Arc<Original>, target: Reference) -> Self {
        Self {
            source,
            target,
            pending: None,
            cancel: None,
        }
    }
    pub fn prompt(&self) -> String {
        format!(
            "Preview formatting for this file only?\n{}\n\nrustfmt {} --config-path rustfmt.toml\nEmpty temporary directory with default configuration. Input via stdin. Timeout 20s. Review separately before writing.",
            self.source.path.to_string_lossy().escape_default(),
            ARGS.join(" ")
        )
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn start(&mut self) -> Result<()> {
        if self.busy() {
            return Ok(());
        }
        let source = self.source.clone();
        let target = self.target.clone();
        let (send, receive) = mpsc::channel();
        let (cancel, closed) = mpsc::channel();
        std::thread::Builder::new()
            .name("format-source".into())
            .spawn(move || {
                let _ = send.send(format_file(source, target, closed));
            })
            .map_err(|_| FAILED)?;
        self.pending = Some(receive);
        self.cancel = Some(cancel);
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Result<Workflow>> {
        match self.pending.as_ref()?.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(FAILED)),
        }
    }
}

pub(super) fn eligible(source: &Original, target: &Reference) -> bool {
    target.path.ends_with(".rs")
        && super::project_files::eligible(&target.path)
        && !source.lines.is_empty()
        && source.identity.is_some()
        && !source.metadata.permissions().readonly()
}

fn format_file(
    source: Arc<Original>,
    mut target: Reference,
    closed: Receiver<()>,
) -> Result<Workflow> {
    if !eligible(&source, &target) {
        return Err("Choose a writable Rust source file.");
    }
    target.line = 1;
    let mut excerpt = Excerpt::from_source(source.clone(), target, 0..=0, true)?;
    excerpt.current()?;
    let original = &source.text;
    let normalized = original
        .strip_prefix('\u{feff}')
        .unwrap_or(original)
        .replace("\r\n", "\n");
    let formatted = run(normalized, closed)?;
    let output = restore_endings(original, formatted)?;
    let (range, forward, reverse) = changed_lines(original, &output)?;
    excerpt.range = range;
    let review = Review::new(excerpt, output, forward, Some(reverse));
    Ok(Workflow::single(review, Vec::new(), String::new()))
}

fn restore_endings(original: &str, mut output: String) -> Result<String> {
    if output.is_empty() || output.contains(['\0', '\r']) {
        return Err(FAILED);
    }
    if !original.ends_with('\n') && output.ends_with('\n') {
        output.pop();
    }
    if original.contains("\r\n") {
        output = output.replace('\n', "\r\n");
    }
    if original.starts_with('\u{feff}') {
        output.insert(0, '\u{feff}');
    }
    if output.len() as u64 > LIMIT {
        return Err("Formatted file exceeds 512 KiB.");
    }
    if original == output {
        return Err("Already formatted. No changes.");
    }
    Ok(output)
}

type Changes = (std::ops::RangeInclusive<usize>, Vec<String>, Vec<String>);

// Bound the search for an unchanged anchor by the remaining review budget.
// Missing an anchor can reject a diff, but can never hide changed bytes.
fn changed_lines(before: &str, after: &str) -> Result<Changes> {
    let old = before.split_inclusive('\n').collect::<Vec<_>>();
    let new = after.split_inclusive('\n').collect::<Vec<_>>();
    let (mut left, mut right) = (0, 0);
    let (mut lines, mut bytes) = (0, 0);
    let mut first = None;
    let mut last = 0;
    let mut forward = Vec::new();
    let mut reverse = Vec::new();
    let limit = "Formatting diff exceeds 16 KiB or 200 lines. File unchanged.";
    while left < old.len() || right < new.len() {
        if left < old.len() && old.get(left) == new.get(right) {
            left += 1;
            right += 1;
            continue;
        }
        let start = left;
        let updated = right;
        first.get_or_insert(start);
        loop {
            if left < old.len() && old.get(left) == new.get(right) {
                break;
            }
            if left == old.len() && right == new.len() {
                break;
            }
            let insertion = left == old.len()
                || new.get(right + 1) == old.get(left) && old.get(left + 1) != new.get(right);
            let deletion = right == new.len()
                || old.get(left + 1) == new.get(right) && new.get(right + 1) != old.get(left);
            if !insertion && left < old.len() {
                bytes += old[left].len();
                lines += 1;
                left += 1;
            }
            if !deletion && right < new.len() {
                bytes += new[right].len();
                lines += 1;
                right += 1;
            }
            if lines > 200 || bytes > 16384 {
                return Err(limit);
            }
        }
        last = left.saturating_sub(1).max(start);
        let removed = old[start..left].concat();
        let added = new[updated..right].concat();
        forward.push(format!("@@ -{} +{} @@", start + 1, updated + 1));
        reverse.push(format!("@@ -{} +{} @@", updated + 1, start + 1));
        forward.extend(super::proposal::diff_rows(&removed, &added));
        reverse.extend(super::proposal::diff_rows(&added, &removed));
    }
    Ok((first.ok_or(FAILED)?..=last, forward, reverse))
}

fn run(input: String, closed: Receiver<()>) -> Result<String> {
    let scratch = tempfile::tempdir().map_err(|_| FAILED)?;
    std::fs::write(scratch.path().join("rustfmt.toml"), "").map_err(|_| FAILED)?;
    let mut command = Command::new("rustfmt");
    command
        .current_dir(scratch.path())
        .args(ARGS)
        .args(["--config-path", "rustfmt.toml"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|_| FAILED)?;
    #[cfg(windows)]
    let _job = super::test_runner::windows_job::contain(&child).map_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
        FAILED
    })?;
    let mut stdin = child.stdin.take().ok_or(FAILED)?;
    let stdout = child.stdout.take().ok_or(FAILED)?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut reaped = false;
    let result = (|| {
        let (sent, writer) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || {
                let _ = sent.send(stdin.write_all(input.as_bytes()));
            })
            .map_err(|_| FAILED)?;
        let (send, reader) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || {
                let mut output = String::new();
                let result = stdout
                    .take(LIMIT + 1)
                    .read_to_string(&mut output)
                    .map(|_| output);
                let _ = send.send(result);
            })
            .map_err(|_| FAILED)?;
        let mut output = None;
        loop {
            if closed.try_recv() != Err(TryRecvError::Empty) {
                return Err("Formatting cancelled.");
            }
            if Instant::now() >= deadline {
                return Err("Formatting timed out.");
            }
            if let Ok(data) = reader.try_recv() {
                let text = data.map_err(|_| FAILED)?;
                if text.len() as u64 > LIMIT {
                    return Err("Formatting output too large.");
                }
                output = Some(text);
            }
            if let Some(text) = output.take() {
                if let Some(status) = child.try_wait().map_err(|_| FAILED)? {
                    reaped = true;
                    if !status.success() {
                        return Err(FAILED);
                    }

                    writer
                        .recv_timeout(Duration::from_millis(200))
                        .map_err(|_| FAILED)?
                        .map_err(|_| FAILED)?;
                    return Ok(text);
                }
                output = Some(text);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })();
    if result.is_err() && !reaped {
        #[cfg(unix)]
        // SAFETY: rustfmt starts a private group and no process outside it is targeted.
        unsafe {
            libc::kill(-(child.id() as i32), libc::SIGKILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

impl super::Panel {
    pub(super) fn format_ui(
        &mut self,
        ui: &mut eframe::egui::Ui,
        announcement: &mut Option<String>,
    ) {
        use super::library::Library;
        use eframe::egui::{self, Key, Modifiers};
        let Some(formatter) = &mut self.formatter else {
            return;
        };
        if !matches!(self.chat.library, Some(Library::Source(_))) {
            self.formatter = None;
            return;
        }
        let running = formatter.busy();
        let prompt = if running {
            "Formatting in memory…".to_owned()
        } else {
            formatter.prompt()
        };
        let rect = ui.add(egui::Label::new(&prompt).wrap()).rect;
        let visible = ui.clip_rect().contains_rect(rect);
        if !visible {
            ui.label("Enlarge window to review.");
        }
        if ui
            .button(if running {
                "Cancel (Esc)"
            } else {
                "Back (Esc)"
            })
            .clicked()
            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.formatter = None;
            *announcement = Some("Back to source. File unchanged.".into());
        } else if running {
            if let Some(result) = formatter.poll() {
                self.formatter = None;
                match result {
                    Ok(mut review) => {
                        if let Some(Library::Source(viewer)) = self.chat.library.take() {
                            review.return_source = Some(Box::new(viewer));
                        }
                        *announcement = Some(review.instructions());
                        self.chat.library = Some(Library::Review(Box::new(review)));
                    }
                    Err(reason) => {
                        if let Some(Library::Source(viewer)) = &mut self.chat.library {
                            viewer.notice = Some(reason);
                        }
                        *announcement = Some(reason.into());
                    }
                }
            }
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        } else {
            let button = ui.add_enabled(visible, egui::Button::new("Run rustfmt for review (F6)"));
            let approved=ui.input(|input| input.events.iter().any(|event|matches!(event,egui::Event::Key{key:Key::F6,pressed:true,repeat:false,modifiers,..} if modifiers.is_none())));
            if visible
                && ui.clip_rect().contains_rect(button.rect)
                && (approved || button.clicked())
            {
                *announcement = Some("Formatting in memory. Escape cancels.".into());
                if let Err(reason) = formatter.start() {
                    if let Some(Library::Source(viewer)) = &mut self.chat.library {
                        viewer.notice = Some(reason);
                    }
                    self.formatter = None;
                    *announcement = Some(reason.into());
                }
                ui.ctx().request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_file_conventions_and_bound_output() {
        let old = "\u{feff}mod one;\r\nfn f( ){}";
        let new = restore_endings(old, "mod one;\nfn f() {}\n".into()).unwrap();
        assert_eq!(new, "\u{feff}mod one;\r\nfn f() {}");
        assert_eq!(changed_lines(old, &new).unwrap().0, 1..=1);
        let middle = "same\n".repeat(6000);
        let (_, rows, undo) =
            changed_lines(&format!("a\n{middle}b"), &format!("A\n{middle}B")).unwrap();
        assert_eq!(rows.len(), 6);
        assert!(rows[3].contains("6002"));
        assert_eq!(undo.len(), 6);
        for output in [
            "".into(),
            "\0".into(),
            "x".repeat(LIMIT as usize + 1),
            "mod one;\nfn f( ){}\n".into(),
        ] {
            assert!(restore_endings(old, output).is_err());
        }
        assert!(changed_lines("original", &"x\n".repeat(200)).is_err());
    }
    #[test]
    fn stale_input_never_reaches_formatting() {
        let directory = tempfile::tempdir().unwrap();
        let target = Reference {
            path: "input.rs".into(),
            line: 1,
        };
        let file = directory.path().join(&target.path);
        std::fs::write(&file, "fn f( ){}").unwrap();
        let source = super::super::source::load(directory.path(), &target).unwrap();
        std::fs::write(&file, "new contents").unwrap();
        let (_sender, cancel) = mpsc::channel();
        assert!(format_file(source, target, cancel).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new contents");
    }
}
