//! Apply and flush user preferences and synchronize the add-in language.

use crate::{
    app::App,
    i18n::TextKey,
    settings::{self, Settings, ThemeMode},
};
use eframe::egui;

impl App {
    /// Applies sanitized settings to in-memory app state and updates theme/accent styles when `egui_ctx` is provided.
    pub(in crate::app) fn apply_settings(
        &mut self,
        settings: Settings,
        egui_ctx: Option<&egui::Context>,
    ) {
        let settings = settings.sanitized();
        self.office.output_overrides = Default::default();
        self.document.warning_cache = None;
        self.document.saved_font = settings.font_pt;
        self.document.saved_mode = settings.target;
        self.batch.batch_fixed_font_pt = settings::DEFAULT_FONT_PT;
        self.background.background_texture = None;
        self.background.software_bg = None;
        self.background.background_load_pending = settings.background_image.is_some();
        self.background.background_error = None;
        self.palette.ui_icons.set_sidebar_style(settings.icon_style);
        self.canvas_render.render_key += 1;
        self.pins.clear_previews();
        self.palette.palette_atlas = None;
        self.palette.previous_palette_atlas = None;
        self.navigation.active_editor_focus = settings.startup_focus;
        self.navigation.pending_focus_restore = Some(settings.startup_focus);
        self.shortcut_ui.shortcuts =
            crate::shortcuts::ShortcutMap::from_overrides(&settings.palette_shortcuts);
        self.shortcut_ui.shortcut_capture = None;
        self.shortcut_ui.shortcut_capture_error = None;
        self.shortcut_ui.shortcut_conflict = None;
        self.persisted = settings;
        self.preferences.settings_dirty = false;
        self.sync_error_report_dir();
        self.sync_ui_language();
        if let Some(ctx) = egui_ctx {
            self.sync_window_title(ctx);
            ctx.set_theme(self.persisted.theme.to_egui());
            sync_window_theme(ctx, self.persisted.theme);
            self.sync_accent_style(ctx);
        }
    }

    /// Synchronizes the active language only when an explicit target is configured.
    pub(in crate::app) fn sync_ui_language(&self) {
        let language_code = self.persisted.language.code();
        let result = match &self.preferences.ui_language_sync_target {
            None => return,
            Some(crate::app::UiLanguageSyncTarget::User) => {
                eqntide_bridge::sync_ui_language(language_code)
            }
            #[cfg(test)]
            Some(crate::app::UiLanguageSyncTarget::Directory(data_dir)) => {
                eqntide_bridge::sync_ui_language_in(data_dir, language_code)
            }
        };
        if let Err(error) = result {
            eprintln!("Could not synchronize UI language: {error}");
        }
    }

    /// Queues wheel changes immediately while preserving other pending preference edits.
    pub(in crate::app) fn save_wheel_zoom(&mut self) {
        if self.preferences.settings_dirty {
            return;
        }
        let Some(path) = self.preferences.settings_path.as_ref() else {
            return;
        };
        if self.zoom_writer.is_none() {
            self.zoom_writer = super::ZoomWriter::start(path.clone(), self.tx.clone()).ok();
        }
        if !self
            .zoom_writer
            .as_ref()
            .is_some_and(|writer| writer.submit(&self.persisted))
        {
            self.preferences.settings_dirty = true;
            self.flush_settings();
        }
    }

    /// Waits for prior wheel saves before an explicit write or shutdown.
    pub(in crate::app) fn finish_zoom_saves(&mut self) {
        self.zoom_writer.take();
    }

    /// Persists dirty settings atomically to `settings_path` if configured.
    pub(in crate::app) fn flush_settings(&mut self) {
        self.finish_zoom_saves();
        if !self.preferences.settings_dirty {
            return;
        }
        self.preferences.settings_dirty = false;
        self.sync_ui_language();
        let Some(path) = self.preferences.settings_path.as_deref() else {
            return;
        };
        crate::perf::diagnostics::count("preference-flush");
        let to_save = self.persisted.clone().sanitized();
        if let Err(err) = to_save.save_to_path(path) {
            self.report_settings_error(path, &err);
        }
    }

    /// Uses the same localized diagnostic for both save paths.
    pub(in crate::app) fn report_settings_error(
        &self,
        path: &std::path::Path,
        error: &std::io::Error,
    ) {
        eprintln!(
            "{}",
            self.tr_fmt(
                TextKey::SettingsSaveError,
                &[
                    ("path", &path.display().to_string()),
                    ("err", &error.to_string())
                ]
            )
        );
    }

    /// Updates sidebar icons and invalidates cached palette textures.
    pub(super) fn apply_icon_style(&mut self) {
        self.preferences.settings_dirty = true;
        self.palette
            .ui_icons
            .set_sidebar_style(self.persisted.icon_style);
        self.palette.palette_atlas = None;
        self.palette.previous_palette_atlas = None;
    }

    /// Refreshes equation, pin and palette previews for the new notation.
    pub(super) fn apply_symbol_notation(&mut self) {
        self.preferences.settings_dirty = true;
        self.canvas_render.render_key += 1;
        self.pins.clear_previews();
        self.palette.palette_atlas = None;
        self.palette.previous_palette_atlas = None;
    }

    /// Updates translated window state and invalidates cached warnings.
    pub(super) fn apply_language(&mut self, ctx: &egui::Context, lang: crate::i18n::Language) {
        self.persisted.language = lang;
        self.preferences.settings_dirty = true;
        self.document.warning_cache = None;
        self.sync_window_title(ctx);
    }

    /// Applies the chosen theme to egui and the native window.
    pub(super) fn apply_theme(&mut self, ctx: &egui::Context, choice: egui::Theme) {
        ctx.set_theme(choice);
        self.persisted.theme = ThemeMode::from_egui_theme(choice);
        sync_window_theme(ctx, self.persisted.theme);
        self.preferences.settings_dirty = true;
    }
}

/// Synchronizes the native theme after a preference change.
fn sync_window_theme(ctx: &egui::Context, theme_mode: ThemeMode) {
    // Emit SetTheme explicitly on startup and Settings switches so idle frames emit nothing.
    ctx.options_mut(|options| options.sync_window_theme = false);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(
        theme_mode.to_system_theme(),
    ));
}
