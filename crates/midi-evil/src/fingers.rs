//! Every finger on a touch screen, one by one. egui has one pointer: the first finger moves it, a
//! second one's press lands on it as well, and in a browser any finger's lift lets it go. So a page
//! tells of each finger here, in the order things happened, before it tells egui. An instrument
//! plays from these and not from the pointer while the last thing pressed was a finger, and the
//! buttons used while playing answer a finger that egui gives no click.
//!
//! Where nothing feeds it, as on the desktop, no finger is ever down and the pointer plays.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Id, PointerButton, Pos2, Rect, Response};

/// How long a press waits for the window to have the focus: a page's first tap gives it the focus
/// only as the finger lifts, unless the page takes it at the press.
const WAITS_FOR_THE_FOCUS_SECONDS: f64 = 0.5;

/// One finger, from its press to its lift.
pub type FingerId = i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FingerPhase {
    Pressed,
    Moved,
    Lifted,
    /// The browser took the touch away: it lifts, and presses no button.
    Cancelled,
}

#[derive(Clone, Copy, Debug)]
enum Told {
    Finger(FingerId, FingerPhase, Pos2),
    AnotherPointerPressed,
}

/// Where a page tells of its fingers.
#[derive(Clone, Default)]
pub struct FingerFeed(Arc<Mutex<Vec<Told>>>);

impl FingerFeed {
    fn tell(&self, told: Told) {
        if let Ok(mut waiting) = self.0.lock() {
            waiting.push(told);
        }
    }

    /// `position` is in the page's own pixels, from the canvas' top left corner.
    pub fn finger(&self, finger: FingerId, phase: FingerPhase, position: Pos2) {
        self.tell(Told::Finger(finger, phase, position));
    }

    /// A mouse or a pen was pressed: the instruments are the pointer's again.
    pub fn another_pointer_pressed(&self) {
        self.tell(Told::AnotherPointerPressed);
    }

    fn take(&self) -> Vec<Told> {
        self.0
            .lock()
            .map(|mut waiting| std::mem::take(&mut *waiting))
            .unwrap_or_default()
    }

    fn is_empty(&self) -> bool {
        self.0.lock().is_ok_and(|waiting| waiting.is_empty())
    }
}

/// Where a finger came down.
#[derive(Clone, Copy, Debug)]
struct Began {
    at: Pos2,
    /// The uppermost thing there that takes a press, so that a finger on a window or on a
    /// scrollbar plays nothing under it.
    on: Option<Id>,
    /// It has since moved further than a click may, which scrolls a view and carries its buttons
    /// along under the finger.
    wandered: bool,
}

/// One thing a finger did.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub finger: FingerId,
    pub phase: FingerPhase,
    pub at: Pos2,
    began: Began,
}

impl Change {
    /// Whether this finger came down in `area` of this widget, with nothing over it.
    pub fn began_on(&self, widget: &Response, area: Rect) -> bool {
        self.began.on == Some(widget.id) && area.contains(self.began.at)
    }
}

/// What the fingers did in one frame.
#[derive(Clone, Default)]
pub struct Fingers {
    changes: Arc<[Change]>,
    lead: bool,
    all_gone: bool,
    any_down: bool,
}

impl Fingers {
    /// Whether a finger is on the screen.
    pub fn any_down(&self) -> bool {
        self.any_down
    }

    /// In the order they came.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Whether the last thing pressed was a finger, so that the pointer's press is its and no
    /// instrument hears it from there.
    pub fn lead(&self) -> bool {
        self.lead
    }

    /// The window lost the focus, and the lifts that follow may go unheard.
    pub fn all_gone(&self) -> bool {
        self.all_gone
    }
}

#[derive(Clone, Default)]
struct Tracker {
    feed: FingerFeed,
    down: BTreeMap<FingerId, Began>,
    waiting_since: Option<f64>,
    frame: Fingers,
}

fn memory_id() -> egui::Id {
    egui::Id::unique("fingers")
}

fn tracker(context: &egui::Context) -> Tracker {
    context.data(|data| data.get_temp(memory_id()).unwrap_or_default())
}

/// Where this context hears of its fingers.
pub fn feed(context: &egui::Context) -> FingerFeed {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<Tracker>(memory_id())
            .feed
            .clone()
    })
}

/// What the fingers did in the frame being drawn.
pub fn of(context: &egui::Context) -> Fingers {
    tracker(context).frame
}

/// Takes in what the page told of since the last frame, before anything is drawn.
pub fn begin_frame(context: &egui::Context) {
    let mut tracker = tracker(context);
    let (focused, now) = context.input(|input| (input.focused, input.time));
    tracker.frame.changes = Arc::default();
    tracker.frame.all_gone = !focused;
    if focused {
        tracker.waiting_since = None;
        let zoom = context.zoom_factor();
        let changes: Vec<_> = tracker
            .feed
            .take()
            .into_iter()
            .filter_map(|told| tracker.take_in(told, zoom, context))
            .collect();
        tracker.frame.changes = changes.into();
    } else {
        tracker.down.clear();
        if tracker.feed.is_empty() {
            tracker.waiting_since = None;
        } else if now - *tracker.waiting_since.get_or_insert(now) > WAITS_FOR_THE_FOCUS_SECONDS {
            tracker.feed.take();
            tracker.waiting_since = None;
            // What the finger does next is not known here, so the pointer it moves is heard.
            tracker.frame.lead = false;
        }
    }
    tracker.frame.any_down = !tracker.down.is_empty();
    context.data_mut(|data| data.insert_temp(memory_id(), tracker));
}

