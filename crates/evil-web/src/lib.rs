//! MIDI Evil in a browser: one entry, run when the module is instantiated, that finds the page's
//! canvas and starts the workstation on it, with what it says written into the page beside the
//! canvas and the page's keys and focus kept apart from the browser's. On any other target this
//! crate is empty.
#![cfg(target_arch = "wasm32")]

mod audio;
mod bridge;
mod files;
mod fingers;
#[cfg(feature = "gate")]
mod gate;
mod held;
mod held_files;
mod keyboard;
mod live;
mod made_zips;
mod meters;
mod midi;
mod settle;
mod shell;
mod start;
mod worker;

use std::rc::Rc;
use std::task::Poll;

use wasm_bindgen::{JsCast, prelude::*};

/// The id of the canvas the page gives the workstation to draw on.
pub(crate) const CANVAS_ID: &str = "midi-evil-canvas";

/// What the bundle was built from, so the browser gate can refuse a pair built from different
/// trees and a worker of another release is told apart; one constant for the page and its worker.
const BUILD_IDENTITY: &str = evil_render_worker::BUILD_IDENTITY;

/// Writes the `log` records eframe and the workstation raise to the console, warnings and worse.
/// An error is written as a console error: eframe's own web logger writes it as a warning, which
/// nothing watching for errors would see.
struct ConsoleLogger;

impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = format!("[{}] {}", record.target(), record.args()).into();
        if record.level() == log::Level::Error {
            web_sys::console::error_1(&message);
        } else {
            web_sys::console::warn_1(&message);
        }
    }

    fn flush(&self) {}
}

static CONSOLE_LOGGER: ConsoleLogger = ConsoleLogger;

/// What a browser's error says, in words: its message, or the value itself.
pub(crate) fn describe(error: &JsValue) -> String {
    error
        .dyn_ref::<web_sys::js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

/// Without the panic hook and the console logger, a panic or a failure inside eframe in a
/// browser leaves no trace at all; both write to the console as errors.
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&format!("MIDI Evil panicked: {panic}").into());
    }));
    match log::set_logger(&CONSOLE_LOGGER) {
        Ok(()) => log::set_max_level(log::LevelFilter::Warn),
        Err(error) => {
            web_sys::console::error_1(&format!("MIDI Evil's console logger: {error}").into());
        }
    }
    wasm_bindgen_futures::spawn_local(async {
        if let Err(error) = start_on_canvas().await {
            start::fail(&describe(&error));
        }
    });
}

/// The page's meta element that says where the bundle is, as an address ending in `/`; a page
/// with none has its bundle beside it.
const BUNDLE_META: &str = r#"meta[name="midi-evil-bundle"]"#;

