//! The page's MIDI inputs, over the browser's own MIDI access, asked for without the right to
//! system-exclusive messages. Nothing is asked until a person's Refresh asks; once access is
//! granted the one access object is kept for the page's life, so a later Refresh reads its
//! inputs again and asks the browser nothing. The browser answers later than it is asked, and
//! the application reads where things stand on every wake.
//!
//! A connection opens its port and is open only once the port itself reads open and connected:
//! the opening's promise may resolve with the port still pending, because the device left
//! meanwhile, and such a port is read again on every wake until it opens. Its listener is set
//! then, by the connection that asked; an answer that comes for a connection already dropped
//! changes nothing. Dropping a connection takes its listener off the port before the listener
//! itself goes, since a message for a listener that has gone would end the page. Ports are never
//! closed: one with no listener sends the page nothing, and the browser lets go of them when the
//! page goes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use midi_evil::{
    MidiConnection, MidiConnectionState, MidiMessageHandler, MidiPort, MidiPorts, MidiStanding,
};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{MidiAccess, MidiMessageEvent, MidiPortConnectionState, MidiPortDeviceState};
use web_time::Instant;

use crate::describe;

/// The page's access to MIDI, kept for the page's life.
pub struct PageMidi {
    shared: Rc<RefCell<Access>>,
    /// Set by the browser's word that a port came, went or changed; read and cleared by the
    /// application. Apart from the rest, so the browser's event never waits on a borrow.
    list_changed: Rc<Cell<bool>>,
}

struct Access {
    standing: MidiStanding,
    /// The one access object, once the browser has granted it.
    granted: Option<MidiAccess>,
    /// Hears the browser say the list changed; taken off the access before it goes.
    on_state_change: Option<Closure<dyn FnMut(JsValue)>>,
}

impl Drop for Access {
    fn drop(&mut self) {
        if let Some(granted) = &self.granted {
            granted.set_onstatechange(None);
        }
    }
}

impl PageMidi {
    /// Reads only whether the browser has MIDI at all, which asks nothing.
    pub fn new() -> Self {
        let supported = web_sys::window()
            .is_some_and(|window| has_function(&window.navigator(), "requestMIDIAccess"));
        Self {
            shared: Rc::new(RefCell::new(Access {
                standing: if supported {
                    MidiStanding::NotAsked
                } else {
                    MidiStanding::Unsupported
                },
                granted: None,
                on_state_change: None,
            })),
            list_changed: Rc::new(Cell::new(false)),
        }
    }

    fn answered(
        shared: &RefCell<Access>,
        list_changed: &Rc<Cell<bool>>,
        answer: Result<JsValue, JsValue>,
    ) {
        let mut access = shared.borrow_mut();
        match answer {
            Ok(granted) => {
                let granted: MidiAccess = granted.unchecked_into();
                let heard = Rc::clone(list_changed);
                let on_state_change =
                    Closure::<dyn FnMut(JsValue)>::new(move |_: JsValue| heard.set(true));
                granted.set_onstatechange(Some(on_state_change.as_ref().unchecked_ref()));
                access.on_state_change = Some(on_state_change);
                access.granted = Some(granted);
                access.standing = MidiStanding::Granted;
                list_changed.set(true);
            }
            Err(error) => {
                access.standing = if is_a_refusal(&error) {
                    MidiStanding::Refused
                } else {
                    MidiStanding::Failed(describe(&error))
                };
            }
        }
    }
}

/// Whether `target` has a function called `name`; reading it calls nothing.
fn has_function(target: &JsValue, name: &str) -> bool {
    web_sys::js_sys::Reflect::get(target, &JsValue::from_str(name))
        .is_ok_and(|value| value.is_function())
}

/// A browser refuses by the person's answer, or its settings, with one of these two.
fn is_a_refusal(error: &JsValue) -> bool {
    web_sys::js_sys::Reflect::get(error, &JsValue::from_str("name"))
        .ok()
        .and_then(|name| name.as_string())
        .is_some_and(|name| name == "NotAllowedError" || name == "SecurityError")
}

impl MidiPorts for PageMidi {
    /// Asks only when there is no access and no request awaiting its answer: after a refusal or
    /// a failure, a Refresh asks again.
    fn ask(&mut self) {
        let mut access = self.shared.borrow_mut();
        if !matches!(
            access.standing,
            MidiStanding::NotAsked | MidiStanding::Refused | MidiStanding::Failed(_)
        ) {
            return;
        }
        let Some(window) = web_sys::window() else {
            access.standing = MidiStanding::Failed("the page has no window".to_owned());
            return;
        };
        let options = web_sys::MidiOptions::new();
        options.set_sysex(false);
        let promise = match window
            .navigator()
            .request_midi_access_with_options(&options)
        {
            Ok(promise) => promise,
            Err(error) => {
                access.standing = MidiStanding::Failed(describe(&error));
                return;
            }
        };
        access.standing = MidiStanding::Asking;
        let shared = Rc::clone(&self.shared);
        let list_changed = Rc::clone(&self.list_changed);
        wasm_bindgen_futures::spawn_local(async move {
            let answer = JsFuture::from(promise).await;
            Self::answered(&shared, &list_changed, answer);
        });
    }

