//! How the workstation is laid out: wide, compact or as on a phone, and whether what is pressed is
//! sized for a finger. It is picked from the space there is and from whether a finger is used, and
//! never from which build is running, so an application on a phone gets what a page there gets. It
//! is settled once at the start of a frame and kept in egui's memory, and every view asks for it; a
//! view may divide the room it is given, but chooses no arrangement from a number of its own.

use eframe::egui::{self, Vec2};

/// Narrower than this is a phone held upright.
const PHONE_WIDTH: f32 = 600.0;
/// Shorter than this is a phone on its side, with or without a page around the editor. The
/// desktop's smallest window leaves the editor a little more than this inside the page.
const PHONE_HEIGHT: f32 = 432.0;
const WIDE_WIDTH: f32 = 1_120.0;
/// From this width a low window is a phone on its side, whose one bar fits. In less, a page's
/// larger text has left an upright phone little height.
const SIDEWAYS_WIDTH: f32 = 520.0;

/// The least side of what a finger presses.
pub const TOUCH_TARGET: f32 = 44.0;
/// The height of a button or a field for a mouse.
pub const MOUSE_TARGET: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Wide,
    Compact,
    Phone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub form: Form,
    /// What is pressed is sized for a finger.
    pub touch: bool,
    /// A phone on its side, with little height.
    pub sideways: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            form: Form::Wide,
            touch: false,
            sideways: false,
        }
    }
}

impl Layout {
    pub fn is_wide(self) -> bool {
        self.form == Form::Wide
    }

    pub fn is_phone(self) -> bool {
        self.form == Form::Phone
    }

    /// Between a view and what is around it.
    pub fn view_margin(self) -> egui::Margin {
        match self.form {
            Form::Phone if self.sideways => egui::Margin::symmetric(6, 1),
            Form::Phone => egui::Margin::symmetric(8, 6),
            Form::Wide | Form::Compact => egui::Margin::same(16),
        }
    }

    /// The least size of a button that its words or its picture do not make large enough: a
    /// finger's, and none for a mouse.
    pub fn least_button(self) -> Vec2 {
        if self.touch {
            Vec2::splat(TOUCH_TARGET)
        } else {
            Vec2::ZERO
        }
    }

    /// The least height of what is pressed.
    pub fn target(self) -> f32 {
        if self.touch {
            TOUCH_TARGET
        } else {
            MOUSE_TARGET
        }
    }
}

/// The layout for `space`, which is what is left after the safe-area insets.
pub fn pick(space: Vec2, touch: bool) -> Layout {
    let low = space.y < PHONE_HEIGHT;
    let form = if low || space.x < PHONE_WIDTH {
        Form::Phone
    } else if space.x >= WIDE_WIDTH {
        Form::Wide
    } else {
        Form::Compact
    };
    Layout {
        form,
        touch,
        sideways: low && space.x >= SIDEWAYS_WIDTH,
    }
}

/// A window of about this size, held to what the screen has clear of a notch and scrolled where it
/// needs more.
pub fn held_to_the_screen<'a>(
    context: &egui::Context,
    window: egui::Window<'a>,
    wanted: Vec2,
) -> egui::Window<'a> {
    const CLEAR: f32 = 8.0;
    let screen = context.content_rect().shrink(CLEAR);
    let frame = egui::Frame::window(&context.global_style())
        .total_margin()
        .sum();
    let title = egui::vec2(0.0, of(context).target() + 8.0);
    let room = (screen.size() - frame - title).max(Vec2::splat(TOUCH_TARGET));
    window
        .default_size(wanted.min(room))
        .max_size(room)
        .constrain_to(screen)
}

/// What a window holds. On a phone it scrolls as one, so nothing in it is beyond the screen.
pub fn window_body<R>(ui: &mut egui::Ui, name: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !of(ui.ctx()).is_phone() {
        return part(ui, name, body);
    }
    let most = ui.ctx().content_rect().height() - 2.0 * TOUCH_TARGET;
    show_there_is_more(ui);
    let scroll = egui::ScrollArea::vertical()
        .id_salt(("window", name))
        .max_height(most)
        // As high as what it holds from its first frame, and not as the window happened to be.
        .min_scrolled_height(most)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            crate::accessibility::following_the_focus(ui, |ui| part(ui, name, body))
        });
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, name);
    scroll.inner
}

