//! Centered modal frames with a consistent content margin.

use eframe::egui;

/// Four-side inner padding (DIP) shared by all centered desktop modals.
pub(crate) const MODAL_INNER_MARGIN: i8 = 20;

/// Builds the backdrop and frame using the supplied outer width.
pub(crate) fn centered_modal(ctx: &egui::Context, id: egui::Id, outer_width: f32) -> egui::Modal {
    egui::Modal::new(id)
        .frame(modal_frame(&ctx.style_of(ctx.theme())))
        .area(egui::Modal::default_area(id).default_width(outer_width))
}

/// Borderless panel-surface frame so neutral control fills separate from the modal.
fn modal_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::popup(style)
        .fill(style.visuals.panel_fill)
        .corner_radius(crate::theme::MODAL_CORNER_RADIUS)
        .stroke(egui::Stroke::NONE)
        .inner_margin(MODAL_INNER_MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeTokens;

    #[test]
    fn modal_frame_is_borderless_panel_surface_in_light_and_dark_modes() {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let tokens = ThemeTokens::for_mode(theme == egui::Theme::Dark);
            let frame = modal_frame(&ctx.style_of(theme));
            assert_eq!(frame.fill, tokens.panel_bg);
            assert_eq!(frame.corner_radius, crate::theme::MODAL_CORNER_RADIUS);
            assert_eq!(frame.stroke, egui::Stroke::NONE);
            assert_eq!(frame.inner_margin, egui::Margin::same(MODAL_INNER_MARGIN));
        }
    }
}
