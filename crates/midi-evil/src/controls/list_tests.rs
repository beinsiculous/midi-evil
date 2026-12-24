use super::*;
use eframe::egui::{Event, Key, Modifiers, Pos2, RawInput, accesskit};

const ITEMS: [&str; 3] = ["First", "Second", "Third"];

/// One combo box offering `ITEMS`, drawn by the rule or, to compare it with, by egui's own list;
/// in the window `window_open` holds the open state of, when that is `Some`.
struct ListHarness {
    context: egui::Context,
    chosen: usize,
    by_the_rule: bool,
    window_open: Option<bool>,
    combo: egui::Id,
    time: f64,
    output: egui::FullOutput,
}

impl ListHarness {
    fn new(by_the_rule: bool, window_open: Option<bool>) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut harness = Self {
            context,
            chosen: 0,
            by_the_rule,
            window_open,
            combo: egui::Id::NULL,
            time: 0.0,
            output: egui::FullOutput::default(),
        };
        harness.run(vec![]);
        harness.run(vec![]);
        harness
    }

    fn run(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let input = RawInput {
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let context = self.context.clone();
        self.output =
            crate::headless_frame::run(&context, input, |ui| match self.window_open.take() {
                Some(mut open) => {
                    egui::Window::new("Window")
                        .open(&mut open)
                        .show(ui.ctx(), |ui| self.draw(ui));
                    self.window_open = Some(open);
                }
                None => self.draw(ui),
            });
    }

    fn draw(&mut self, ui: &mut Ui) {
        let combo = egui::ComboBox::from_id_salt("list").selected_text(ITEMS[self.chosen]);
        let chosen = &mut self.chosen;
        let shown = if self.by_the_rule {
            combo.show_list(ui, "Item", "Items", |ui| {
                for (index, item) in ITEMS.into_iter().enumerate() {
                    ui.list_value(chosen, index, item);
                }
            })
        } else {
            #[expect(
                clippy::disallowed_methods,
                reason = "egui's own list, which the rule is compared with"
            )]
            let shown = combo.show_ui(ui, |ui| {
                for (index, item) in ITEMS.into_iter().enumerate() {
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "egui's own item, which the rule is compared with"
                    )]
                    ui.selectable_value(chosen, index, item);
                }
            });
            shown
        };
        self.combo = shown.response.id;
    }

    fn open(&self) -> bool {
        egui::ComboBox::is_open(&self.context, self.combo)
    }

    fn focused(&self) -> Option<egui::Id> {
        self.context.memory(|memory| memory.focused())
    }

    fn node(&self, label: &str) -> (accesskit::NodeId, accesskit::Node) {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(_, node)| node.label() == Some(label))
            .cloned()
            .unwrap_or_else(|| panic!("no node named {label:?}"))
    }

    fn press(&mut self, node: accesskit::NodeId, action: accesskit::Action) {
        self.run(vec![Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node: node,
                data: None,
            },
        )]);
    }

    fn key(&mut self, key: Key) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.run(vec![event(true), event(false)]);
    }

    fn click_at(&mut self, position: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.run(vec![Event::PointerMoved(position), button(true)]);
        self.run(vec![button(false)]);
    }

    fn centre_of_combo(&self) -> Pos2 {
        self.context
            .read_response(self.combo)
            .expect("the combo box is drawn")
            .rect
            .center()
    }

    fn centre_of(&self, label: &str) -> Pos2 {
        let bounds = self.node(label).1.bounds().expect("the item has bounds");
        egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }

    /// The combo box given the focus, its list opened with Enter, and Tab to the item `label`.
    fn tab_to_the_item(&mut self, label: &str) {
        self.press(self.combo.accesskit_id(), accesskit::Action::Focus);
        self.key(Key::Enter);
        assert!(self.open(), "Enter opens the list");
        // The list itself is a stop before its items.
        for _ in 0..=ITEMS.len() {
            self.key(Key::Tab);
            if self.focused().map(|widget| widget.accesskit_id()) == Some(self.node(label).0) {
                return;
            }
        }
        panic!("Tab in the open list never reached {label}");
    }
}

#[test]
fn an_item_chosen_by_an_assistive_technologys_press_closes_the_list_and_focuses_the_combo_box() {
    let mut harness = ListHarness::new(true, None);
    harness.press(harness.combo.accesskit_id(), accesskit::Action::Click);
    assert!(harness.open(), "the press opens the list");
    // egui measures a new list for one frame before its items are there to be pressed.
    harness.run(vec![]);
    harness.press(harness.node("Second").0, accesskit::Action::Click);
    assert_eq!(harness.chosen, 1);
    assert!(!harness.open(), "the list stayed open after the choice");
    assert_eq!(harness.focused(), Some(harness.combo));
}

#[test]
fn an_item_chosen_with_keys_closes_the_list_and_focuses_the_combo_box() {
    let mut harness = ListHarness::new(true, None);
    harness.tab_to_the_item("Third");
    harness.key(Key::Enter);
    assert_eq!(harness.chosen, 2);
    assert!(!harness.open(), "the list stayed open after the choice");
    assert_eq!(harness.focused(), Some(harness.combo));
}

#[test]
fn escape_closes_the_list_and_gives_the_focus_back_to_the_combo_box() {
    let mut harness = ListHarness::new(true, None);
    harness.tab_to_the_item("Second");
    harness.key(Key::Escape);
    assert_eq!(harness.chosen, 0, "Escape chose nothing");
    assert!(!harness.open());
    assert_eq!(harness.focused(), Some(harness.combo));
}

#[test]
fn escape_from_a_list_opened_by_a_press_gives_the_focus_to_the_combo_box() {
    let mut harness = ListHarness::new(true, None);
    harness.press(harness.combo.accesskit_id(), accesskit::Action::Click);
    assert!(harness.open());
    harness.key(Key::Escape);
    assert!(!harness.open());
    assert_eq!(harness.focused(), Some(harness.combo));
}

#[test]
fn a_pointers_choice_is_left_as_egui_leaves_it() {
    let mut focused = Vec::new();
    for by_the_rule in [false, true] {
        let mut harness = ListHarness::new(by_the_rule, None);
        let combo = harness.centre_of_combo();
        harness.click_at(combo);
        assert!(harness.open(), "by the rule: {by_the_rule}");
        // The list is placed by its size, which egui knows from the frame after it first opens.
        harness.run(vec![]);
        let item = harness.centre_of("Second");
        harness.click_at(item);
        assert_eq!(harness.chosen, 1, "by the rule: {by_the_rule}");
        assert!(!harness.open(), "by the rule: {by_the_rule}");
        focused.push(harness.focused());
    }
    assert_eq!(focused[1], focused[0], "the rule moved a pointer's focus");
}

#[test]
fn a_choice_in_a_list_inside_a_window_closes_the_list_and_not_the_window() {
    let mut harness = ListHarness::new(true, Some(true));
    harness.press(harness.combo.accesskit_id(), accesskit::Action::Click);
    assert!(harness.open());
    // egui measures a new list for one frame before its items are there to be pressed.
    harness.run(vec![]);
    harness.press(harness.node("Third").0, accesskit::Action::Click);
    assert_eq!(harness.chosen, 2);
    assert!(!harness.open(), "the list stayed open after the choice");
    assert_eq!(
        harness.window_open,
        Some(true),
        "the choice closed the window"
    );
    assert_eq!(harness.focused(), Some(harness.combo));
}