/// The bar of what scrolls is in sight before it is touched: a finger has no pointer to bring it
/// out, and items can end just where the screen does.
fn show_there_is_more(ui: &mut egui::Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.dormant_handle_opacity = 0.8;
    scroll.floating_width = scroll.floating_width.max(4.0);
}

/// What a menu holds. It scrolls where the screen is lower than its items, as a phone's on its side
/// is: egui keeps a menu on the screen and cuts what is too much for it.
pub fn menu_body<R>(ui: &mut egui::Ui, name: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::popup(ui.style()).total_margin().sum().y;
    let most = ui.ctx().content_rect().height() - frame;
    show_there_is_more(ui);
    let scroll = egui::ScrollArea::vertical()
        .id_salt(("menu", name))
        .max_height(most)
        // Not only as high as what is left under its button.
        .min_scrolled_height(most)
        .show(ui, |ui| crate::accessibility::following_the_focus(ui, body));
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, name);
    scroll.inner
}

/// A button whose words are too short to make it as wide as a finger needs.
pub fn short_button<'a>(
    context: &egui::Context,
    content: impl egui::IntoAtoms<'a>,
) -> egui::Button<'a> {
    egui::Button::new(content).min_size(of(context).least_button())
}

/// Draws a part of a view that stands beside another in one form and under it in the next. egui
/// counts the ids of what is drawn from what is around it, so without an id of its own the part's
/// controls would be others in the next form, and the focus would be lost from them.
pub fn part<R>(ui: &mut egui::Ui, name: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(egui::Id::unique(("part-of-a-view", name))),
        body,
    )
    .inner
}

/// The controls of a part that stands in its row where there is room, and in a menu where there is
/// not. The row has its own room, so this may change while the form does not.
#[derive(Default)]
pub struct Foldable {
    /// The button of the menu they are in.
    opener: Option<egui::Id>,
    /// Each control drawn, by a name it has in both places.
    controls: Vec<(&'static str, egui::Id)>,
}

#[derive(Clone, Copy)]
struct Folded {
    in_a_menu: bool,
    /// What had the focus, and which control that is: for the menu's button, the one that folded
    /// into it with the focus.
    held: Option<(egui::Id, Option<&'static str>)>,
}

impl Foldable {
    pub fn control(&mut self, name: &'static str, response: &egui::Response) {
        self.controls.push((name, response.id));
    }

    pub fn opener(&mut self, response: &egui::Response) {
        self.opener = Some(response.id);
    }

