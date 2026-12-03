//! The page's side of the application's files: a pick is an input of its own, a read is a slice of
//! a held file, a write goes to a file a person chose through the browser's save picker and is
//! kept for the visit, and where the browser has no such picker — or it refuses to open — a save
//! is a download. Every promise begun here belongs to one pick, read or save, and settles into
//! that one's own state, so an answer that arrives after its handle was dropped finds nothing to
//! do. Each settlement is delivered by `settle::deliver`, which asks the application's context for
//! a repaint: a quiet page would otherwise never ask after it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use eframe::egui;
use midi_evil::{
    AbandonedWrite, FileStamp, FilesElsewhere, HeldFile, PickHandle, Picked, ReadAnswer,
    ReadHandle, SaveAnswer, SaveBody, SaveHandle, SavePlace, SaveTo, SaveWants, SavesBy,
    unchanged_since_written,
};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use web_sys::{FileSystemFileHandle, FileSystemWritableFileStream, HtmlInputElement};

use crate::held_files;
use crate::settle::deliver;

/// What the gate's bundle has the files do in place of the browser's own, each for a row that no
/// driver could otherwise reach. A visitor's bundle sets none of them.
#[derive(Debug, Default, Clone)]
pub struct StandIns {
    /// Writes in place of the picker, into a new file of the origin's private file system for
    /// each place asked for, unless the gate has named the file the next is to be.
    pub save_to_private: bool,
    /// Saves by downloading, whatever the browser has.
    pub save_by_download: bool,
    /// The picker refuses to open, as a framed page's does.
    pub picker_refuses: bool,
    /// A private file chosen, a download, a read and a write's close each wait for the gate's
    /// word.
    pub hold_place: bool,
    /// The look at a kept place's file never answers.
    pub look_never: bool,
    /// The first write that closes cannot have its file's time and size recorded.
    pub stamp_unreadable_once: bool,
    pub hold_download: bool,
    pub hold_read: bool,
    pub hold_write: bool,
    /// A read never answers.
    pub read_never: bool,
    /// A write fails once its file is opened for writing.
    pub write_fails: bool,
}

/// The kept places of this visit, each with what its file was when its last write closed.
struct Place {
    handle: FileSystemFileHandle,
    stamp: Option<FileStamp>,
}

thread_local! {
    static PLACES: RefCell<HashMap<u64, Place>> = RefCell::new(HashMap::new());
    static NEXT_PLACE: Cell<u64> = const { Cell::new(1) };
    /// The files of writes given up on and not yet settled, which no later save may write. None
    /// is let go after a time: a write that may still land must keep a save from its file.
    static ABANDONED: RefCell<Vec<(u64, FileSystemFileHandle)>> = const { RefCell::new(Vec::new()) };
    static NEXT_ABANDONED: Cell<u64> = const { Cell::new(1) };
    /// The picker refused to open once; every save of the rest of the visit that would ask for a
    /// place downloads.
    static PICKER_REFUSED: Cell<bool> = const { Cell::new(false) };
    /// The gate's unreadable stamp has been given.
    static STAMP_LEFT_UNREAD: Cell<bool> = const { Cell::new(false) };
    /// Waits for the gate's word, by what each waits for.
    static WAITING_FOR_WORD: RefCell<Vec<(String, Function)>> = const { RefCell::new(Vec::new()) };
    /// The name the gate has said the next place asked for is to be.
    static NEXT_PRIVATE_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
    static PRIVATE_FILES_MADE: Cell<u64> = const { Cell::new(0) };
    /// The last name a save was asked to offer, which the gate's bundle publishes.
    static LAST_OFFERED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// How the page saves as it was found when its files were made, before any refusal.
    static FOUND_TO_SAVE_BY: Cell<SavesBy> = const { Cell::new(SavesBy::Writing) };
}

/// How the page saves now: as it was found, until a picker refuses to open.
fn saves_by_now() -> SavesBy {
    if PICKER_REFUSED.with(Cell::get) {
        SavesBy::DownloadingNewFiles
    } else {
        FOUND_TO_SAVE_BY.with(Cell::get)
    }
}

/// The application's files, kept by the page.
pub struct PageFiles {
    context: egui::Context,
    stand_ins: Rc<StandIns>,
}

