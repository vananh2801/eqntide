//! Hover descriptions for enabled and disabled controls.

use eframe::egui;

/// Attaches descriptive hover text in both enabled and disabled states.
pub(crate) fn attach_tooltip(response: egui::Response, tooltip: &str) -> egui::Response {
    response
        .on_hover_text(tooltip)
        .on_disabled_hover_text(tooltip)
}
