//! The files of the origin's private file system that zips are made in: their names, their locks,
//! their taking and their removal. Nothing of them crosses the application's seam: it orders a zip
//! and is answered with a body, as for a WAV.
//!
//! Each zip's file is named from `crypto.randomUUID()` in one directory kept for made zips, and a
//! lock of that name (the Web Locks API) is taken before the file exists and held until it is
//! removed, which the browser lets go if the page goes; so a file whose lock can be had belongs to
//! no page still making or holding it. The file is removed when the last of what holds it lets
//! go — the making, the held table, a write until it settles — and a download holds it for an
//! hour after it was handed over, since removing the file takes the bytes from under a download
//! still being read and the browser says nothing when it has finished. A removal that fails, as a
//! stopped worker's handle is not free for some two seconds in Chromium, is tried again for five
//! seconds and then at each later zip's beginning.
//!
//! A download writes an empty mark beside its zip before it is handed over, whose time of change is
//! the handing over's, so the sweep — at start, and again before each zip begins — can leave a
//! download begun before a reload its hour, and take it once the hour is past.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use web_sys::js_sys::{Function, Object, Promise, Reflect};
use web_sys::{Blob, FileSystemDirectoryHandle, FileSystemFileHandle};

/// The private file system's directory kept for made zips; the worker opens its file there.
pub const DIRECTORY: &str = "made-zips";
/// What a download's mark is named by, after its zip's name.
const MARK: &str = ".mark";
/// How long a downloaded zip's file is kept after it was handed over: 3 GiB at under a mebibyte a
/// second.
const DOWNLOAD_KEPT_MILLISECONDS: f64 = 3_600_000.0;
const REMOVAL_RETRY_MILLISECONDS: i32 = 250;
const REMOVAL_RETRIED_FOR_MILLISECONDS: f64 = 5_000.0;

thread_local! {
    /// Whether the private file system can be had, once the start has asked.
    static KEEPS_ZIPS: Cell<Option<bool>> = const { Cell::new(None) };
    /// Downloaded zips, each with the time it was handed over, kept for their hour.
    static DOWNLOADED: RefCell<Vec<(f64, Rc<PrivateZip>)>> = const { RefCell::new(Vec::new()) };
    /// Zips whose removal failed for five seconds, tried again at each later beginning.
    static LEFT_BEHIND: RefCell<Vec<Leftover>> = const { RefCell::new(Vec::new()) };
    #[cfg(feature = "gate")]
    static GATE: RefCell<GateZips> = RefCell::new(GateZips::default());
    /// The sweeps ended, the start's and each before a made file begins, however each ended.
    #[cfg(feature = "gate")]
    static SWEEPS_ENDED: Cell<u64> = const { Cell::new(0) };
}

/// Whether the private file system can be had: unknown until the start's question is answered.
pub fn keeps_zips() -> Option<bool> {
    KEEPS_ZIPS.with(Cell::get)
}

/// The wall clock in milliseconds, which the gate's rows move ahead.
pub fn wall_clock() -> f64 {
    let now = web_sys::js_sys::Date::now();
    #[cfg(feature = "gate")]
    let now = now + GATE.with(|gate| gate.borrow().clock_ahead_milliseconds);
    now
}

/// A zip's file and the lock of its name, which it holds until the file is removed.
pub struct PrivateZip {
    name: String,
    release: RefCell<Option<Function>>,
}

/// A zip's file no longer held by anything, still to be removed.
struct Leftover {
    name: String,
    release: Option<Function>,
}

impl PrivateZip {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file and its lock, to be removed by the caller and not by the drop.
    fn into_leftover(self) -> Leftover {
        Leftover {
            name: self.name.clone(),
            release: self.release.borrow_mut().take(),
        }
    }
}

impl Drop for PrivateZip {
    /// The last holder let go: the file is removed, tried again over five seconds when it cannot
    /// be yet; one already handed to a caller's removal is left to it.
    fn drop(&mut self) {
        let Some(release) = self.release.borrow_mut().take() else {
            return;
        };
        if control_is("never-removed") {
            return;
        }
        spawn_local(remove_with_retries(Leftover {
            name: self.name.clone(),
            release: Some(release),
        }));
    }
}