impl PageFiles {
    /// How the page saves is asked of the browser once, here: by writing where it has a save
    /// picker, by downloading where it has none.
    pub fn new(context: egui::Context, stand_ins: StandIns) -> Self {
        let saves_by = if stand_ins.save_to_private {
            SavesBy::Writing
        } else if stand_ins.save_by_download || !has_a_save_picker() {
            SavesBy::Downloading
        } else {
            SavesBy::Writing
        };
        FOUND_TO_SAVE_BY.with(|found| found.set(saves_by));
        Self {
            context,
            stand_ins: Rc::new(stand_ins),
        }
    }

    fn wake(&self) -> Wake {
        Wake {
            context: self.context.clone(),
        }
    }
}

/// Asks the application for a frame when something it waits for has settled.
#[derive(Clone)]
struct Wake {
    context: egui::Context,
}

impl Wake {
    fn now(&self) {
        self.context.request_repaint();
    }
}

/// Delivers `answer` into `slot` for the handle that listens, waking the application.
fn settle_into<Answer>(heard: bool, slot: &mut Option<Answer>, answer: Answer, wake: &Wake) {
    deliver(heard, slot, answer, || wake.now());
}

fn has_a_save_picker() -> bool {
    web_sys::window()
        .and_then(|window| Reflect::get(&window, &"showSaveFilePicker".into()).ok())
        .is_some_and(|picker| picker.is_function())
}

/// The browser's name for what went wrong, and its words: "AbortError" and "The user aborted a
/// request."
fn error_name(error: &JsValue) -> String {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default()
}

fn cause(error: &JsValue) -> String {
    let message = Reflect::get(error, &"message".into())
        .ok()
        .and_then(|message| message.as_string())
        .filter(|message| !message.is_empty());
    message
        .or_else(|| error.as_string())
        .unwrap_or_else(|| error_name(error))
        .trim_end_matches('.')
        .to_owned()
}

impl FilesElsewhere for PageFiles {
    fn pick(&mut self, kinds: &[&str]) -> Box<dyn PickHandle> {
        let state = Rc::new(RefCell::new(PickState::default()));
        if let Err(error) = begin_pick(&state, kinds, self.wake()) {
            log::warn!("a pick could not begin: {}", cause(&error));
            state.borrow_mut().answer = Some(Picked::Cancelled);
        }
        Box::new(PagePick(state))
    }

    fn read(&mut self, file: &HeldFile, at_most: u64) -> Box<dyn ReadHandle> {
        let state = Rc::new(RefCell::new(ReadState::default()));
        match held_files::get(file.number) {
            Some(held) => {
                spawn_local(read_slice(
                    Rc::clone(&state),
                    held,
                    at_most as f64,
                    Rc::clone(&self.stand_ins),
                    self.wake(),
                ));
            }
            None => {
                state.borrow_mut().answer =
                    Some(ReadAnswer::Failed("the file is no longer held".to_owned()));
            }
        }
        Box::new(PageRead(state))
    }

    fn let_go(&mut self, file: HeldFile) {
        held_files::let_go(file.number);
    }

    fn save(&mut self, to: SaveTo, name: &str) -> Box<dyn SaveHandle> {
        LAST_OFFERED.with(|offered| *offered.borrow_mut() = Some(name.to_owned()));
        let state = Rc::new(RefCell::new(SaveState {
            offered: name.to_owned(),
            ..SaveState::default()
        }));
        // A kept place needs no picker: it is written in place even once the visit has turned to
        // downloads.
        match to {
            SaveTo::Kept(place) => spawn_local(look_at_kept_place(
                Rc::clone(&state),
                place.0,
                Rc::clone(&self.stand_ins),
                self.wake(),
            )),
            SaveTo::Ask if self.saves_by() != SavesBy::Writing => {
                // Wanted at once, with no promise to settle and ask for a frame.
                state.borrow_mut().become_a_download(false);
                self.wake().now();
            }
            SaveTo::Ask => ask_for_a_place(&state, name, &self.stand_ins, self.wake()),
        }
        Box::new(PageSave {
            state,
            stand_ins: Rc::clone(&self.stand_ins),
            wake: self.wake(),
        })
    }

    fn forget(&mut self, place: SavePlace) {
        PLACES.with(|places| places.borrow_mut().remove(&place.0));
    }

    fn saves_by(&self) -> SavesBy {
        saves_by_now()
    }
}

