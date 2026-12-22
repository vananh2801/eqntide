//! Centered modal frames with a consistent content margin.

use eframe::egui;

/// Four-side inner padding (DIP) shared by all centered desktop modals.
pub(crate) const MODAL_INNER_MARGIN: i8 = 20;

/// Builds the backdrop and frame using the supplied outer width.
pub(crate) fn centered_modal(ctx: &egui::Context, id: egui::Id, outer_width: f32) -> egui::Modal {
    egui::Modal::new(id)
        .frame(egui::Frame::popup(&ctx.style_of(ctx.theme())).inner_margin(MODAL_INNER_MARGIN))
        .area(egui::Modal::default_area(id).default_width(outer_width))
}