/// The uppermost widget that takes a press at `at`, as the last frame drew them. Beside a button
/// and on nothing else to click, it is the button, as it is for egui's pointer.
fn uppermost_at(context: &egui::Context, at: Pos2) -> Option<Id> {
    let layer = context.layer_id_at(at)?;
    let reach = reach(context);
    context.viewport(|viewport| {
        let widgets = || {
            let widgets = viewport.prev_pass.widgets.get_layer(layer);
            widgets.filter(|widget| widget.enabled && widget.sense.interactive())
        };
        let under = widgets()
            .filter(|widget| widget.interact_rect.contains(at))
            .last();
        let beside = || {
            widgets()
                .filter(|widget| widget.sense.senses_click() && widget.interact_rect.is_positive())
                .map(|widget| (widget.interact_rect.distance_to_pos(at), widget))
                .filter(|(distance, _)| (f32::MIN_POSITIVE..=reach).contains(distance))
                .min_by(|(one, _), (other, _)| one.total_cmp(other))
                .map(|(_, widget)| widget)
        };
        under
            .filter(|widget| widget.sense.senses_click())
            .or_else(beside)
            .or(under)
            .map(|widget| widget.id)
    })
}

/// How far beside a button a press still finds it.
fn reach(context: &egui::Context) -> f32 {
    context.global_style().interaction.interact_radius
}

impl Tracker {
    fn take_in(&mut self, told: Told, zoom: f32, context: &egui::Context) -> Option<Change> {
        let Told::Finger(finger, phase, position) = told else {
            self.frame.lead = false;
            return None;
        };
        let at = (position.to_vec2() / zoom).to_pos2();
        let began = match phase {
            FingerPhase::Pressed => {
                self.frame.lead = true;
                let began = Began {
                    at,
                    on: uppermost_at(context, at),
                    wandered: false,
                };
                self.down.insert(finger, began);
                began
            }
            FingerPhase::Moved | FingerPhase::Lifted | FingerPhase::Cancelled => {
                let furthest = context.options(|options| options.input_options.max_click_dist);
                let began = self.down.get_mut(&finger)?;
                began.wandered |= began.at.distance(at) > furthest;
                let began = *began;
                if phase != FingerPhase::Moved {
                    self.down.remove(&finger);
                }
                began
            }
        };
        Some(Change {
            finger,
            phase,
            at,
            began,
        })
    }
}

/// Whether the pointer's press is a finger's: by what a page tells of it, and on the desktop by
/// egui's own touches.
pub fn point(context: &egui::Context) -> bool {
    of(context).lead()
        || context.input(|input| {
            let touches = |event: &egui::Event| matches!(event, egui::Event::Touch { .. });
            input.any_touches() || input.raw.events.iter().any(touches)
        })
}

/// How often a button was pressed this frame: by the pointer or a key as egui tells it, or by any
/// finger that came down on it and lifted from it without wandering, whatever the others hold.
pub fn presses(response: &Response) -> usize {
    let fingers = of(&response.ctx);
    if !fingers.lead() {
        return usize::from(response.clicked());
    }
    let near = response.interact_rect.expand(reach(&response.ctx));
    let taps = fingers
        .changes()
        .iter()
        .filter(|change| {
            change.phase == FingerPhase::Lifted
                && !change.began.wandered
                && response.enabled()
                && change.began_on(response, near)
                && near.contains(change.at)
        })
        .count();
    let by_a_key = response.clicked() && !response.clicked_by(PointerButton::Primary);
    taps + usize::from(by_a_key)
}

/// Whether a button was pressed this frame, as [`presses`] counts it.
pub fn pressed(response: &Response) -> bool {
    presses(response) > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{ScrollArea, Sense, vec2};

    #[test]
    fn a_finger_on_a_scrollbar_is_not_on_what_the_bar_covers() {
        let context = egui::Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0));
        let mut on_the_surface = Vec::new();
        for frame in 0..6 {
            // The bar is as wide as it gets only with something near it.
            let bar = egui::pos2(area.right() - 3.0, 50.0);
            if frame == 4 {
                feed(&context).finger(1, FingerPhase::Pressed, bar);
                feed(&context).finger(2, FingerPhase::Pressed, area.center());
            }
            let input = egui::RawInput {
                screen_rect: Some(area),
                focused: true,
                events: vec![egui::Event::PointerMoved(bar)],
                ..Default::default()
            };
            crate::headless_frame::run(&context, input, |ui| {
                begin_frame(ui.ctx());
                ScrollArea::vertical().show(ui, |ui| {
                    let (surface, _) =
                        ui.allocate_painter(vec2(200.0, 900.0), Sense::click_and_drag());
                    for change in of(ui.ctx()).changes() {
                        assert!(surface.interact_rect.contains(change.at));
                        if change.began_on(&surface, surface.interact_rect) {
                            on_the_surface.push(change.finger);
                        }
                    }
                });
            });
        }
        assert_eq!(on_the_surface, [2]);
    }
}