/// An event's name and what listens for it.
type Listener = (&'static str, Closure<dyn FnMut()>);

#[derive(Default)]
struct PickState {
    answer: Option<Picked>,
    /// Answered, or its handle dropped: a later change goes nowhere.
    ended: bool,
    input: Option<HtmlInputElement>,
    listeners: Vec<Listener>,
}

impl PickState {
    /// Takes the pick's listeners off and its input out of the page. Its closures are freed only
    /// when its handle is, never from inside one of them.
    fn end(&mut self) {
        self.ended = true;
        if let Some(input) = self.input.take() {
            for (event, listener) in &self.listeners {
                let _ = input
                    .remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
            }
            input.remove();
        }
    }
}

/// An input of its own for each pick, so the same file chosen twice is two answers.
fn begin_pick(state: &Rc<RefCell<PickState>>, kinds: &[&str], wake: Wake) -> Result<(), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("the page has no document")?;
    let input = document
        .create_element("input")?
        .dyn_into::<HtmlInputElement>()?;
    input.set_type("file");
    let accept: Vec<String> = kinds.iter().map(|kind| format!(".{kind}")).collect();
    input.set_accept(&accept.join(","));
    input.set_attribute("hidden", "")?;
    input.set_attribute("data-midi-evil-pick", "")?;
    document
        .body()
        .ok_or("the page has no body")?
        .append_child(&input)?;
    let chosen = {
        let (state, input, wake) = (Rc::downgrade(state), input.clone(), wake.clone());
        Closure::<dyn FnMut()>::new(move || {
            let Some(state) = state.upgrade() else { return };
            let file = input.files().and_then(|files| files.get(0));
            settle_pick(&state, file, &wake);
        })
    };
    let cancelled = {
        let (state, wake) = (Rc::downgrade(state), wake);
        Closure::<dyn FnMut()>::new(move || {
            if let Some(state) = state.upgrade() {
                settle_pick(&state, None, &wake);
            }
        })
    };
    input.add_event_listener_with_callback("change", chosen.as_ref().unchecked_ref())?;
    input.add_event_listener_with_callback("cancel", cancelled.as_ref().unchecked_ref())?;
    {
        let mut pick = state.borrow_mut();
        pick.listeners = vec![("change", chosen), ("cancel", cancelled)];
        pick.input = Some(input.clone());
    }
    input.click();
    Ok(())
}

fn settle_pick(state: &Rc<RefCell<PickState>>, file: Option<web_sys::File>, wake: &Wake) {
    let mut pick = state.borrow_mut();
    if pick.ended {
        return;
    }
    let answer = match file {
        Some(file) => Picked::Picked(HeldFile {
            name: file.name(),
            size: file.size() as u64,
            number: held_files::hold(file),
        }),
        None => Picked::Cancelled,
    };
    pick.end();
    give_the_canvas_focus();
    settle_into(true, &mut pick.answer, answer, wake);
}

/// A chooser that settles leaves the page's focus wherever the browser put it; the application's
/// keys go to the canvas.
fn give_the_canvas_focus() {
    if let Some(canvas) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(crate::CANVAS_ID))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = canvas.focus();
    }
}

struct PagePick(Rc<RefCell<PickState>>);

impl PickHandle for PagePick {
    fn answer(&mut self) -> Option<Picked> {
        self.0.borrow_mut().answer.take()
    }
}

impl Drop for PagePick {
    fn drop(&mut self) {
        let mut pick = self.0.borrow_mut();
        pick.end();
        // A file chosen but never asked for is let go with its pick.
        if let Some(Picked::Picked(file)) = pick.answer.take() {
            held_files::let_go(file.number);
        }
        pick.listeners.clear();
    }
}

#[derive(Default)]
struct ReadState {
    answer: Option<ReadAnswer>,
    dropped: bool,
}

async fn read_slice(
    state: Rc<RefCell<ReadState>>,
    file: web_sys::File,
    at_most: f64,
    stand_ins: Rc<StandIns>,
    wake: Wake,
) {
    if stand_ins.read_never {
        word("never").await;
    }
    if stand_ins.hold_read {
        word("read").await;
    }
    let answer = match file.slice_with_f64_and_f64(0.0, at_most) {
        Ok(slice) => match JsFuture::from(slice.array_buffer()).await {
            Ok(buffer) => ReadAnswer::Read(Uint8Array::new(&buffer).to_vec()),
            Err(error) => ReadAnswer::Failed(cause(&error)),
        },
        Err(error) => ReadAnswer::Failed(cause(&error)),
    };
    let mut read = state.borrow_mut();
    let heard = !read.dropped;
    settle_into(heard, &mut read.answer, answer, &wake);
}

