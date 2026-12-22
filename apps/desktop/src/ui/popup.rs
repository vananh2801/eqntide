//! Foreground popup placement. Callers select anchors and own dismissal and focus.

use eframe::egui;

/// Constrains a popup to the viewport while keeping its feature-specific pivot.
pub(crate) fn anchored_area(id: egui::Id, anchor: egui::Pos2, pivot: egui::Align2) -> egui::Area {
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(anchor)
        .constrain(true)
}
