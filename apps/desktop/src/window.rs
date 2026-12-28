//! Native window defaults and redraw behavior shared by the editor and dialogs.

use eframe::egui;

/// Creates a branded viewport that callers can configure for their window role.
pub(crate) fn viewport(title: &str, size: impl Into<egui::Vec2>) -> egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("eqntide")
        .with_title(title)
        .with_inner_size(size);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/brand/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    viewport
}

/// Decides whether a hidden or minimized window needs a frame without a redraw event.
pub(crate) fn should_render_directly(
    shown: bool,
    visible: Option<bool>,
    minimized: Option<bool>,
) -> bool {
    // Windows may withhold WM_PAINT until the window is shown or restored.
    !shown || visible == Some(false) || minimized == Some(true)
}