struct PageRead(Rc<RefCell<ReadState>>);

impl ReadHandle for PageRead {
    fn answer(&mut self) -> Option<ReadAnswer> {
        self.0.borrow_mut().answer.take()
    }
}

impl Drop for PageRead {
    fn drop(&mut self) {
        self.0.borrow_mut().dropped = true;
    }
}

#[derive(Default)]
struct SaveState {
    offered: String,
    wants: Option<SaveWants>,
    answer: Option<SaveAnswer>,
    /// The name of the file a person chose, until the application asks for it.
    chosen: Option<String>,
    /// The file chosen, and the number of its place: the kept place's, or a new one's once the
    /// write closes.
    file: Option<FileSystemFileHandle>,
    kept_place: Option<u64>,
    download: bool,
    picker_refused: bool,
    writable: Option<FileSystemWritableFileStream>,
    /// The body was given, and a write or a download begun with it.
    body_given: bool,
    /// The close has begun: it cannot be recalled.
    closing: bool,
    /// Its handle was dropped without being abandoned.
    dropped: bool,
    /// Given up on after its body was given, under this number among the abandoned.
    abandoned: Option<u64>,
    /// Whether an abandoned write landed after all, once known.
    settled: Option<bool>,
}

impl SaveState {
    fn become_a_download(&mut self, picker_refused: bool) {
        self.download = true;
        self.picker_refused = picker_refused;
        self.wants = Some(SaveWants::Body {
            name: self.offered.clone(),
        });
    }

    /// Whether anything still listens for what a promise of this save settles with.
    fn heard(&self) -> bool {
        !self.dropped && self.abandoned.is_none()
    }

    /// Wants `wants` of the application, if it still listens and has not already given the body:
    /// a look that answers after a Replace has been written over has nothing left to say.
    fn want(&mut self, wants: SaveWants, wake: &Wake) {
        let heard = self.heard() && !self.body_given;
        settle_into(heard, &mut self.wants, wants, wake);
    }
}

fn ask_for_a_place(state: &Rc<RefCell<SaveState>>, name: &str, stand_ins: &StandIns, wake: Wake) {
    if stand_ins.save_to_private {
        spawn_local(choose_a_private_file(
            Rc::clone(state),
            stand_ins.hold_place,
            wake,
        ));
        return;
    }
    if stand_ins.picker_refuses {
        refused_picker(state, &wake);
        return;
    }
    // In the command's own frame, while the gesture that asked for it still counts.
    match show_save_picker(name) {
        Ok(chosen) => spawn_local(place_chosen(Rc::clone(state), chosen, wake)),
        Err(error) => picker_failed(state, &error, &wake),
    }
}

fn show_save_picker(name: &str) -> Result<Promise, JsValue> {
    let window = web_sys::window().ok_or("the page has no window")?;
    let picker: Function = Reflect::get(&window, &"showSaveFilePicker".into())?.dyn_into()?;
    let accept = Object::new();
    Reflect::set(
        &accept,
        &"application/octet-stream".into(),
        &Array::of1(&".evil".into()),
    )?;
    let kind = Object::new();
    Reflect::set(&kind, &"description".into(), &"MIDI Evil project".into())?;
    Reflect::set(&kind, &"accept".into(), &accept)?;
    let options = Object::new();
    Reflect::set(&options, &"suggestedName".into(), &name.into())?;
    Reflect::set(&options, &"types".into(), &Array::of1(&kind))?;
    picker.call1(&window, &options)?.dyn_into()
}

async fn place_chosen(state: Rc<RefCell<SaveState>>, chosen: Promise, wake: Wake) {
    match JsFuture::from(chosen).await {
        Ok(file) => match file.dyn_into::<FileSystemFileHandle>() {
            Ok(file) => offer_the_file(state, file, wake).await,
            Err(_) => fail(&state, "the browser gave no file".to_owned(), &wake),
        },
        Err(error) => picker_failed(&state, &error, &wake),
    }
}

