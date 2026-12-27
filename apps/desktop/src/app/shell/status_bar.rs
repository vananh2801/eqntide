//! Navigation, session status and warnings.

use crate::{
    app::{App, Intent},
    i18n::TextKey,
    runtime, theme, ui,
};
use eframe::egui::{self, Stroke, Vec2};

impl App {
    /// Renders bottom navigation, bridge state, queued sessions, errors, and warnings.
    pub(in crate::app) fn draw_status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
            self.draw_status_navigation(ui);
            ui::layout::vertical_separator(ui, self.theme_tokens(ui));
            ui.add_space(theme::SPACE_XS);
            let dot_color = self.theme_tokens(ui).accent;
            let (dot_rect, dot_response) =
                ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            if ui.is_rect_visible(dot_rect) {
                let center = dot_rect.center();
                if self.bridge_ready {
                    ui.painter().circle_filled(center, 4.0, dot_color);
                } else {
                    ui.painter()
                        .circle_stroke(center, 3.5, Stroke::new(1.5, dot_color));
                }
            }
            self.refresh_bridge_status_language();
            dot_response.on_hover_text(self.localize_status_message(&self.bridge_status));
            if !self.bridge_ready
                && ui::buttons::compact_button(ui, self.tr(TextKey::CommonRetry)).clicked()
            {
                runtime::start_bridge(self.tx.clone());
                self.pending_focus_restore = Some(self.active_editor_focus);
            }
            if !self.queue.is_empty()
                && ui::buttons::compact_button(
                    ui,
                    &self.tr_fmt(
                        TextKey::ShellNextSession,
                        &[("count", &self.queue.len().to_string())],
                    ),
                )
                .clicked()
            {
                self.pending = Some(Intent::Next);
                self.pending_focus_restore = Some(self.active_editor_focus);
            }
            let target_warning = if self.tab == 0 {
                let cache_hit = self.warning_cache.as_ref().is_some_and(
                    |(cached_key, cached_gen, cached_target, _)| {
                        *cached_key == self.render_key
                            && *cached_gen == self.latex_generation
                            && *cached_target == self.target
                    },
                );
                if !cache_hit {
                    let math = self.editor.math();
                    let computed = if self.target == "mathtype" {
                        eqntide::check_mathtype_unsupported(&math)
                            .or_else(|| eqntide::check_mathtype_unsupported_latex(&self.latex))
                            .map(|unsupported| unsupported.to_string())
                    } else {
                        eqntide::check_omml_unsupported(&math)
                            .or_else(|| eqntide::check_omml_unsupported_latex(&self.latex))
                            .map(|unsupported| unsupported.to_string())
                    };
                    self.warning_cache = Some((
                        self.render_key,
                        self.latex_generation,
                        self.target.clone(),
                        computed,
                    ));
                }
                self.warning_cache
                    .as_ref()
                    .and_then(|(_, _, _, cached_msg)| cached_msg.clone())
            } else {
                None
            };
            let active_latex_error = if self.tab == 0 {
                self.source_pin_error().or(self
                    .command_error
                    .as_deref()
                    .filter(|_| self.command_input.is_some())
                    .or(self.latex_error.as_deref()))
            } else {
                None
            };
            if let Some(latex_error) = active_latex_error {
                let error = self.tr_fmt(
                    TextKey::ShellLatexError,
                    &[("latex_error", &self.localize_status_message(latex_error))],
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&error).color(ui.visuals().error_fg_color),
                    )
                    .truncate(),
                )
                .on_hover_text(error);
            } else if self.tab == 0 && self.draft_dirty {
                ui.label(self.tr(TextKey::ShellUpdating));
            } else if self.background_importing {
                ui.label(self.tr(TextKey::ShellImportingBackground));
            } else if let Some(unsupported) = target_warning {
                let key = if self.target == "mathtype" {
                    TextKey::ShellWarningMathtype
                } else if eqntide::check_mathtype_unsupported(&self.editor.math())
                    .or_else(|| eqntide::check_mathtype_unsupported_latex(&self.latex))
                    .is_some()
                {
                    TextKey::ShellWarningBoth
                } else {
                    TextKey::ShellWarningOmml
                };
                let warning = self.tr_fmt(key, &[("unsupported", &unsupported)]);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&warning).color(ui.visuals().error_fg_color),
                    )
                    .truncate(),
                )
                .on_hover_text(warning);
            } else if let Some(summary) =
                (self.tab == 1).then(|| self.batch_run.summary()).flatten()
            {
                ui.add(egui::Label::new(&summary).truncate())
                    .on_hover_text(summary);
            } else if !self.status.is_empty() {
                let status = self.localize_status_message(&self.status);
                ui.add(egui::Label::new(&status).truncate())
                    .on_hover_text(status);
            }
        });
    }

    /// Renders sidebar and secondary-view navigation at the start of the status row.
    fn draw_status_navigation(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(
            !self.busy
                && self.pending.is_none()
                && self.matrix_dialog.is_none()
                && self.shortcut_conflict.is_none()
                && self.batch_details.is_none(),
            |ui| {
                let (icon, label) = if self.tab != 0 {
                    ("pencil", self.tr(TextKey::ShellBackEditor))
                } else if self.persisted.sidebar_collapsed {
                    (
                        "layout-sidebar-left-expand",
                        self.tr(TextKey::ShellShowSidebar),
                    )
                } else {
                    (
                        "layout-sidebar-left-collapse",
                        self.tr(TextKey::ShellHideSidebar),
                    )
                };
                if ui::buttons::navigation_icon_button(
                    ui,
                    self.theme_tokens(ui),
                    &mut self.ui_icons,
                    icon,
                    label,
                    false,
                )
                .clicked()
                {
                    if self.tab != 0 {
                        self.return_to_editor();
                    } else {
                        self.persisted.sidebar_collapsed = !self.persisted.sidebar_collapsed;
                        self.settings_dirty = true;
                        self.pending_focus_restore = Some(self.active_editor_focus);
                    }
                }
                ui::layout::vertical_separator(ui, self.theme_tokens(ui));
                for (tab, icon, label) in [
                    (1, "file-type-docx", self.tr(TextKey::ShellBatch)),
                    (2, "settings", self.tr(TextKey::ShellSettings)),
                    (3, "info-circle", self.tr(TextKey::ShellAbout)),
                ] {
                    let button = ui::buttons::navigation_icon_button(
                        ui,
                        self.theme_tokens(ui),
                        &mut self.ui_icons,
                        icon,
                        label,
                        self.tab == tab,
                    );
                    if tab == 2 {
                        crate::perf::diagnostics::scroll_sample("settings-button", || {
                            serde_json::json!([button.rect.center().x, button.rect.center().y])
                        });
                    }
                    if button.clicked() {
                        self.tab = tab;
                    }
                }
            },
        );
    }
}
