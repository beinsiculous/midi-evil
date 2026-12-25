//! Minimal event frames shared by caller tests; dialogs are deliberately unavailable.
use eframe::egui::{
    self, Event, Ui,
    accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId},
};

pub(crate) struct Frames {
    pub context: egui::Context,
    pub output: egui::FullOutput,
}
impl Frames {
    pub fn new() -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        crate::theme::install(&context);
        Self {
            context,
            output: Default::default(),
        }
    }
    pub fn run(&mut self, events: Vec<Event>, mut body: impl FnMut(&mut Ui)) {
        self.output = crate::headless_frame::run(
            &self.context,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440.0, 1800.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                super::begin_frame(ui.ctx(), 1);
                body(ui);
            },
        );
    }
    pub fn node(&self, name: &str) -> NodeId {
        self.output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"))
            .0
    }
    pub fn toggled(&self, name: &str) -> Option<egui::accesskit::Toggled> {
        let id = self.node(name);
        let update = self.output.platform_output.accesskit_update.as_ref()?;
        let (_, node) = update.nodes.iter().find(|(node, _)| *node == id)?;
        node.toggled()
    }
    pub fn click(&self, name: &str) -> Event {
        self.action(name, Action::Click, None)
    }
    pub fn action(&self, name: &str, action: Action, data: Option<ActionData>) -> Event {
        Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: self.node(name),
            data,
        })
    }
}