/// A person's cancel is `AbortError`; a name the picker will not offer, `TypeError`; a picker
/// that may not open at all — a framed page, a browser that forbids it — `SecurityError`, which
/// turns this save and the rest of the visit to downloads.
fn picker_failed(state: &Rc<RefCell<SaveState>>, error: &JsValue, wake: &Wake) {
    match error_name(error).as_str() {
        "AbortError" => answer(state, SaveAnswer::Cancelled, wake),
        "TypeError" => answer(state, SaveAnswer::NameRefused, wake),
        "SecurityError" | "NotAllowedError" => refused_picker(state, wake),
        _ => fail(state, cause(error), wake),
    }
}

fn refused_picker(state: &Rc<RefCell<SaveState>>, wake: &Wake) {
    PICKER_REFUSED.with(|refused| refused.set(true));
    let mut save = state.borrow_mut();
    if save.heard() {
        save.become_a_download(true);
        drop(save);
        wake.now();
    }
}

fn answer(state: &Rc<RefCell<SaveState>>, answer: SaveAnswer, wake: &Wake) {
    let mut save = state.borrow_mut();
    let heard = save.heard();
    settle_into(heard, &mut save.answer, answer, wake);
}

fn fail(state: &Rc<RefCell<SaveState>>, cause: String, wake: &Wake) {
    answer(state, SaveAnswer::Failed(cause), wake);
}

/// The gate's stand-in for the picker: a file of the origin's private file system, named by the
/// gate or made anew.
async fn choose_a_private_file(state: Rc<RefCell<SaveState>>, held: bool, wake: Wake) {
    if held {
        word("place").await;
    }
    let name = NEXT_PRIVATE_NAME
        .with(|next| next.borrow_mut().take())
        .unwrap_or_else(|| {
            let made = PRIVATE_FILES_MADE.with(|made| made.get() + 1);
            PRIVATE_FILES_MADE.with(|count| count.set(made));
            format!("private-{made}.evil")
        });
    match private_file(&name).await {
        Ok(file) => offer_the_file(state, file, wake).await,
        Err(error) => fail(&state, cause(&error), &wake),
    }
}

/// The private file system's file `name`, made if it is not there.
pub async fn private_file(name: &str) -> Result<FileSystemFileHandle, JsValue> {
    let storage = web_sys::window()
        .ok_or("the page has no window")?
        .navigator()
        .storage();
    let directory: web_sys::FileSystemDirectoryHandle =
        JsFuture::from(storage.get_directory()).await?.dyn_into()?;
    let options = web_sys::FileSystemGetFileOptions::new();
    options.set_create(true);
    JsFuture::from(directory.get_file_handle_with_options(name, &options))
        .await?
        .dyn_into()
}

/// A chosen file, wanted for its body unless an abandoned write is still writing it.
async fn offer_the_file(state: Rc<RefCell<SaveState>>, file: FileSystemFileHandle, wake: Wake) {
    let name = file.name();
    {
        let mut save = state.borrow_mut();
        let heard = save.heard();
        settle_into(heard, &mut save.chosen, name.clone(), &wake);
    }
    if being_written_by_an_abandoned_save(&file).await {
        state
            .borrow_mut()
            .want(SaveWants::SameAsAbandoned { name }, &wake);
        return;
    }
    let mut save = state.borrow_mut();
    if save.heard() {
        save.file = Some(file);
    }
    save.want(SaveWants::Body { name }, &wake);
}

/// Whether a write given up on and not yet settled is writing `file`.
async fn being_written_by_an_abandoned_save(file: &FileSystemFileHandle) -> bool {
    let abandoned: Vec<FileSystemFileHandle> = ABANDONED.with(|abandoned| {
        abandoned
            .borrow()
            .iter()
            .map(|(_, file)| file.clone())
            .collect()
    });
    for other in abandoned {
        if same_file(file, &other).await {
            return true;
        }
    }
    false
}