    /// After the part is drawn: the focus goes with its control from the row into the menu's
    /// button, and from the menu to the control in the row.
    pub fn keep_the_focus(self, context: &egui::Context, part: &str) {
        let id = egui::Id::unique(("folded", part));
        let before: Option<Folded> = context.data(|data| data.get_temp(id));
        let in_a_menu = self.opener.is_some();
        let focused = context.memory(|memory| memory.focused());
        // The focus may have gone elsewhere since this part was last drawn.
        let held = before
            .and_then(|before| before.held)
            .filter(|(widget, _)| focused == Some(*widget));
        let named = |wanted: Option<&'static str>| {
            (self.controls.iter()).find(|(name, _)| Some(*name) == wanted)
        };
        let moved = before.is_some_and(|before| before.in_a_menu != in_a_menu);
        if moved && let Some((_, name)) = held {
            let in_the_row = named(name).or(self.controls.first()).map(|(_, id)| *id);
            if let Some(next) = self.opener.or(in_the_row) {
                context.memory_mut(|memory| memory.request_focus(next));
            }
        }
        let focused = context.memory(|memory| memory.focused());
        let held = focused.and_then(|focused| {
            if self.opener == Some(focused) {
                return Some((focused, held.and_then(|(_, name)| name)));
            }
            let control = (self.controls.iter()).find(|(_, control)| *control == focused);
            control.map(|(name, _)| (focused, Some(*name)))
        });
        context.data_mut(|data| data.insert_temp(id, Folded { in_a_menu, held }));
    }
}

#[derive(Clone, Copy, Default)]
struct Settled {
    layout: Option<Layout>,
    /// The main pointer is a finger, or one has been used.
    touch: bool,
    window: Option<Vec2>,
    /// The window changed size under a press that is not over yet.
    press_is_cut: bool,
    /// The form changed in this frame, with the focus here.
    focus: Option<Focus>,
}

#[derive(Clone, Copy)]
struct Focus {
    on: egui::Id,
    /// What opened the menu the focus was in.
    opener: Option<egui::Id>,
}

fn memory_id() -> egui::Id {
    egui::Id::unique("layout")
}

/// The layout of the frame being drawn.
pub fn of(context: &egui::Context) -> Layout {
    let settled: Settled = context
        .data(|data| data.get_temp(memory_id()))
        .unwrap_or_default();
    settled.layout.unwrap_or_default()
}

/// Told by a front end that knows the main pointer to be a finger before one has been used.
pub fn main_pointer_is_a_finger(context: &egui::Context) {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<Settled>(memory_id()).touch = true;
    });
}

/// Whether the window changed size since the pointer was pressed. The press is over then for what
/// follows the pointer: what it holds was moved from under a pointer that did not move, and egui
/// still tells where that pointer is, in the frame the drag ends and in the one that lets go.
pub fn press_is_cut(context: &egui::Context) -> bool {
    context
        .data(|data| data.get_temp::<Settled>(memory_id()))
        .is_some_and(|settled| settled.press_is_cut)
}

/// Ends the press there is, as a window that changed size does: what it was on was covered, or came
/// back, under a pointer that did not move.
pub fn cut_the_press(context: &egui::Context) {
    if context.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
        context.data_mut(|data| {
            data.get_temp_mut_or_default::<Settled>(memory_id())
                .press_is_cut = true;
        });
    }
}

/// The scroll bars in this column stand beside what they scroll. egui floats them over it, where
/// they take the presses meant for the buttons at the column's edge.
pub fn scroll_bars_beside(ui: &mut egui::Ui) {
    let bars = &mut ui.spacing_mut().scroll;
    bars.floating_allocated_width = bars.bar_width;
}

/// Ends a wrapped row that has no room for a button with these words. egui wraps before a widget,
/// and not before the scope that gives one an id of its own.
pub fn wrap_before_a_button(ui: &mut egui::Ui, words: &str) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(words.to_owned(), font, egui::Color32::PLACEHOLDER);
    let width = words.size().x + 2.0 * ui.spacing().button_padding.x;
    if ui.layout().main_wrap() && ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
}