/// Starts the workstation with the launch a desktop gets with no arguments: no file, no single
/// instance to answer to, dialogs that choose nothing, previews played on the page's own audio,
/// the page's own MIDI inputs, and renders in the page's workers from the bundle the page names.
/// The canvas is given the build's identity first, so the page can see the workstation reached
/// it whatever follows; a start the page has already given up does not begin, and a failure
/// found before that is not said again.
async fn start_on_canvas() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("the page has no window")?;
    let document = window.document().ok_or("the page has no document")?;
    let canvas = document
        .get_element_by_id(CANVAS_ID)
        .ok_or_else(|| format!("the page has no element with the id {CANVAS_ID}"))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| format!("the element with the id {CANVAS_ID} is not a canvas"))?;
    canvas.set_attribute("data-build-identity", BUILD_IDENTITY)?;
    let bundle_base = document
        .query_selector(BUNDLE_META)?
        .and_then(|meta| meta.get_attribute("content"));
    let address =
        |file: &str| midi_evil::bundle_file_address(bundle_base.as_deref(), file, BUILD_IDENTITY);
    worker::set_script_address(address("worker.js")?);
    live::set_addresses(
        address("live-worklet.js")?,
        address("evil_live_worklet.wasm")?,
    );
    if start::given_up(&canvas) {
        return Ok(());
    }
    let mut bridge = bridge::Bridge::attach(&document, canvas.clone())?;
    let shared = Rc::new(keyboard::Shared::default());
    // Installed before eframe's own listeners, which it adds to the canvas when it starts; a
    // window listener in the capture phase runs before them all the same.
    keyboard::install(&window, &canvas, &shared)?;
    fingers::install(&window, &document, &canvas, &shared)?;
    end_every_render_when_the_page_leaves(&window)?;
    #[cfg(feature = "gate")]
    let gate_canvas = canvas.clone();
    // The runner's event handlers hold their own references to it, so it keeps running after
    // this handle is dropped.
    let page_canvas = canvas.clone();
    let main_pointer_is_a_finger = window
        .match_media("(pointer: coarse)")?
        .is_some_and(|coarse| coarse.matches());
    let runner = eframe::WebRunner::new();
    let start = runner.start(
        canvas,
        eframe::WebOptions::default(),
        Box::new(move |creation| {
            // eframe has made its text entry by now, and focuses it again only for a field.
            bridge
                .adopt_text_entry()
                .map_err(|error| format!("{error:?}"))?;
            // The frame's own accessibility tree is what the page is told from; with no
            // adapter attached, eframe builds none unless asked.
            creation.egui_ctx.enable_accesskit();
            shared
                .fingers
                .replace(Some(midi_evil::finger_feed(&creation.egui_ctx)));
            if main_pointer_is_a_finger {
                midi_evil::main_pointer_is_a_finger(&creation.egui_ctx);
            }
            #[cfg(not(feature = "gate"))]
            made_zips::ask_and_sweep_at_start();
            #[cfg(not(feature = "gate"))]
            let app = midi_evil::StudioApp::new(
                creation,
                midi_evil::LaunchOptions::default(),
                None,
                Box::new(()),
                Box::new(audio::PageOutput(creation.egui_ctx.clone())),
                Box::new(midi::PageMidi::new()),
                Box::new(worker::PageWorkers(creation.egui_ctx.clone())),
            )
            .keeping_files_elsewhere(Box::new(files::PageFiles::new(
                creation.egui_ctx.clone(),
                files::StandIns::default(),
            )));
            #[cfg(feature = "gate")]
            let app =
                gate::application(creation, &gate_canvas).map_err(|error| format!("{error:?}"))?;
            let app = app.playing_live_through(Box::new(live::PageLiveOutput::new(
                creation.egui_ctx.clone(),
            )));
            Ok(Box::new(shell::Shell::new(app, bridge, shared)))
        }),
    );
    keeping_the_pages_focus(&page_canvas, start).await
}

/// Waits for `start`, whose first step can take no focus.
///
/// eframe focuses its text entry as it makes it, beside the canvas and long before the
/// application exists: a visitor reading the page's notes would be moved off them, and one who had
/// not pressed a key yet would enter the editor without passing them. Taking the focus away again
/// is not enough, because a browser's next Tab starts from the element that last had it. So for
/// that step alone the canvas stands in an inert element, in which nothing can be focused.
async fn keeping_the_pages_focus<Output>(
    canvas: &web_sys::Node,
    start: impl Future<Output = Result<Output, JsValue>>,
) -> Result<Output, JsValue> {
    let mut start = std::pin::pin!(start);
    let page = canvas.owner_document().ok_or("the canvas has no page")?;
    let parent = canvas
        .parent_node()
        .ok_or("the canvas is not in the page")?;
    let inert = page.create_element("div")?;
    inert.set_attribute("inert", "")?;
    // It lays nothing out, so what is in it is measured where the page has it.
    inert.set_attribute("style", "display: contents")?;
    parent.insert_before(&inert, Some(canvas))?;
    inert.append_child(canvas)?;
    let first_step =
        std::future::poll_fn(|context| Poll::Ready(start.as_mut().poll(context))).await;
    while let Some(child) = inert.first_child() {
        parent.insert_before(&child, Some(&inert))?;
    }
    inert.remove();
    match first_step {
        Poll::Ready(started) => started,
        Poll::Pending => start.await,
    }
}

/// Ends every render still running and lets go of a held sound and the last download when the
/// page is left: a worker would end with its page all the same, but a page kept for going back
/// keeps what it holds.
fn end_every_render_when_the_page_leaves(window: &web_sys::Window) -> Result<(), JsValue> {
    let leaving = Closure::<dyn FnMut()>::new(|| {
        worker::end_every_render();
        held_files::let_go_of_the_last_download();
    });
    window.add_event_listener_with_callback("pagehide", leaving.as_ref().unchecked_ref())?;
    // The page's own listener, for the page's life.
    leaving.forget();
    Ok(())
}