/// Whether two handles are one file. A browser that cannot say is taken to say yes for a file of
/// the same name, since the answer guards an abandoned write from landing on a newer one, and no
/// for any other, so another name can always be written.
async fn same_file(file: &FileSystemFileHandle, other: &FileSystemFileHandle) -> bool {
    let asked = Reflect::get(file, &"isSameEntry".into())
        .and_then(|method| method.dyn_into::<Function>())
        .and_then(|method| method.call1(file, other))
        .and_then(|promise| promise.dyn_into::<Promise>());
    let said = match asked {
        Ok(promise) => JsFuture::from(promise)
            .await
            .ok()
            .and_then(|same| same.as_bool()),
        Err(_) => None,
    };
    said.unwrap_or_else(|| file.name() == other.name())
}

/// A kept place is looked at before it is written again: its file's time and size against what
/// they were when its last write closed. Anything else, or a file that cannot be looked at, is
/// someone else's doing. The file is the save's from the moment the place is found, so a Replace
/// answered after a look that never ends still writes it.
async fn look_at_kept_place(
    state: Rc<RefCell<SaveState>>,
    place: u64,
    stand_ins: Rc<StandIns>,
    wake: Wake,
) {
    let kept = PLACES.with(|places| {
        places
            .borrow()
            .get(&place)
            .map(|kept| (kept.handle.clone(), kept.stamp))
    });
    let Some((file, recorded)) = kept else {
        fail(&state, "the place is no longer kept".to_owned(), &wake);
        return;
    };
    {
        let mut save = state.borrow_mut();
        save.file = Some(file.clone());
        save.kept_place = Some(place);
    }
    let name = file.name();
    if being_written_by_an_abandoned_save(&file).await {
        state
            .borrow_mut()
            .want(SaveWants::SameAsAbandoned { name }, &wake);
        return;
    }
    if stand_ins.look_never {
        word("never").await;
    }
    let seen = stamp_of(&file).await;
    let wants = if unchanged_since_written(recorded, seen) {
        SaveWants::Body { name }
    } else {
        SaveWants::Changed { name }
    };
    state.borrow_mut().want(wants, &wake);
}

async fn stamp_of(file: &FileSystemFileHandle) -> Option<FileStamp> {
    let file: web_sys::File = JsFuture::from(file.get_file())
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    Some(FileStamp {
        modified_milliseconds: file.last_modified(),
        size: file.size() as u64,
    })
}

struct PageSave {
    state: Rc<RefCell<SaveState>>,
    stand_ins: Rc<StandIns>,
    wake: Wake,
}

impl SaveHandle for PageSave {
    fn wants(&mut self) -> Option<SaveWants> {
        self.state.borrow_mut().wants.take()
    }

    fn chosen(&mut self) -> Option<String> {
        self.state.borrow_mut().chosen.take()
    }

    fn give(&mut self, body: SaveBody) {
        let SaveBody::Bytes(bytes) = body;
        let download = {
            let mut save = self.state.borrow_mut();
            save.body_given = true;
            save.download
        };
        if download {
            spawn_local(download_it(
                Rc::clone(&self.state),
                bytes,
                Rc::clone(&self.stand_ins),
                self.wake.clone(),
            ));
        } else {
            spawn_local(write_it(
                Rc::clone(&self.state),
                bytes,
                Rc::clone(&self.stand_ins),
                self.wake.clone(),
            ));
        }
    }

    fn replace(&mut self) {}

    fn answer(&mut self) -> Option<SaveAnswer> {
        self.state.borrow_mut().answer.take()
    }

    fn abandon(self: Box<Self>) -> Box<dyn AbandonedWrite> {
        let number = NEXT_ABANDONED.with(|next| next.replace(next.get() + 1));
        let mut save = self.state.borrow_mut();
        save.abandoned = Some(number);
        // Nothing is left running to settle a save never begun or already over: its truth is
        // known now, and it holds no file another save must wait for.
        if !save.body_given || save.answer.is_some() {
            let landed = matches!(
                save.answer,
                Some(SaveAnswer::Written { .. } | SaveAnswer::Downloaded { .. })
            );
            // A place this save made is one the application will never be told of; a kept place
            // the document already had stays, for the application to forget.
            if let Some(SaveAnswer::Written { place, .. }) = save.answer.take()
                && save.kept_place.is_none()
            {
                PLACES.with(|places| places.borrow_mut().remove(&place.0));
            }
            save.settled = Some(landed);
            drop(save);
            return Box::new(PageAbandoned(Rc::clone(&self.state)));
        }
        if let Some(file) = &save.file {
            ABANDONED.with(|abandoned| abandoned.borrow_mut().push((number, file.clone())));
        }
        if !save.closing {
            // Not yet closing: the abort is the end of it. A write still opening is aborted
            // when it opens.
            if let Some(writable) = save.writable.take() {
                let aborted = writable.abort();
                drop(save);
                let state = Rc::clone(&self.state);
                let wake = self.wake.clone();
                spawn_local(async move {
                    let _ = JsFuture::from(aborted).await;
                    settle_abandoned(&state, false, &wake);
                });
            }
        }
        Box::new(PageAbandoned(Rc::clone(&self.state)))
    }
}

