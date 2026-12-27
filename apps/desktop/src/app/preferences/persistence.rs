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
        self.language = settings.language;
        self.warning_cache = None;
        self.zoom = settings.zoom;
        self.font_pt = settings.font_pt;
        self.saved_font = settings.font_pt;
        self.latex_font_pt = settings.latex_font_pt;
        self.target = settings.target.clone();
        self.saved_mode = settings.target.clone();
        self.category = settings.category.clone();
        self.batch_target = settings.batch_target;
        self.batch_font_pt = settings.batch_font_pt;
        self.batch_fixed_font_pt = settings.batch_font_pt.unwrap_or(settings::DEFAULT_FONT_PT);
        self.batch_overwrite = settings.batch_overwrite;
        self.background_mode = settings.background_mode;
        self.background_image = settings.background_image.clone();
        self.background_opacity = settings.background_opacity;
        self.canvas_opacity = settings.canvas_opacity;
        self.background_accent_enabled = settings.background_accent_enabled;
        self.background_accent = settings.background_accent;
        self.background_texture = None;
        self.software_bg = None;
        self.background_load_pending = self.background_image.is_some();
        self.background_error = None;
        self.startup_focus = settings.startup_focus;
        self.icon_style = settings.icon_style;
        self.symbol_notation = settings.symbol_notation;
        self.ui_icons.set_sidebar_style(self.icon_style);
        self.render_key += 1;
        self.pins.clear_previews();
        self.palette_atlas = None;
        self.previous_palette_atlas = None;
        self.caret_underline = settings.caret_underline;
        self.active_editor_focus = settings.startup_focus;
        self.pending_focus_restore = Some(settings.startup_focus);
        self.shortcuts = crate::shortcuts::ShortcutMap::from_overrides(&settings.palette_shortcuts);
        self.shortcut_capture = None;
        self.shortcut_capture_error = None;
        self.shortcut_conflict = None;
        self.persisted = settings;
        self.settings_dirty = false;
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
        let result = match &self.ui_language_sync_target {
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
        if self.settings_dirty {
            return;
        }
        let Some(path) = self.settings_path.as_ref() else {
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
            self.settings_dirty = true;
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
        if !self.settings_dirty {
            return;
        }
        self.settings_dirty = false;
        self.sync_ui_language();
        let Some(path) = self.settings_path.as_deref() else {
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
        self.persisted.icon_style = self.icon_style;
        self.settings_dirty = true;
        self.ui_icons.set_sidebar_style(self.icon_style);
        self.palette_atlas = None;
        self.previous_palette_atlas = None;
    }

    /// Refreshes equation, pin and palette previews for the new notation.
    pub(super) fn apply_symbol_notation(&mut self) {
        self.persisted.symbol_notation = self.symbol_notation;
        self.settings_dirty = true;
        self.render_key += 1;
        self.pins.clear_previews();
        self.palette_atlas = None;
        self.previous_palette_atlas = None;
    }

    /// Updates translated window state and invalidates cached warnings.
    pub(super) fn apply_language(&mut self, ctx: &egui::Context, lang: crate::i18n::Language) {
        self.language = lang;
        self.persisted.language = lang;
        self.settings_dirty = true;
        self.warning_cache = None;
        self.sync_window_title(ctx);
    }

    /// Applies the chosen theme to egui and the native window.
    pub(super) fn apply_theme(&mut self, ctx: &egui::Context, choice: egui::Theme) {
        ctx.set_theme(choice);
        self.persisted.theme = ThemeMode::from_egui_theme(choice);
        sync_window_theme(ctx, self.persisted.theme);
        self.settings_dirty = true;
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
