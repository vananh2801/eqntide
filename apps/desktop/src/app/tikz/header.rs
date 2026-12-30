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
                    let labels = [
                        TextKey::TikzTemplateResetButton,
                        TextKey::CommonCancel,
                        TextKey::TikzTemplateSaveButton,
                    ];
                    let text_width: f32 = labels
                        .iter()
                        .map(|&key| button_text_width(ui, self.tr(key)))
                        .sum();
                    let available = ui.available_width();
                    let padding = ui.spacing().button_padding.x;
                    ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
                    if available < text_width + 6.0 * padding + 2.0 * theme::SPACE_SM {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                        ui.spacing_mut().button_padding.x =
                            ((available - text_width - 2.0 * theme::SPACE_XS) / 6.0)
                                .floor()
                                .clamp(3.0, padding);
                    }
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
        let template_label = self.tr(TextKey::TikzTemplate);
        let cwl_label = self.tr(TextKey::TikzAddCwl);
        let controls_width = icon_button_width(ui, cwl_label)
            + theme::SPACE_SM
            + icon_button_width(ui, template_label);
        let header = pane_header(
            ui,
            self.tr(TextKey::TikzCode),
            controls_width,
            |ui, overflow| {
                let compact = overflow > 0.0;
                ui.add_enabled_ui(enabled, |ui| {
                    let template_response = attach_hover_text(
                        self.draw_header_button(ui, tokens, "template", template_label, compact),
                        self.tr(TextKey::TikzTemplateTooltip),
                    );
                    let cwl_response = attach_hover_text(
                        self.draw_header_button(ui, tokens, "file-upload", cwl_label, compact),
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
            },
        );
        self.register_zone_rect(ZoneKind::TikzHeader, header.rect);
    }

    /// Keeps preview scale, pan, and explicit Preview/Stop action in the right pane header.
    pub(super) fn draw_tikz_preview_header(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
    ) {
        let zoom_enabled = self.tikz_controls_enabled();
        let title = self.tr(TextKey::TikzPreview);
        let action_label = self.tikz.job.as_ref().map_or(title, |job| {
            self.tr(if job.is_stopping() {
                TextKey::TikzStopping
            } else {
                TextKey::TikzStop
            })
        });
        let action_width = if self.tikz.job.is_some() {
            button_text_width(ui, action_label) + 2.0 * ui.spacing().button_padding.x
        } else {
            icon_button_width(ui, title)
        };
        let controls_width = ui::controls::NUMERIC_CONTROL_WIDTH + theme::SPACE_SM + action_width;
        pane_header(ui, title, controls_width, |ui, overflow| {
            let preview_resp = self.draw_tikz_preview_action(ui, tokens, action_label, overflow);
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
    }

    /// Prevents control changes while a dialog or save owns the workspace.
    pub(super) fn tikz_controls_enabled(&self) -> bool {
        !self.has_blocking_modal() && !self.office.allow_close && !self.is_tikz_saving()
    }

    fn draw_tikz_preview_action(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        label: &str,
        overflow: f32,
    ) -> egui::Response {
        let interactive = !self.has_blocking_modal() && !self.office.allow_close;
        if let Some(job) = &self.tikz.job {
            let stop_response = attach_hover_text(
                ui.add_enabled_ui(
                    !job.is_stopping() && (interactive || self.is_tikz_saving()),
                    |ui| {
                        let padding = ui.spacing().button_padding.x;
                        ui.spacing_mut().button_padding.x =
                            (padding - overflow * 0.5).floor().max(0.0);
                        ui::buttons::standard_button(ui, label)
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
            let stale = self.tikz.preview.is_some()
                && self.tikz.error_log.is_none()
                && self.tikz.job.is_none()
                && self.tikz.matching_preview().is_none();
            let preview_enabled = interactive && !self.tikz.source.code.trim().is_empty();
            let preview_response = attach_hover_text(
                ui.add_enabled_ui(preview_enabled, |ui| {
                    self.draw_header_button(ui, tokens, "eye", label, overflow > 0.0)
                })
                .inner,
                self.tr(if stale {
                    TextKey::TikzPreviewStale
                } else {
                    TextKey::TikzPreviewTooltip
                }),
            );
            if stale {
                let center = egui::pos2(
                    preview_response.rect.right() - 2.0,
                    preview_response.rect.top() + 2.0,
                );
                ui.painter()
                    .circle_filled(center, 5.0, tokens.card_bg.to_opaque());
                ui.painter().circle_filled(
                    center,
                    3.5,
                    if preview_enabled {
                        tokens.accent
                    } else {
                        tokens.disabled_accent()
                    },
                );
            }
            if preview_response.clicked() {
                self.tikz.preview_clicked = true;
            }
            preview_response
        }
    }

    fn draw_header_button(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        icon: &'static str,
        label: &str,
        compact: bool,
    ) -> egui::Response {
        if !compact {
            return ui::buttons::icon_standard_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                icon,
                label,
            );
        }
        let enabled = ui.is_enabled();
        let image = self.palette.ui_icons.image(
            ui.ctx(),
            icon,
            ui::icons::UI_ICON_SIZE,
            tokens.icon_tint(false, enabled),
        );
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding.x = 0.0;
                ui.add(egui::Button::new(image).min_size(Vec2::splat(theme::BUTTON_HEIGHT)))
            })
            .inner;
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        ui::focus::paint_response_focus_ring(
            ui,
            &response,
            theme::CONTROL_CORNER_RADIUS,
            tokens,
            false,
        );
        response
    }
}

fn pane_header(
    ui: &mut egui::Ui,
    title: &str,
    controls_width: f32,
    controls: impl FnOnce(&mut egui::Ui, f32),
) -> egui::Response {
    let available = ui.available_width();
    let heading = egui::FontId::new(theme::SECTION_HEADING_FONT_SIZE, theme::ui_medium_family());
    let title_width = text_width(ui, title, heading);
    let show_title = available >= title_width + theme::SPACE_MD + controls_width;
    let overflow = (controls_width - available).max(0.0);
    let response = ui
        .horizontal(|ui| {
            ui.set_height(theme::BUTTON_HEIGHT);
            ui.spacing_mut().item_spacing.x = theme::SPACE_MD;
            if show_title {
                ui.label(theme::section_heading_text(title));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
                controls(ui, overflow);
            });
        })
        .response;
    ui.add_space(theme::SPACE_XS);
    response
}

fn icon_button_width(ui: &egui::Ui, label: &str) -> f32 {
    button_text_width(ui, label)
        + ui.spacing().button_padding.x * 2.0
        + ui::icons::UI_ICON_SIZE
        + ui.spacing().icon_spacing
}

fn button_text_width(ui: &egui::Ui, label: &str) -> f32 {
    text_width(ui, label, egui::TextStyle::Button.resolve(ui.style()))
}

fn text_width(ui: &egui::Ui, label: &str, font: egui::FontId) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    })
}
