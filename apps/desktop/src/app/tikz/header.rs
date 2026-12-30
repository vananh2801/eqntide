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
    /// Shows `TikZ code` + `Add CWL`/`Template`, or `Reset` + `Cancel`/`Save` while editing `tikz.tex`.
    pub(super) fn draw_tikz_code_header(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        let enabled = self.tikz_controls_enabled();
        if self.tikz.is_editing_template() {
            let header = ui
                .horizontal(|ui| {
                    ui.set_height(theme::BUTTON_HEIGHT);
                    let can_reset = enabled && self.tikz.can_reset_template();
                    let can_save = enabled && self.tikz.can_save_template();
                    let reset_response = attach_hover_text(
                        ui.add_enabled_ui(can_reset, |ui| {
                            ui::buttons::standard_button(
                                ui,
                                self.tr(TextKey::TikzTemplateResetButton),
                            )
                        })
                        .inner,
                        self.tr(TextKey::TikzTemplateResetTooltip),
                    );
                    self.register_zone_response(ZoneKind::TikzHeader, &reset_response);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
                        let save_response = attach_hover_text(
                            ui.add_enabled_ui(can_save, |ui| {
                                ui::buttons::standard_button(
                                    ui,
                                    self.tr(TextKey::TikzTemplateSaveButton),
                                )
                            })
                            .inner,
                            self.tr(TextKey::TikzTemplateSaveTooltip),
                        );
                        let cancel_response = attach_hover_text(
                            ui.add_enabled_ui(enabled, |ui| {
                                ui::buttons::standard_button(ui, self.tr(TextKey::CommonCancel))
                            })
                            .inner,
                            self.tr(TextKey::TikzTemplateCancelTooltip),
                        );
                        self.register_zone_response(ZoneKind::TikzHeader, &cancel_response);
                        self.register_zone_response(ZoneKind::TikzHeader, &save_response);
                        if reset_response.clicked() {
                            self.reset_tikz_template_draft(ui.ctx());
                        } else if cancel_response.clicked() {
                            self.close_tikz_template_editor(ui.ctx());
                        } else if save_response.clicked() {
                            self.save_tikz_template_draft(ui.ctx());
                        }
                    });
                })
                .response;
            self.register_zone_rect(ZoneKind::TikzHeader, header.rect);
            ui.add_space(theme::SPACE_XS);
            return;
        }
        let header = pane_header(ui, self.tr(TextKey::TikzCode), enabled, |ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
            let template_label = self.tr(TextKey::TikzTemplate);
            let template_response = attach_hover_text(
                ui::buttons::icon_standard_button(
                    ui,
                    &mut self.palette.ui_icons,
                    tokens,
                    "template",
                    template_label,
                ),
                self.tr(TextKey::TikzTemplateTooltip),
            );
            let cwl_label = self.tr(TextKey::TikzAddCwl);
            let cwl_response = attach_hover_text(
                ui::buttons::icon_standard_button(
                    ui,
                    &mut self.palette.ui_icons,
                    tokens,
                    "file-upload",
                    cwl_label,
                ),
                self.tr(TextKey::TikzAddCwlTooltip),
            );
            self.register_zone_response(ZoneKind::TikzHeader, &cwl_response);
            self.register_zone_response(ZoneKind::TikzHeader, &template_response);
            if cwl_response.clicked() {
                self.open_tikz_cwl_manager(ui.ctx());
            }
            if template_response.clicked() {
                self.open_tikz_template_editor(ui.ctx());
            }
        });
        self.register_zone_rect(ZoneKind::TikzHeader, header.rect);
    }

    /// Keeps preview scale, pan, and explicit Preview/Stop action in the right pane header.
    pub(super) fn draw_tikz_preview_header(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
    ) {
        let stale = self.tikz.preview.is_some()
            && self.tikz.error_log.is_none()
            && self.tikz.job.is_none()
            && self.tikz.matching_preview().is_none();
        let interactive = !self.has_blocking_modal() && !self.office.allow_close;
        let zoom_enabled = self.tikz_controls_enabled();
        let title = self.tr(if stale {
            TextKey::TikzPreviewStale
        } else {
            TextKey::TikzPreview
        });
        ui.horizontal(|ui| {
            ui.set_height(theme::BUTTON_HEIGHT);
            ui.label(theme::section_heading_text(title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
                let preview_resp = self.draw_tikz_preview_action(ui, tokens, interactive);
                let before = self.persisted.tikz_zoom;
                let tooltip = self.tr(TextKey::TikzZoomReset);
                let zoom_ctrl = ui
                    .add_enabled_ui(zoom_enabled, |ui| {
                        ui::controls::zoom_control(
                            ui,
                            tokens,
                            "tikz-zoom",
                            TIKZ_ZOOM_RANGE,
                            &mut self.persisted.tikz_zoom,
                            tooltip,
                        )
                    })
                    .inner;
                self.register_zone_numeric(ZoneKind::TikzPreview, &zoom_ctrl);
                self.register_zone_response(ZoneKind::TikzPreview, &preview_resp);
                crate::perf::diagnostics::scroll_sample("tikz-action", || {
                    let center = preview_resp.rect.center();
                    serde_json::json!([center.x, center.y])
                });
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
            });
        });
        ui.add_space(theme::SPACE_XS);
    }

    /// Prevents control changes while a dialog or save owns the workspace.
    pub(super) fn tikz_controls_enabled(&self) -> bool {
        !self.has_blocking_modal() && !self.office.allow_close && !self.is_tikz_saving()
    }

    fn draw_tikz_preview_action(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        interactive: bool,
    ) -> egui::Response {
        let preview_tooltip = self.tr(TextKey::TikzPreviewTooltip);
        if let Some(job) = &self.tikz.job {
            let is_stopping = job.is_stopping();
            let stop_response = attach_hover_text(
                ui.add_enabled_ui(
                    !is_stopping && (interactive || self.is_tikz_saving()),
                    |ui| {
                        ui::buttons::standard_button(
                            ui,
                            self.tr(if is_stopping {
                                TextKey::TikzStopping
                            } else {
                                TextKey::TikzStop
                            }),
                        )
                    },
                )
                .inner,
                self.tr(TextKey::TikzStopTooltip),
            );
            if stop_response.clicked() {
                job.cancel();
            }
            stop_response
        } else {
            let label = self.tr(TextKey::TikzPreview);
            let preview_response = attach_hover_text(
                ui.add_enabled_ui(
                    interactive && !self.tikz.source.code.trim().is_empty(),
                    |ui| {
                        ui::buttons::icon_standard_button(
                            ui,
                            &mut self.palette.ui_icons,
                            tokens,
                            "eye",
                            label,
                        )
                    },
                )
                .inner,
                preview_tooltip,
            );
            if preview_response.clicked() {
                self.tikz.preview_clicked = true;
            }
            preview_response
        }
    }
}

fn pane_header(
    ui: &mut egui::Ui,
    title: &str,
    enabled: bool,
    controls: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let response = ui
        .horizontal(|ui| {
            ui.set_height(theme::BUTTON_HEIGHT);
            ui.label(theme::section_heading_text(title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(enabled, controls);
            });
        })
        .response;
    ui.add_space(theme::SPACE_XS);
    response
}