impl Drop for PageSave {
    /// A save dropped rather than abandoned is ended: a write not yet closing is aborted, and one
    /// that closes after all keeps no place, since nothing will ever be told of it.
    fn drop(&mut self) {
        let mut save = self.state.borrow_mut();
        if save.abandoned.is_some() {
            return;
        }
        save.dropped = true;
        if !save.closing
            && let Some(writable) = save.writable.take()
        {
            let _ = writable.abort();
        }
    }
}

struct PageAbandoned(Rc<RefCell<SaveState>>);

impl AbandonedWrite for PageAbandoned {
    fn settled(&mut self) -> Option<bool> {
        self.0.borrow_mut().settled.take()
    }
}

fn settle_abandoned(state: &Rc<RefCell<SaveState>>, landed: bool, wake: &Wake) {
    let mut save = state.borrow_mut();
    let Some(number) = save.abandoned else { return };
    if save.settled.is_some() {
        return;
    }
    ABANDONED.with(|abandoned| {
        abandoned
            .borrow_mut()
            .retain(|(abandoned, _)| *abandoned != number)
    });
    settle_into(true, &mut save.settled, landed, wake);
}

/// `createWritable`, `write` and `close`; a failure at any of them is followed by `abort`, so no
/// half-written swap file is left holding the name.
async fn write_it(
    state: Rc<RefCell<SaveState>>,
    bytes: Vec<u8>,
    stand_ins: Rc<StandIns>,
    wake: Wake,
) {
    let Some(file) = state.borrow().file.clone() else {
        fail(&state, "no file was chosen".to_owned(), &wake);
        settle_abandoned(&state, false, &wake);
        return;
    };
    let writable: FileSystemWritableFileStream = match JsFuture::from(file.create_writable()).await
    {
        Ok(writable) => writable.unchecked_into(),
        Err(error) => {
            fail(&state, cause(&error), &wake);
            settle_abandoned(&state, false, &wake);
            return;
        }
    };
    if !state.borrow().heard() {
        let _ = JsFuture::from(writable.abort()).await;
        settle_abandoned(&state, false, &wake);
        return;
    }
    state.borrow_mut().writable = Some(writable.clone());
    let written = match writable.write_with_u8_array(&bytes) {
        Ok(promise) if !stand_ins.write_fails => JsFuture::from(promise).await.map(drop),
        Ok(_) => Err(JsValue::from_str("the gate failed the write")),
        Err(error) => Err(error),
    };
    if let Err(error) = written {
        // Taken first, so an abandon meanwhile does not abort it a second time.
        state.borrow_mut().writable = None;
        abort_quietly(&writable).await;
        fail(&state, cause(&error), &wake);
        settle_abandoned(&state, false, &wake);
        return;
    }
    {
        let mut save = state.borrow_mut();
        if !save.heard() {
            // Aborted when it was abandoned or dropped.
            return;
        }
        save.closing = true;
        save.writable = None;
    }
    if stand_ins.hold_write {
        word("write").await;
    }
    match JsFuture::from(writable.close()).await {
        Ok(_) => {
            let unreadable = stand_ins.stamp_unreadable_once
                && !STAMP_LEFT_UNREAD.with(|given| given.replace(true));
            let stamp = if unreadable {
                None
            } else {
                stamp_of(&file).await
            };
            closed(&state, file, stamp, &wake);
        }
        Err(error) => {
            abort_quietly(&writable).await;
            fail(&state, cause(&error), &wake);
            settle_abandoned(&state, false, &wake);
        }
    }
}

/// An abort that rejects — the stream is already closing — is no news.
async fn abort_quietly(writable: &FileSystemWritableFileStream) {
    let _ = JsFuture::from(writable.abort()).await;
}