async fn remove_with_retries(leftover: Leftover) {
    let began = web_sys::js_sys::Date::now();
    loop {
        if remove(&leftover.name).await {
            release(leftover.release);
            return;
        }
        if web_sys::js_sys::Date::now() - began > REMOVAL_RETRIED_FOR_MILLISECONDS {
            LEFT_BEHIND.with(|left| left.borrow_mut().push(leftover));
            return;
        }
        sleep(REMOVAL_RETRY_MILLISECONDS).await;
    }
}

fn release(release: Option<Function>) {
    if let Some(release) = release {
        let _ = release.call0(&JsValue::NULL);
    }
}

/// Removes the zip `name` and its mark; true once neither is there.
async fn remove(name: &str) -> bool {
    let directory = match directory(Creating::No).await {
        Ok(directory) => directory,
        Err(error) => return crate::files::error_name(&error) == "NotFoundError",
    };
    removed(&directory, &format!("{name}{MARK}")).await && removed(&directory, name).await
}

/// Removes the entry `name`; true when it is gone, or was never there.
async fn removed(directory: &FileSystemDirectoryHandle, name: &str) -> bool {
    match JsFuture::from(directory.remove_entry(name)).await {
        Ok(_) => true,
        Err(error) => crate::files::error_name(&error) == "NotFoundError",
    }
}

