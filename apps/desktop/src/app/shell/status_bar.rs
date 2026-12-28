//! Navigation, session status and warnings.

use crate::app::AppTab;
use crate::settings::DocumentTarget;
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
                if self.office.bridge_ready {
                    ui.painter().circle_filled(center, 4.0, dot_color);
                } else {
                    ui.painter()
                        .circle_stroke(center, 3.5, Stroke::new(1.5, dot_color));
                }
            }
            dot_response
                .on_hover_text(self.office.bridge_status.localized(self.persisted.language));
            if !self.office.bridge_ready
                && ui::buttons::compact_button(ui, self.tr(TextKey::CommonRetry)).clicked()
            {
                runtime::start_bridge(self.tx.clone());
                self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
            }
            if !self.office.queue.is_empty()
                && ui::buttons::compact_button(
                    ui,
                    &self.tr_fmt(
                        TextKey::ShellNextSession,
                        &[("count", &self.office.queue.len().to_string())],
                    ),
                )
                .clicked()
            {
                self.office.pending = Some(Intent::Next);
                self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
            }
            let target_warning = if self.navigation.tab == AppTab::Editor {
                let cache_hit = self.document.warning_cache.as_ref().is_some_and(
                    |(cached_key, cached_gen, cached_target, _)| {
                        *cached_key == self.canvas_render.render_key
                            && *cached_gen == self.source.latex_generation
                            && *cached_target == self.target()
                    },
                );
                if !cache_hit {
                    let math = self.document.editor.math();
                    let computed = if self.target() == DocumentTarget::Mathtype {
                        eqntide::check_mathtype_unsupported(&math)
                            .or_else(|| {
                                eqntide::check_mathtype_unsupported_latex(&self.source.latex)
                            })
                            .map(|unsupported| unsupported.to_string())
                    } else {
                        eqntide::check_omml_unsupported(&math)
                            .or_else(|| eqntide::check_omml_unsupported_latex(&self.source.latex))
                            .map(|unsupported| unsupported.to_string())
                    };
                    self.document.warning_cache = Some((
                        self.canvas_render.render_key,
                        self.source.latex_generation,
                        self.target(),
                        computed,
                    ));
                }
                self.document
                    .warning_cache
                    .as_ref()
                    .and_then(|(_, _, _, cached_msg)| cached_msg.clone())
            } else {
                None
            };
            let active_latex_error = if self.navigation.tab == AppTab::Editor {
                self.source_pin_error().or(self
                    .canvas_input
                    .command_error
                    .as_deref()
                    .filter(|_| self.canvas_input.command_input.is_some())
                    .or(self.source.latex_error.as_deref()))
            } else {
                None
            };
            if let Some(latex_error) = active_latex_error {
                let error = self.tr_fmt(TextKey::ShellLatexError, &[("latex_error", latex_error)]);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&error).color(ui.visuals().error_fg_color),
                    )
                    .truncate(),
                )
                .on_hover_text(error);
            } else if self.navigation.tab == AppTab::Editor && self.source.draft_dirty {
                ui.label(self.tr(TextKey::ShellUpdating));
            } else if self.background.background_importing {
                ui.label(self.tr(TextKey::ShellImportingBackground));
            } else if let Some(unsupported) = target_warning {
                let key = if self.target() == DocumentTarget::Mathtype {
                    TextKey::ShellWarningMathtype
                } else if eqntide::check_mathtype_unsupported(&self.document.editor.math())
                    .or_else(|| eqntide::check_mathtype_unsupported_latex(&self.source.latex))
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
            } else if let Some(summary) = (self.navigation.tab == AppTab::Batch)
                .then(|| self.batch.batch_run.summary(self.persisted.language))
                .flatten()
            {
                ui.add(egui::Label::new(&summary).truncate())
                    .on_hover_text(summary);
            } else if !self.status.is_empty() {
                let status = self.status_text();
                ui.add(egui::Label::new(&status).truncate())
                    .on_hover_text(status);
            }
        });
    }

    /// Renders sidebar and secondary-view navigation at the start of the status row.
    fn draw_status_navigation(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(
            !self.office.busy
                && self.office.pending.is_none()
                && self.matrix_dialog.is_none()
                && self.shortcut_ui.shortcut_conflict.is_none()
                && self.batch.batch_details.is_none(),
            |ui| {
                let (icon, label) = if self.navigation.tab != AppTab::Editor {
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
                    &mut self.palette.ui_icons,
                    icon,
                    label,
                    false,
                )
                .clicked()
                {
                    if self.navigation.tab != AppTab::Editor {
                        self.return_to_editor();
                    } else {
                        self.persisted.sidebar_collapsed = !self.persisted.sidebar_collapsed;
                        self.preferences.settings_dirty = true;
                        self.navigation.pending_focus_restore =
                            Some(self.navigation.active_editor_focus);
                    }
                }
                ui::layout::vertical_separator(ui, self.theme_tokens(ui));
                for (tab, icon, label) in [
                    (
                        AppTab::Batch,
                        "file-type-docx",
                        self.tr(TextKey::ShellBatch),
                    ),
                    (
                        AppTab::Settings,
                        "settings",
                        self.tr(TextKey::ShellSettings),
                    ),
                    (AppTab::About, "info-circle", self.tr(TextKey::ShellAbout)),
                ] {
                    let button = ui::buttons::navigation_icon_button(
                        ui,
                        self.theme_tokens(ui),
                        &mut self.palette.ui_icons,
                        icon,
                        label,
                        self.navigation.tab == tab,
                    );
                    if tab == AppTab::Settings {
                        crate::perf::diagnostics::scroll_sample("settings-button", || {
                            serde_json::json!([button.rect.center().x, button.rect.center().y])
                        });
                    }
                    if button.clicked() {
                        self.navigation.tab = tab;
                    }
                }
            },
        );
    }
}
