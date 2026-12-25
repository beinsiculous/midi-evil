//! The Performance page: the controllers' positions and the routes from them.

use super::*;

enum PerformanceRouteEdit {
    Add,
    Remove(usize),
    SetSource(usize, PerformanceSource),
    SetDestination(usize, PerformanceDestination),
    SetDepth(usize, f32),
}

pub(super) fn show_performance_patchbay(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    show_controllers(ui, patch, commands);
    ui.separator();
    let routes_snapshot = patch.effective_performance_routes().into_owned();
    let count = routes_snapshot.len();
    let available_destinations = PerformanceDestination::all_for_patch(patch);
    let mut pending_edit = None;
    ui.horizontal_wrapped(|ui| {
        ui.heading(format!("Routes ({count} / {PERFORMANCE_ROUTE_LIMIT})"));
        let refused = (count >= PERFORMANCE_ROUTE_LIMIT).then_some(Unavailable::AllRoutesInUse);
        let (button, pressed) = controls::command(
            ui,
            "add-route",
            refused,
            egui::Button::new(speech::ADD_ROUTE),
            speech::ADD_ROUTE,
        );
        commands.arrive(Stop::AddRoute, &button);
        if pressed {
            pending_edit = Some(PerformanceRouteEdit::Add);
        }
    });
    ui.label(
        egui::RichText::new("Topology edits affect subsequent notes.")
            .small()
            .color(theme::MUTED),
    );
    for (index, route) in routes_snapshot.iter().enumerate() {
        let edit = controls::owner(ui, ("route", index), |ui| {
            show_route(ui, patch, index, route, &available_destinations, commands)
        });
        pending_edit = pending_edit.or(edit);
    }
    if let Some(edit) = pending_edit {
        carry_out(patch, edit, commands);
    }
}

fn show_controllers(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    ui.heading("Controller positions (50 % = neutral center)");
    ui.label(
        egui::RichText::new(
            "Controller offsets apply non-destructively at runtime without overwriting base parameters.",
        )
        .small()
        .color(theme::MUTED),
    );
    let base_values = patch.effective_performance_values();
    let mut edited_values = base_values;
    ui.horizontal_wrapped(|ui| {
        for source in PerformanceSource::ALL {
            let slot = source.index();
            let name = speech::controller(source);
            ui.add(
                Knob::new(
                    &mut edited_values[slot],
                    0.0..=1.0,
                    ("perf-axis", slot),
                    name,
                    name,
                )
                .unit(Unit::Percent)
                .step(0.02),
            );
        }
        let (_, pressed) = controls::command(
            ui,
            "center-controllers",
            None,
            egui::Button::new(speech::CENTER_CONTROLLERS),
            speech::CENTER_CONTROLLERS,
        );
        if pressed {
            edited_values = CENTERED_PERFORMANCE_VALUES;
            commands.say(speech::CONTROLLERS_CENTERED);
        }
    });
    if edited_values != base_values {
        patch.performance_mut_or_insert_legacy().values = edited_values;
    }
}