/// Settles this frame's layout, after the fingers are heard and before anything is drawn. A
/// window that changed size ends the drag in progress, which keeps the value it had: a finger that
/// did not move would otherwise change it. Another form, and the first change to a finger's
/// sizes, wait until nothing is pressed and nothing is typed, so that neither moves a control from
/// under the hand on it.
pub fn begin_frame(root: &mut egui::Ui) {
    let context = &root.ctx().clone();
    let mut settled: Settled = context
        .data(|data| data.get_temp(memory_id()))
        .unwrap_or_default();
    let fingers = crate::fingers::of(context);
    // egui is told of touches itself where no page tells of each finger.
    // A tap may begin and end within one frame.
    let touched = context.input(|input| {
        let told = |event: &egui::Event| matches!(event, egui::Event::Touch { .. });
        input.any_touches() || input.events.iter().any(told)
    });
    settled.touch |= fingers.lead() || touched;
    let (down, let_go) =
        context.input(|input| (input.pointer.any_down(), input.pointer.any_released()));
    // Another press may follow the one that was cut without a frame between them; a second button
    // beside the one still held is not another press.
    let pressed_anew = context.input(|input| {
        use egui::PointerButton::{Extra1, Extra2, Middle, Primary, Secondary};
        let pointer = &input.pointer;
        let held_over = |button| pointer.button_down(button) && !pointer.button_pressed(button);
        pointer.any_pressed()
            && ![Primary, Secondary, Middle, Extra1, Extra2]
                .into_iter()
                .any(held_over)
    });
    settled.press_is_cut &= (down || let_go) && !pressed_anew;
    let window = context.viewport_rect().size();
    if settled
        .window
        .replace(window)
        .is_some_and(|before| before != window)
    {
        context.stop_dragging();
        settled.press_is_cut |= down || let_go;
    }
    // A finger the system took away: egui keeps its press for down, and a mouse that moves next
    // would go on with it.
    let taken_away = context.input(|input| {
        let cancelled = |event: &egui::Event| {
            let egui::Event::Touch { phase, .. } = event else {
                return false;
            };
            *phase == egui::TouchPhase::Cancel
        };
        input.raw.events.iter().any(cancelled)
    });
    if taken_away {
        context.stop_dragging();
        settled.press_is_cut |= down || let_go;
    }
    let wanted = pick(context.content_rect().size(), settled.touch);
    let in_hand = fingers.any_down()
        || !fingers.changes().is_empty()
        || touched
        || down
        || let_go
        || context.text_edit_focused();
    if settled.layout != Some(wanted) {
        if settled.layout.is_none() || !in_hand {
            if settled.layout.is_some_and(|before| {
                (before.form, before.sideways) != (wanted.form, wanted.sideways)
            }) {
                settled.focus = focus_with_its_opener(context);
                egui::Popup::close_all(context);
            }
            settled.layout = Some(wanted);
            crate::theme::size_for(context, wanted);
            // The root was made before the sizes were known, and what is drawn in it takes its own.
            root.reset_style();
        } else {
            context.request_repaint();
        }
    }
    context.data_mut(|data| data.insert_temp(memory_id(), settled));
}

fn focus_with_its_opener(context: &egui::Context) -> Option<Focus> {
    let on = context.memory(|memory| memory.focused())?;
    let opener = opener_of_the_menu_with(context, on);
    Some(Focus { on, opener })
}

/// The button whose menu this widget is in, as the last whole frame drew them.
pub fn opener_of_the_menu_with(context: &egui::Context, widget: egui::Id) -> Option<egui::Id> {
    context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        let menu = widgets.get(widget)?.layer_id.id;
        widgets
            .layers()
            .flat_map(|(_, widgets)| widgets.iter())
            .map(|widget| widget.id)
            .find(|widget| widget.with("popup") == menu)
    })
}

/// After everything is drawn: in the frame the form changed, the focus stays on its control where
/// that is still drawn, and else goes to what opened its menu, or to `otherwise`.
pub fn keep_the_focus(context: &egui::Context, otherwise: Option<egui::Id>) {
    let focus = context.data_mut(|data| {
        data.get_temp_mut_or_default::<Settled>(memory_id())
            .focus
            .take()
    });
    let Some(focus) = focus else { return };
    let drawn = |widget: &egui::Id| {
        context.viewport(|viewport| viewport.this_pass.widgets.get(*widget).is_some())
    };
    // A part that went into a menu, or came out of one, may have moved it already.
    let still_there = context.memory(|memory| memory.focused().is_none_or(|now| now == focus.on));
    if still_there
        && !drawn(&focus.on)
        && let Some(next) = focus.opener.filter(drawn).or(otherwise)
    {
        context.memory_mut(|memory| memory.request_focus(next));
    }
}

/// Draws `body` clear of a phone's notch and home bar. egui's windows and menus keep clear of
/// them by themselves, and its root does not.
pub fn within_the_safe_area(root: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    let safe = root.ctx().content_rect();
    root.scope_builder(
        egui::UiBuilder::new()
            .scope_id(egui::Id::unique("safe-area"))
            .max_rect(safe),
        body,
    );
}

#[cfg(test)]
mod tests;