/// A write that closed: its place kept with the file's time and size as the write left them,
/// unless the write was abandoned, whose place is let go.
fn closed(
    state: &Rc<RefCell<SaveState>>,
    file: FileSystemFileHandle,
    stamp: Option<FileStamp>,
    wake: &Wake,
) {
    let (abandoned, dropped, kept_place) = {
        let save = state.borrow();
        (save.abandoned.is_some(), save.dropped, save.kept_place)
    };
    if abandoned {
        settle_abandoned(state, true, wake);
        return;
    }
    if dropped {
        return;
    }
    let place = kept_place.unwrap_or_else(|| NEXT_PLACE.with(|next| next.replace(next.get() + 1)));
    let name = file.name();
    PLACES.with(|places| {
        places.borrow_mut().insert(
            place,
            Place {
                handle: file,
                stamp,
            },
        );
    });
    answer(
        state,
        SaveAnswer::Written {
            place: SavePlace(place),
            name,
        },
        wake,
    );
}

/// An `<a download>` on a `Blob` URL, revoked after its click. The browser says no more.
async fn download_it(
    state: Rc<RefCell<SaveState>>,
    bytes: Vec<u8>,
    stand_ins: Rc<StandIns>,
    wake: Wake,
) {
    let name = state.borrow().offered.clone();
    if let Err(error) = hand_to_the_browser(&bytes, &name) {
        fail(&state, cause(&error), &wake);
        settle_abandoned(&state, false, &wake);
        return;
    }
    if stand_ins.hold_download {
        word("download").await;
    }
    if state.borrow().abandoned.is_some() {
        // Handed to the browser before it was given up on.
        settle_abandoned(&state, true, &wake);
        return;
    }
    let picker_refused = state.borrow().picker_refused;
    answer(
        &state,
        SaveAnswer::Downloaded {
            name,
            picker_refused,
        },
        &wake,
    );
}

fn hand_to_the_browser(bytes: &[u8], name: &str) -> Result<(), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("the page has no document")?;
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/octet-stream");
    let parts = Array::of1(&Uint8Array::from(bytes));
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let link = document
        .create_element("a")?
        .dyn_into::<web_sys::HtmlAnchorElement>()?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    web_sys::Url::revoke_object_url(&url)
}

/// Resolves once the gate's bundle is given `what` as its word; a visitor's bundle never waits.
async fn word(what: &str) {
    let what = what.to_owned();
    let promise = Promise::new(&mut |resolve, _reject| {
        WAITING_FOR_WORD.with(|waiting| waiting.borrow_mut().push((what.clone(), resolve)));
    });
    let _ = JsFuture::from(promise).await;
}

/// Gives the gate's word `what` to everything waiting for it.
#[cfg(feature = "gate")]
pub fn give_word(what: &str) {
    let given: Vec<Function> = WAITING_FOR_WORD.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        let (given, kept): (Vec<_>, Vec<_>) = waiting.drain(..).partition(|(word, _)| word == what);
        *waiting = kept;
        given.into_iter().map(|(_, resolve)| resolve).collect()
    });
    for resolve in given {
        let _ = resolve.call0(&JsValue::NULL);
    }
}

/// Names the file of the origin's private file system the next place asked for is to be.
#[cfg(feature = "gate")]
pub fn name_the_next_private_file(name: String) {
    NEXT_PRIVATE_NAME.with(|next| *next.borrow_mut() = Some(name));
}

/// The last name a save was asked to offer.
#[cfg(feature = "gate")]
pub fn last_offered() -> Option<String> {
    LAST_OFFERED.with(|offered| offered.borrow().clone())
}

/// How the page saves now, as the gate's bundle publishes it.
#[cfg(feature = "gate")]
pub fn how_the_page_saves() -> &'static str {
    match saves_by_now() {
        SavesBy::Writing => "writing",
        SavesBy::Downloading => "downloading",
        SavesBy::DownloadingNewFiles => "downloading-new-files",
    }
}

/// How many places are kept, and how many abandoned writes have not settled.
#[cfg(feature = "gate")]
pub fn kept_and_abandoned() -> (usize, usize) {
    (
        PLACES.with(|places| places.borrow().len()),
        ABANDONED.with(|abandoned| abandoned.borrow().len()),
    )
}
