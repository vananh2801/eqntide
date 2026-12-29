//! Pane titles and controls for the TikZ workspace.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::TextKey,
    perf::tooltip::attach_hover_text,
    settings::TIKZ_ZOOM_RANGE,
    theme, ui,
};
use eframe::egui::{self, Vec2};

impl App {
    /// Shows the template action next to the source title.
    pub(super) fn draw_tikz_code_header(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        pane_header(
            ui,
            self.tr(TextKey::TikzCode),
            self.tikz_controls_enabled(),
            |ui| {
                let label = self.tr(TextKey::TikzTemplate);
                let response = attach_hover_text(
                    ui::buttons::icon_standard_button(
                        ui,
                        &mut self.palette.ui_icons,
                        tokens,
                        "template",
                        label,
                    ),
                    self.tr(TextKey::TikzTemplateTooltip),
                );
                self.register_zone_response(ZoneKind::TikzCode, &response);
                if response.clicked() {
                    self.open_tikz_template_modal();
                }
            },
        );
    }

    /// Keeps preview scale and pan independent of the Office picture width.
    pub(super) fn draw_tikz_preview_header(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
    ) {
        pane_header(
            ui,
            self.tr(TextKey::TikzPreview),
            self.tikz_controls_enabled(),
            |ui| {
                let before = self.persisted.tikz_zoom;
                let tooltip = self.tr(TextKey::TikzZoomReset);
                let zoom_ctrl = ui::controls::zoom_control(
                    ui,
                    tokens,
                    "tikz-zoom",
                    TIKZ_ZOOM_RANGE,
                    &mut self.persisted.tikz_zoom,
                    tooltip,
                );
                self.register_zone_control(
                    ZoneKind::TikzPreview,
                    zoom_ctrl.focus_id,
                    zoom_ctrl.response.enabled(),
                );
                if self.take_zone_scroll_target(zoom_ctrl.focus_id) {
                    zoom_ctrl.response.scroll_to_me(None);
                }
                if zoom_ctrl.response.clicked() {
                    zoom_ctrl.response.surrender_focus();
                    ui::focus::set_numeric_manual_edit_id(ui.ctx(), None);
                    self.persisted.tikz_zoom = 1.0;
                    self.tikz.preview_pan = Vec2::ZERO;
                }
                if self.persisted.tikz_zoom != before {
                    self.save_wheel_zoom();
                    ui.ctx().request_repaint();
                }
            },
        );
    }

    /// Prevents control changes while a dialog or save owns the workspace.
    pub(super) fn tikz_controls_enabled(&self) -> bool {
        !self.has_blocking_modal() && !self.office.allow_close && !self.is_tikz_saving()
    }
}

fn pane_header(
    ui: &mut egui::Ui,
    title: &str,
    enabled: bool,
    controls: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.set_height(theme::BUTTON_HEIGHT);
        ui.label(theme::section_heading_text(title));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(enabled, controls);
        });
    });
    ui.add_space(theme::SPACE_XS);
}
