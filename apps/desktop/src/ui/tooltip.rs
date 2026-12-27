//! Hover descriptions for enabled and disabled controls.

use eframe::egui;

/// Attaches descriptive hover text in both enabled and disabled states.
pub(crate) fn attach_tooltip(response: egui::Response, tooltip: &str) -> egui::Response {
    if !response.contains_pointer()
        && !response.is_tooltip_open()
        && !response.ctx.has_accesskit_node(response.id)
    {
        return response;
    }
    response
        .on_hover_text(tooltip)
        .on_disabled_hover_text(tooltip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect, Vec2};

    #[test]
    fn accesskit_preserves_tooltip_description_without_pointer_hover() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();

        let mut enabled_id = None;
        let mut disabled_id = None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 200.0))),
                events: vec![egui::Event::PointerMoved(Pos2::new(300.0, 180.0))],
                ..Default::default()
            },
            |ui| {
                let enabled = attach_tooltip(ui.button("Save"), "Save document");
                enabled_id = Some(enabled.id);
                let disabled = ui.add_enabled(false, egui::Button::new("Reset"));
                let disabled = attach_tooltip(disabled, "Reset defaults");
                disabled_id = Some(disabled.id);
            },
        );
        output.textures_delta.clear();

        let update = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit update");
        let enabled_node = update
            .nodes
            .iter()
            .find_map(|(id, node)| (*id == enabled_id.unwrap().accesskit_id()).then_some(node))
            .expect("enabled button node");
        assert_eq!(enabled_node.description(), Some("Save document"));

        let disabled_node = update
            .nodes
            .iter()
            .find_map(|(id, node)| (*id == disabled_id.unwrap().accesskit_id()).then_some(node))
            .expect("disabled button node");
        assert_eq!(disabled_node.description(), Some("Reset defaults"));
    }
}