    fn standing(&self) -> MidiStanding {
        self.shared.borrow().standing.clone()
    }

    /// Only the inputs whose device is there: a browser may keep an unplugged port in its map,
    /// reading disconnected, and that reads as one it removed.
    fn ports(&mut self) -> Vec<MidiPort> {
        let access = self.shared.borrow();
        let Some(granted) = &access.granted else {
            return Vec::new();
        };
        web_sys::js_sys::Array::from(&granted.inputs().values())
            .iter()
            .map(|input| input.unchecked_into::<web_sys::MidiInput>())
            .filter(|input| input.state() == MidiPortDeviceState::Connected)
            .map(|input| {
                let id = input.id();
                let name = input
                    .name()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| id.clone());
                MidiPort { id, name }
            })
            .collect()
    }

    fn list_changed(&mut self) -> bool {
        self.list_changed.replace(false)
    }

    fn connect(
        &mut self,
        port: &MidiPort,
        on_message: MidiMessageHandler,
    ) -> Box<dyn MidiConnection> {
        let input = self
            .shared
            .borrow()
            .granted
            .as_ref()
            .and_then(|granted| granted.inputs().get(&port.id));
        let Some(input) = input else {
            return Box::new(PageConnection::Gone);
        };
        let live = Rc::new(Cell::new(true));
        let answer = Rc::new(RefCell::new(None));
        let opening = input.open();
        {
            let live = Rc::clone(&live);
            let answer = Rc::clone(&answer);
            wasm_bindgen_futures::spawn_local(async move {
                let result = JsFuture::from(opening).await;
                if live.get() {
                    *answer.borrow_mut() = Some(result.map(drop).map_err(|error| describe(&error)));
                }
            });
        }
        Box::new(PageConnection::Asked(Opened {
            input,
            live,
            answer,
            on_message: Some(on_message),
            listener: None,
        }))
    }
}

enum PageConnection {
    /// The port was not among the access's inputs when it was chosen.
    Gone,
    Asked(Opened),
}

struct Opened {
    input: web_sys::MidiInput,
    /// Whether the connection still stands; an answer that comes after it has gone is dropped.
    live: Rc<Cell<bool>>,
    answer: Rc<RefCell<Option<Result<(), String>>>>,
    /// Handed to the listener when the port first reads open.
    on_message: Option<MidiMessageHandler>,
    listener: Option<Closure<dyn FnMut(MidiMessageEvent)>>,
}

impl Opened {
    fn reads_open(&self) -> bool {
        self.input.state() == MidiPortDeviceState::Connected
            && self.input.connection() == MidiPortConnectionState::Open
    }

    fn listen(&mut self) {
        let Some(mut on_message) = self.on_message.take() else {
            return;
        };
        let performance = web_sys::window().and_then(|window| window.performance());
        let listener =
            Closure::<dyn FnMut(MidiMessageEvent)>::new(move |event: MidiMessageEvent| {
                if let Ok(bytes) = event.data() {
                    let now = Instant::now();
                    let received_at = performance
                        .as_ref()
                        .and_then(|clock| {
                            Duration::try_from_secs_f64((clock.now() - event.time_stamp()) / 1000.0)
                                .ok()
                        })
                        .and_then(|age| now.checked_sub(age))
                        .unwrap_or(now);
                    on_message(&bytes, received_at);
                }
            });
        self.input
            .set_onmidimessage(Some(listener.as_ref().unchecked_ref()));
        self.listener = Some(listener);
    }
}

impl MidiConnection for PageConnection {
    fn state(&mut self) -> MidiConnectionState {
        let opened = match self {
            Self::Gone => {
                return MidiConnectionState::Failed("the port is no longer there".to_owned());
            }
            Self::Asked(opened) => opened,
        };
        let answer = opened.answer.borrow().clone();
        match answer {
            None => MidiConnectionState::Opening,
            Some(Err(reason)) => MidiConnectionState::Failed(reason),
            Some(Ok(())) if opened.listener.is_some() => MidiConnectionState::Open,
            Some(Ok(())) if opened.reads_open() => {
                opened.listen();
                MidiConnectionState::Open
            }
            Some(Ok(())) => MidiConnectionState::Opening,
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.live.set(false);
        if self.listener.is_some() {
            self.input.set_onmidimessage(None);
        }
        self.listener = None;
    }
}
