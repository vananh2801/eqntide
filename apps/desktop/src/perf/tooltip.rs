//! Guarded tooltips for text descriptions and custom hover content.

use eframe::egui;

/// Attaches descriptive hover text in both enabled and disabled states.
pub(crate) fn attach_tooltip(response: egui::Response, tooltip: &str) -> egui::Response {
    if should_attach_text(&response) {
        response
            .on_hover_text(tooltip)
            .on_disabled_hover_text(tooltip)
    } else {
        response
    }
}

/// Attaches enabled hover text and preserves the widget's accessible description.
pub(crate) fn attach_hover_text(response: egui::Response, tooltip: &str) -> egui::Response {
    attach_hover_text_with(response, || tooltip)
}

/// Attaches lazily computed hover text only when hovered, open, or exposed to AccessKit.
pub(crate) fn attach_hover_text_with<Text: Into<egui::WidgetText>>(
    response: egui::Response,
    tooltip: impl FnOnce() -> Text,
) -> egui::Response {
    if should_attach_text(&response) {
        response.on_hover_text(tooltip())
    } else {
        response
    }
}

/// Attaches custom content to a hovered widget or one with an open tooltip.
pub(crate) fn attach_hover_ui(
    response: egui::Response,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    if response.hovered() || response.is_tooltip_open() {
        response.on_hover_ui(add_contents)
    } else {
        response
    }
}

// Off-pointer widgets can schedule tooltip wakeups while scrolling. Keep accessible descriptions.
fn should_attach_text(response: &egui::Response) -> bool {
    response.contains_pointer()
        || response.is_tooltip_open()
        || response.ctx.has_accesskit_node(response.id)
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

    #[test]
    fn enabled_hover_text_describes_an_off_pointer_widget_for_accesskit() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();

        let mut widget_id = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let response = ui.button("Shortcut");
            assert!(!response.contains_pointer());
            let response = attach_hover_text(response, "Set keyboard shortcut");
            widget_id = Some(response.id.accesskit_id());
        });
        output.textures_delta.clear();

        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit update");
        let node = update
            .nodes
            .iter()
            .find_map(|(id, node)| (Some(*id) == widget_id).then_some(node))
            .expect("shortcut button node");
        assert_eq!(node.description(), Some("Set keyboard shortcut"));
    }

    #[test]
    fn lazy_hover_text_skips_closure_when_off_pointer_without_accesskit() {
        let ctx = egui::Context::default();
        let mut called = false;
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 200.0))),
                events: vec![egui::Event::PointerMoved(Pos2::new(300.0, 180.0))],
                ..Default::default()
            },
            |ui| {
                let response = ui.button("Row");
                assert!(!response.contains_pointer());
                let _ = attach_hover_text_with(response, || {
                    called = true;
                    "Deferred path"
                });
            },
        )
        .textures_delta
        .clear();
        assert!(!called);
    }

    #[test]
    fn custom_hover_ui_opens_for_the_hovered_widget() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx.global_style_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });

        let mut anchor = Pos2::ZERO;
        let mut shown = false;
        for (time, point_at_widget) in [(0.0, false), (1.0, true), (2.0, true)] {
            ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 200.0))),
                    events: vec![egui::Event::PointerMoved(if point_at_widget {
                        anchor
                    } else {
                        Pos2::new(300.0, 180.0)
                    })],
                    ..Default::default()
                },
                |ui| {
                    let response = ui.button("Palette tile");
                    anchor = response.rect.center();
                    assert!(response.ctx.has_accesskit_node(response.id));
                    attach_hover_ui(response, |ui| {
                        shown = true;
                        ui.label("Template");
                    });
                },
            )
            .textures_delta
            .clear();
            if !point_at_widget {
                assert!(!shown);
            }
        }
        assert!(shown);
    }
}