pub async fn sleep(milliseconds: i32) {
    let promise = Promise::new(&mut |resolve, _reject| {
        if let Some(window) = web_sys::window() {
            let _ = window
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, milliseconds);
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// Whether the zips' directory is made when it is not there: only a zip's beginning makes it, so
/// a page that never makes a zip leaves nothing in its origin's private file system.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Creating {
    Yes,
    No,
}

/// The root of the origin's private file system: the question whether this window keeps one.
async fn store() -> Result<FileSystemDirectoryHandle, JsValue> {
    #[cfg(feature = "gate")]
    {
        let refused_with = GATE.with(|gate| {
            let gate = gate.borrow();
            // A private window's refusal is a security error.
            gate.store_error
                .clone()
                .or_else(|| gate.no_store.then(|| "SecurityError".to_owned()))
        });
        if let Some(name) = refused_with {
            let refusal = web_sys::js_sys::Error::new("the gate refuses the private file system");
            refusal.set_name(&name);
            return Err(refusal.into());
        }
    }
    let storage = web_sys::window()
        .ok_or("the page has no window")?
        .navigator()
        .storage();
    JsFuture::from(storage.get_directory()).await?.dyn_into()
}

/// Whether the store's error is its refusal of this window, as a private window's is, which
/// holds for the session; any other may not.
fn refuses_the_window(error: &JsValue) -> bool {
    crate::files::error_name(error) == "SecurityError"
}

/// The private directory the zips are written in, made only when `creating` says so.
async fn directory(creating: Creating) -> Result<FileSystemDirectoryHandle, JsValue> {
    directory_in(&store().await?, creating).await
}

async fn directory_in(
    store: &FileSystemDirectoryHandle,
    creating: Creating,
) -> Result<FileSystemDirectoryHandle, JsValue> {
    let options = web_sys::FileSystemGetDirectoryOptions::new();
    options.set_create(creating == Creating::Yes);
    JsFuture::from(store.get_directory_handle_with_options(DIRECTORY, &options))
        .await?
        .dyn_into()
}

/// The page's lock manager, where the browser has one.
fn locks() -> Result<Object, JsValue> {
    let navigator = web_sys::window()
        .ok_or("the page has no window")?
        .navigator();
    Reflect::get(&navigator, &"locks".into())?
        .dyn_into()
        .map_err(|_| JsValue::from_str("the browser has no Web Locks"))
}

/// Asks for the lock `name`, `if_available` or waiting for it; `holding` is called with the lock,
/// or with null when it was not available, and the lock is held until the promise it returns
/// settles.
fn request_lock(
    name: &str,
    if_available: bool,
    holding: impl FnOnce(JsValue) -> Promise + 'static,
) -> Result<Promise, JsValue> {
    let locks = locks()?;
    let request: Function = Reflect::get(&locks, &"request".into())?.dyn_into()?;
    let options = Object::new();
    Reflect::set(&options, &"ifAvailable".into(), &if_available.into())?;
    let callback = Closure::once_into_js(holding);
    request
        .call3(&locks, &name.into(), &options, &callback)?
        .dyn_into()
}

/// What a zip's beginning does before its request is posted: the downloads past their hour and
/// the removals left behind removed, and awaited; then a new name, and its lock taken. A window
/// the private file system refuses is refused here, a store with no room for the directory has
/// no room, and any other error is a failure in the browser's words.
pub async fn begin() -> Result<PrivateZip, Beginning> {
    #[cfg(feature = "gate")]
    {
        let (never, held) = GATE.with(|gate| {
            let gate = gate.borrow();
            (gate.begin_never_settles, gate.begin_held)
        });
        if never {
            std::future::pending::<()>().await;
        }
        if held {
            crate::files::word("begin").await;
        }
    }
    remove_what_is_due().await;
    let store = store().await.map_err(|error| {
        if refuses_the_window(&error) {
            Beginning::NoStore
        } else {
            if control_is("store-error-latched") {
                KEEPS_ZIPS.with(|keeps| keeps.set(Some(false)));
            }
            Beginning::of(error)
        }
    })?;
    directory_in(&store, Creating::Yes)
        .await
        .map_err(Beginning::of)?;
    let name = format!("{}.zip", random_name().map_err(Beginning::failed)?);
    let release = lock(&name).await.map_err(Beginning::failed)?;
    Ok(PrivateZip {
        name,
        release: RefCell::new(Some(release)),
    })
}

/// Why a zip could not begin.
pub enum Beginning {
    NoStore,
    NoRoom,
    Failed(String),
}

impl Beginning {
    fn failed(error: JsValue) -> Self {
        Self::Failed(crate::describe(&error))
    }

    /// A store's error: its quota's is no room, any other a failure.
    fn of(error: JsValue) -> Self {
        if crate::files::error_name(&error) == "QuotaExceededError" {
            Self::NoRoom
        } else {
            Self::failed(error)
        }
    }
}

fn random_name() -> Result<String, JsValue> {
    let window = web_sys::window().ok_or("the page has no window")?;
    let crypto = Reflect::get(&window, &"crypto".into())?;
    let random: Function = Reflect::get(&crypto, &"randomUUID".into())?.dyn_into()?;
    random
        .call0(&crypto)?
        .as_string()
        .ok_or_else(|| JsValue::from_str("the browser made no name"))
}

/// Takes the lock `name`, waiting for it, and gives what lets it go.
async fn lock(name: &str) -> Result<Function, JsValue> {
    let granted_slot: Rc<RefCell<Option<Function>>> = Rc::default();
    let mut release_slot = None;
    let granted = Promise::new(&mut |resolve, _reject| {
        *granted_slot.borrow_mut() = Some(resolve);
    });
    let held = Promise::new(&mut |resolve, _reject| release_slot = Some(resolve));
    let release = release_slot.ok_or("the lock's promise did not begin")?;
    let to_grant = Rc::clone(&granted_slot);
    let requested = request_lock(name, false, move |_lock| {
        if let Some(grant) = to_grant.borrow_mut().take() {
            let _ = grant.call0(&JsValue::NULL);
        }
        held
    })?;
    // A request that fails rejects its own promise and never grants.
    let refused = Promise::race(&web_sys::js_sys::Array::of2(&granted, &requested));
    JsFuture::from(refused).await?;
    Ok(release)
}

/// Removes, and waits for, every downloaded zip past its hour and every removal left behind; then
/// sweeps the directory as the start does, for a download an earlier session of the page handed
/// over that has since passed its hour.
pub async fn remove_what_is_due() {
    let now = wall_clock();
    let due: Vec<Rc<PrivateZip>> = DOWNLOADED.with(|downloaded| {
        let mut downloaded = downloaded.borrow_mut();
        let (due, kept): (Vec<_>, Vec<_>) = downloaded
            .drain(..)
            .partition(|(handed, _)| now - handed >= DOWNLOAD_KEPT_MILLISECONDS);
        *downloaded = kept;
        due.into_iter().map(|(_, zip)| zip).collect()
    });
    let mut leftovers: Vec<Leftover> =
        LEFT_BEHIND.with(|left| left.borrow_mut().drain(..).collect());
    for zip in due {
        // Another holder still has it: it is removed when that one lets go.
        if let Ok(zip) = Rc::try_unwrap(zip) {
            leftovers.push(zip.into_leftover());
        }
    }
    for leftover in leftovers {
        if remove(&leftover.name).await {
            release(leftover.release);
        } else {
            LEFT_BEHIND.with(|left| left.borrow_mut().push(leftover));
        }
    }
    if let Ok(directory) = directory(Creating::No).await {
        sweep(&directory).await;
    }
    a_sweep_ended();
}

/// The zip the worker wrote, taken as the `Blob` the disk backs once its answer is in, and only
/// if it is the size the worker counted.
pub async fn take(zip: &PrivateZip, size: u64) -> Result<Blob, String> {
    #[cfg(feature = "gate")]
    if GATE.with(|gate| gate.borrow().take_held) {
        crate::files::word("take").await;
    }
    let taken = async {
        let directory = directory(Creating::No).await?;
        let file: FileSystemFileHandle = JsFuture::from(directory.get_file_handle(&zip.name))
            .await?
            .dyn_into()?;
        let blob: Blob = JsFuture::from(file.get_file()).await?.dyn_into()?;
        Ok::<Blob, JsValue>(blob)
    }
    .await
    .map_err(|error| crate::describe(&error))?;
    if taken.size() as u64 != size {
        return Err(format!(
            "it is {} bytes where {size} were written",
            taken.size()
        ));
    }
    Ok(taken)
}

/// Writes the empty mark beside `zip` that dates its handing over, and waits for it.
pub async fn mark(zip: &PrivateZip) -> Result<(), String> {
    if control_is("mark-never-written") {
        return Ok(());
    }
    #[cfg(feature = "gate")]
    if GATE.with(|gate| gate.borrow().mark_fails) {
        return Err("the gate failed the mark".to_owned());
    }
    async {
        let directory = directory(Creating::No).await?;
        let options = web_sys::FileSystemGetFileOptions::new();
        options.set_create(true);
        JsFuture::from(
            directory.get_file_handle_with_options(&format!("{}{MARK}", zip.name), &options),
        )
        .await
        .map(drop)
    }
    .await
    .map_err(|error| crate::describe(&error))
}

/// Keeps a zip handed to the browser to download for its hour.
pub fn keep_for_its_hour(zip: Rc<PrivateZip>) {
    if control_is("download-removed-at-once") {
        return;
    }
    DOWNLOADED.with(|downloaded| downloaded.borrow_mut().push((wall_clock(), zip)));
}

/// Asks once, at start, whether the private file system can be had, and sweeps the directory of
/// what a page closed or a worker ended left: a zip whose lock can be had at once is removed if it
/// has no mark, being a batch never finished or a body never handed over, and with its mark once
/// the mark is an hour old. Another page's, whose lock is held, is left. A removal that fails is
/// left for the next sweep and said nowhere.
pub fn ask_and_sweep_at_start() {
    spawn_local(async {
        ask_and_sweep().await;
        a_sweep_ended();
    });
}

async fn ask_and_sweep() {
    #[cfg(feature = "gate")]
    if GATE.with(|gate| gate.borrow().store_question_held) {
        crate::files::word("store").await;
    }
    let store = match store().await {
        Ok(store) => store,
        // Only the window's refusal holds for the session; after any other error the worker
        // finds out for itself.
        Err(error) => {
            if refuses_the_window(&error) {
                KEEPS_ZIPS.with(|keeps| keeps.set(Some(false)));
            }
            return;
        }
    };
    KEEPS_ZIPS.with(|keeps| keeps.set(Some(true)));
    // No directory yet is nothing to sweep.
    let Ok(directory) = directory_in(&store, Creating::No).await else {
        return;
    };
    sweep(&directory).await;
}

/// Counts a sweep as ended, for the gate's rows to wait on rather than for a time.
fn a_sweep_ended() {
    #[cfg(feature = "gate")]
    SWEEPS_ENDED.with(|ended| ended.set(ended.get() + 1));
}

/// How many sweeps have ended on this page.
#[cfg(feature = "gate")]
pub fn sweeps_ended() -> u64 {
    SWEEPS_ENDED.with(Cell::get)
}

/// Each zip of the directory whose lock can be had at once — none of this page's own, which it
/// holds — removed if it has no mark, and with its mark once the mark is an hour old.
async fn sweep(directory: &FileSystemDirectoryHandle) {
    for name in zip_names(directory).await {
        if control_is("sweep-takes-held") {
            sweep_one(directory, &name).await;
            continue;
        }
        let directory = directory.clone();
        let swept = request_lock(&name.clone(), true, move |lock| {
            future_to_promise(async move {
                if !lock.is_null() {
                    sweep_one(&directory, &name).await;
                }
                Ok(JsValue::NULL)
            })
        });
        if let Ok(swept) = swept {
            let _ = JsFuture::from(swept).await;
        }
    }
}

async fn sweep_one(directory: &FileSystemDirectoryHandle, name: &str) {
    let due = match mark_of(directory, name).await {
        Mark::Absent => true,
        Mark::HandedOverAt(handed) => wall_clock() - handed >= DOWNLOAD_KEPT_MILLISECONDS,
        // A download may still be reading the zip; a later sweep reads the mark again.
        Mark::Unread => false,
    };
    if due {
        let _ = remove(name).await;
    }
}

/// What a zip's mark says of its download.
enum Mark {
    /// No mark: the zip was never handed over.
    Absent,
    /// Handed over at this moment of the wall clock.
    HandedOverAt(f64),
    /// The mark is there or may be, and could not be read.
    Unread,
}

async fn mark_of(directory: &FileSystemDirectoryHandle, name: &str) -> Mark {
    let read = async {
        #[cfg(feature = "gate")]
        if GATE.with(|gate| gate.borrow().mark_read_fails) {
            let refusal = web_sys::js_sys::Error::new("the gate refuses the mark's read");
            refusal.set_name("NotReadableError");
            return Err(refusal.into());
        }
        let file: FileSystemFileHandle =
            JsFuture::from(directory.get_file_handle(&format!("{name}{MARK}")))
                .await?
                .dyn_into()?;
        let mark: web_sys::File = JsFuture::from(file.get_file()).await?.dyn_into()?;
        Ok::<f64, JsValue>(mark.last_modified())
    };
    match read.await {
        Ok(handed) => Mark::HandedOverAt(handed),
        Err(error)
            if crate::files::error_name(&error) == "NotFoundError"
                || control_is("mark-unread-as-absent") =>
        {
            Mark::Absent
        }
        Err(_) => Mark::Unread,
    }
}

/// Every zip the directory holds, by its name; a mark whose zip is gone names it too.
async fn zip_names(directory: &FileSystemDirectoryHandle) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(keys) = Reflect::get(directory, &"keys".into())
        .and_then(|keys| keys.dyn_into::<Function>())
        .and_then(|keys| keys.call0(directory))
    else {
        return names;
    };
    let Ok(next) = Reflect::get(&keys, &"next".into()).and_then(|next| next.dyn_into::<Function>())
    else {
        return names;
    };
    loop {
        let Ok(step) = next.call0(&keys) else { break };
        let Ok(step) = JsFuture::from(Promise::from(step)).await else {
            break;
        };
        if Reflect::get(&step, &"done".into()).is_ok_and(|done| done.is_truthy()) {
            break;
        }
        let Some(entry) = Reflect::get(&step, &"value".into())
            .ok()
            .and_then(|value| value.as_string())
        else {
            continue;
        };
        let name = entry.strip_suffix(MARK).unwrap_or(&entry).to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// What the worker is posted beside a zip's request: the file it is to write, and in the gate's
/// build what the gate's rows ask of its store and its work.
pub fn posted_beside(zip: &PrivateZip) -> Result<Vec<(&'static str, JsValue)>, JsValue> {
    let file = Object::new();
    Reflect::set(&file, &"directory".into(), &DIRECTORY.into())?;
    Reflect::set(&file, &"name".into(), &zip.name.as_str().into())?;
    #[allow(unused_mut)]
    let mut beside = vec![("zip", file.into())];
    #[cfg(feature = "gate")]
    GATE.with(|gate| gate.borrow().posted_beside(&mut beside))?;
    Ok(beside)
}

/// A control of the gate's by its name: never set outside the gate's build.
pub fn control_is(name: &str) -> bool {
    #[cfg(feature = "gate")]
    return GATE.with(|gate| gate.borrow().control.as_deref() == Some(name));
    #[cfg(not(feature = "gate"))]
    {
        let _ = name;
        false
    }
}

/// What the gate's rows ask of the zips' store and worker, from the page's query.
#[cfg(feature = "gate")]
#[derive(Default)]
pub struct GateZips {
    pub control: Option<String>,
    /// The private file system refused, to the page and to the worker.
    pub no_store: bool,
    /// The page's private file system refused with an error of this name, the worker's not.
    pub store_error: Option<String>,
    /// The start's question waits for the gate's word `store`.
    pub store_question_held: bool,
    /// The worker's store full after this many bytes, writing short or, with `store_throws`,
    /// throwing the quota's error.
    pub store_limit_bytes: Option<f64>,
    pub store_throws: bool,
    /// The worker's file left holding four mebibytes from before when it is opened.
    pub prefill: bool,
    /// What the worker's work is asked to do wrong, in `entry.rs`'s names.
    pub breakage: String,
    /// A download's mark cannot be written.
    pub mark_fails: bool,
    /// A download's mark cannot be read, failing as a disk's error does.
    pub mark_read_fails: bool,
    /// A zip's beginning never settles, before its worker exists.
    pub begin_never_settles: bool,
    /// A zip's beginning waits for the gate's word `begin`, before its worker exists.
    pub begin_held: bool,
    /// A made zip's taking waits for the gate's word `take`, after its worker answered.
    pub take_held: bool,
    pub clock_ahead_milliseconds: f64,
}

#[cfg(feature = "gate")]
impl GateZips {
    fn posted_beside(&self, beside: &mut Vec<(&'static str, JsValue)>) -> Result<(), JsValue> {
        let stand_in = Object::new();
        Reflect::set(&stand_in, &"noStore".into(), &self.no_store.into())?;
        Reflect::set(&stand_in, &"prefill".into(), &self.prefill.into())?;
        Reflect::set(&stand_in, &"throws".into(), &self.store_throws.into())?;
        if let Some(limit) = self.store_limit_bytes {
            Reflect::set(&stand_in, &"limitBytes".into(), &limit.into())?;
        }
        beside.push(("zipStandIn", stand_in.into()));
        beside.push(("zipBreakage", self.breakage.as_str().into()));
        Ok(())
    }
}

#[cfg(feature = "gate")]
pub fn set_for_the_gate(gate: GateZips) {
    GATE.with(|current| *current.borrow_mut() = gate);
}

/// Moves the wall clock ahead by `milliseconds` more.
#[cfg(feature = "gate")]
pub fn move_the_clock_for_the_gate(milliseconds: f64) {
    GATE.with(|gate| gate.borrow_mut().clock_ahead_milliseconds += milliseconds);
}

/// How many downloaded zips are kept for their hour, and how many removals are left behind.
#[cfg(feature = "gate")]
pub fn kept_and_left_behind() -> (usize, usize) {
    (
        DOWNLOADED.with(|downloaded| downloaded.borrow().len()),
        LEFT_BEHIND.with(|left| left.borrow().len()),
    )
}