fn show_route(
    ui: &mut Ui,
    patch: &Patch,
    index: usize,
    route: &PerformanceRoute,
    destinations: &[PerformanceDestination],
    commands: &mut Commands,
) -> Option<PerformanceRouteEdit> {
    let owner = Owner::Route(index);
    let name = |control: &str| control_name(owner, control);
    let mut next_source = route.source;
    let mut next_destination = route.destination;
    let mut next_depth = route.depth;
    let (min_depth, max_depth) = route.destination.depth_bounds();
    let offset =
        (patch.effective_performance_values()[route.source.index()] * 2.0 - 1.0) * route.depth;
    let inactive_reason = route.destination.inactive_reason(patch);
    let mut removed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{}", index + 1));
        let source = ComboBox::from_id_salt(("performance-source", index))
            .selected_text(speech::controller(route.source))
            .show_list(ui, &name("source"), &name("sources"), |ui| {
                for source in PerformanceSource::ALL {
                    ui.list_value(&mut next_source, source, speech::controller(source));
                }
            });
        commands.arrive(Stop::RouteSource(index), &source.response);
        let destination = ComboBox::from_id_salt(("performance-destination", index))
            .selected_text(speech::route_destination(route.destination))
            .show_list(ui, &name("destination"), &name("destinations"), |ui| {
                for &destination in destinations {
                    let words = speech::route_destination(destination);
                    let label = match destination.inactive_reason(patch) {
                        Some(reason) => speech::inactive(&words, reason),
                        None => words,
                    };
                    ui.list_value(&mut next_destination, destination, label);
                }
            });
        if let Some(reason) = inactive_reason
            && controls::why_unavailable(ui.ctx()).is_none()
        {
            ui.ctx()
                .accesskit_node_builder(destination.response.id, |node| {
                    node.set_description(speech::inactive_help(reason));
                });
        }
        let step = f64::from(((max_depth - min_depth) * 0.005).max(0.01));
        ui.add(
            Rail::new(
                &mut next_depth,
                min_depth..=max_depth,
                "depth",
                "DEPTH",
                &name("depth"),
                260.0,
            )
            .unit(speech::route_depth_unit(route.destination))
            .step((step * 1_000.0).round() / 1_000.0),
        );
        match inactive_reason {
            Some(reason) => {
                ui.label(
                    egui::RichText::new(speech::inactive_help(reason))
                        .small()
                        .color(theme::MUTED),
                );
            }
            None => {
                ui.monospace(route.destination.format_offset(offset));
            }
        }
        let remove = speech::remove(owner);
        let (button, pressed) =
            controls::command(ui, "remove", None, egui::Button::new("Remove"), &remove);
        commands.arrive(Stop::RemoveRoute(index), &button);
        removed = pressed;
    });
    if removed {
        Some(PerformanceRouteEdit::Remove(index))
    } else if next_source != route.source {
        Some(PerformanceRouteEdit::SetSource(index, next_source))
    } else if next_destination != route.destination {
        Some(PerformanceRouteEdit::SetDestination(
            index,
            next_destination,
        ))
    } else {
        ((next_depth - route.depth).abs() > 1e-6)
            .then_some(PerformanceRouteEdit::SetDepth(index, next_depth))
    }
}

fn carry_out(patch: &mut Patch, edit: PerformanceRouteEdit, commands: &mut Commands) {
    let patchbay = patch.performance_mut_or_insert_legacy();
    match edit {
        PerformanceRouteEdit::Add => {
            let index = patchbay.routes.len();
            if index < PERFORMANCE_ROUTE_LIMIT {
                let destination = PerformanceDestination::FilterCutoff;
                patchbay.routes.push(PerformanceRoute {
                    source: PerformanceSource::Knob,
                    destination,
                    depth: destination.default_depth(),
                });
                commands.say(speech::added(Owner::Route(index), index + 1));
                commands.go(Stop::RouteSource(index));
            }
        }
        PerformanceRouteEdit::Remove(index) => {
            if index < patchbay.routes.len() {
                patchbay.routes.remove(index);
                let left = patchbay.routes.len();
                commands.say(speech::removed(Owner::Route(index), left));
                commands.go_on_removing(index, left, Stop::RemoveRoute, Stop::AddRoute);
            }
        }
        PerformanceRouteEdit::SetSource(index, source) => {
            if let Some(route) = patchbay.routes.get_mut(index) {
                route.source = source;
            }
        }
        PerformanceRouteEdit::SetDestination(index, destination) => {
            if let Some(route) = patchbay.routes.get_mut(index) {
                route.destination = destination;
                let (min_depth, max_depth) = destination.depth_bounds();
                if !(min_depth..=max_depth).contains(&route.depth) {
                    route.depth = destination.default_depth();
                }
            }
        }
        PerformanceRouteEdit::SetDepth(index, depth) => {
            if let Some(route) = patchbay.routes.get_mut(index) {
                let (min_depth, max_depth) = route.destination.depth_bounds();
                route.depth = depth.clamp(min_depth, max_depth);
            }
        }
    }
}
