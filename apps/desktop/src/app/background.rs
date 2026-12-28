//! App background image import, GPU/software texture upload, adaptive accent sync, and scrim painting.

use super::App;
use crate::i18n::TextKey;
use crate::status::StatusMessage;
use crate::{
    settings::{self, BackgroundMode},
    theme::{CanvasPalette, ThemeTokens},
    Event,
};
use eframe::egui::{self, Color32, Rect};
#[cfg(test)]
use std::path::Path;
use std::sync::Arc;

impl App {
    /// Returns `true` when `Image` background mode is selected and a background texture is loaded.
    pub(super) fn is_image_background_active(&self) -> bool {
        self.persisted.background_mode == BackgroundMode::Image
            && self.background.background_texture.is_some()
    }

    /// Returns the active adaptive RGB accent seed, or `None` when using the default Ayu accent.
    pub(super) fn active_accent_seed(&self) -> Option<[u8; 3]> {
        self.persisted
            .active_background_accent(self.is_image_background_active(), None)
    }

    /// Resolves effective [`ThemeTokens`] for the active theme, background opacity, and accent seed.
    pub(super) fn theme_tokens(&self, ui: &egui::Ui) -> ThemeTokens {
        self.theme_tokens_for_mode(ui.visuals().dark_mode)
    }

    /// Resolves the active palette before a modal has a child UI.
    pub(super) fn theme_tokens_for_mode(&self, dark_mode: bool) -> ThemeTokens {
        ThemeTokens::for_mode_with_background_and_accent(
            dark_mode,
            self.is_image_background_active(),
            self.persisted.background_opacity,
            self.active_accent_seed(),
        )
    }

    /// Resolves the [`CanvasPalette`] for the requested mode, active background state, canvas opacity, and accent seed.
    pub(super) fn active_canvas_palette(&self, dark_mode: bool) -> CanvasPalette {
        CanvasPalette::for_mode_with_background_and_accent(
            dark_mode,
            self.is_image_background_active(),
            self.persisted.canvas_opacity,
            self.active_accent_seed(),
        )
    }

    /// Returns the CPU background bitmap and scrim parameters for [`crate::software_painter::SoftwarePainter`].
    pub(crate) fn software_background(
        &self,
        visuals: &egui::Visuals,
    ) -> Option<crate::software_painter::SoftwareBackgroundLayer> {
        if !self.background.native_software_background
            || self.persisted.background_mode != BackgroundMode::Image
        {
            return None;
        }
        let image = self.background.software_bg.as_ref()?;
        Some(crate::software_painter::SoftwareBackgroundLayer {
            image: Arc::clone(image),
            scrim: ThemeTokens::background_scrim(
                visuals.dark_mode,
                self.persisted.background_opacity,
            ),
            base_bg: ThemeTokens::for_mode(visuals.dark_mode).app_bg,
        })
    }

    /// Synchronizes global `egui::Context` accent styling when the effective accent seed changes.
    pub(super) fn sync_accent_style(&mut self, ctx: &egui::Context) {
        let seed = self.active_accent_seed();
        if seed != self.background.applied_accent_seed {
            self.background.applied_accent_seed = seed;
            ThemeTokens::apply_accent_to_style(ctx, seed);
        }
    }

    /// Spawns a background file picker and worker thread to import a custom wallpaper image.
    pub(super) fn spawn_background_picker(&mut self) {
        self.background.background_import_seq =
            self.background.background_import_seq.wrapping_add(1);
        let seq = self.background.background_import_seq;
        let tx = self.tx.clone();
        let settings_path = self.preferences.settings_path.clone();
        let images_filter = self.tr(TextKey::SettingsBackgroundImagesFilter);
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(images_filter, &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                let _ = tx.send(Event::BackgroundImportStarted(seq));
                let result = settings::prepare_background_import(&path, settings_path.as_deref());
                let _ = tx.send(Event::BackgroundImported(seq, result));
            }
        });
    }

    /// Uploads a decoded background image to the GPU texture handle and software backdrop cache.
    pub(super) fn upload_background_image(&mut self, ctx: &egui::Context, image: egui::ColorImage) {
        if self.background.native_software_background {
            self.background.software_bg_seq = self.background.software_bg_seq.wrapping_add(1);
            self.background.software_bg = Some(Arc::new(
                crate::software_painter::SoftwareBackgroundImage::from_color_image(
                    self.background.software_bg_seq,
                    &image,
                ),
            ));
        }
        if let Some(texture) = &mut self.background.background_texture {
            texture.set(image, egui::TextureOptions::LINEAR);
        } else {
            self.background.background_texture =
                Some(ctx.load_texture("app-background", image, egui::TextureOptions::LINEAR));
        }
    }

    /// Loads any deferred startup background image from disk and backfills missing accent seeds.
    pub(super) fn ensure_background_texture(&mut self, ctx: &egui::Context) {
        if !self.background.background_load_pending {
            return;
        }
        self.background.background_load_pending = false;
        let (Some(settings_path), Some(filename)) = (
            self.preferences.settings_path.as_deref(),
            self.persisted.background_image.as_deref(),
        ) else {
            return;
        };
        match settings::load_managed_background(settings_path, filename) {
            Ok(loaded) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [loaded.width as usize, loaded.height as usize],
                    &loaded.rgba,
                );
                self.upload_background_image(ctx, image);
                if self.persisted.background_accent.is_none() && loaded.accent.is_some() {
                    self.persisted.background_accent = loaded.accent;
                    self.preferences.settings_dirty = true;
                }
                self.sync_accent_style(ctx);
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    self.tr_fmt(
                        TextKey::SettingsBackgroundLoadError,
                        &[
                            ("filename", filename),
                            ("err", &err.localized(self.persisted.language))
                        ]
                    )
                );
                self.background.background_texture = None;
                self.background.software_bg = None;
                self.sync_accent_style(ctx);
            }
        }
    }

    /// Applies an imported background image, updates persisted settings, and cleans up the prior file.
    pub(super) fn apply_prepared_background(
        &mut self,
        bg: settings::PreparedBackground,
        ctx: &egui::Context,
    ) {
        let prev = self.persisted.background_image.take();
        self.upload_background_image(ctx, bg.image);
        self.persisted.background_mode = BackgroundMode::Image;
        self.persisted.background_image = Some(bg.filename.clone());
        self.persisted.background_accent = bg.accent;
        self.background.background_load_pending = false;
        self.background.background_error = None;
        self.sync_accent_style(ctx);
        self.preferences.settings_dirty = true;
        self.flush_settings();
        if let (Some(settings_path), Some(old_name)) =
            (self.preferences.settings_path.as_deref(), prev.as_deref())
        {
            if old_name != bg.filename {
                settings::remove_managed_background_file(settings_path, old_name);
            }
        }
    }

    /// Completes an async background import when its sequence matches the latest request.
    pub(super) fn finish_background_import(
        &mut self,
        seq: u64,
        result: Result<settings::PreparedBackground, StatusMessage>,
        ctx: &egui::Context,
    ) {
        if seq != self.background.background_import_seq {
            if let (Ok(bg), Some(settings_path)) =
                (result, self.preferences.settings_path.as_deref())
            {
                settings::remove_managed_background_file(settings_path, &bg.filename);
            }
            return;
        }
        self.background.background_importing = false;
        match result {
            Ok(bg) => self.apply_prepared_background(bg, ctx),
            Err(err) => {
                self.background.background_error = Some(err.clone());
                self.status = err;
            }
        }
    }

    /// Import synchronously for isolated application regression tests.
    #[cfg(test)]
    pub(super) fn set_background_image_from_path(
        &mut self,
        source_path: &Path,
        ctx: &egui::Context,
    ) {
        self.background.background_import_seq =
            self.background.background_import_seq.wrapping_add(1);
        let seq = self.background.background_import_seq;
        let result = settings::prepare_background_import(
            source_path,
            self.preferences.settings_path.as_deref(),
        );
        self.finish_background_import(seq, result, ctx);
    }

    /// Deletes any managed background asset, clears its accent seed, and switches back to `Solid` mode.
    pub(super) fn clear_background_image(&mut self) {
        self.background.background_import_seq =
            self.background.background_import_seq.wrapping_add(1);
        self.background.background_importing = false;
        if let (Some(settings_path), Some(filename)) = (
            self.preferences.settings_path.as_deref(),
            self.persisted.background_image.as_deref(),
        ) {
            settings::remove_managed_background_file(settings_path, filename);
        }
        self.background.background_texture = None;
        self.background.software_bg = None;
        self.background.background_load_pending = false;
        self.background.background_error = None;
        self.persisted.background_mode = BackgroundMode::Solid;
        self.persisted.background_image = None;
        self.persisted.background_accent = None;
        self.preferences.settings_dirty = true;
        self.flush_settings();
    }

    /// Paints the active GPU background image and theme scrim behind all panels.
    pub(super) fn paint_app_background(&self, ui: &egui::Ui) {
        if self.background.native_software_background
            || self.persisted.background_mode != BackgroundMode::Image
        {
            return;
        }
        let Some(texture) = &self.background.background_texture else {
            return;
        };
        let viewport = ui.max_rect();
        let bg_painter = ui.ctx().layer_painter(egui::LayerId::background());
        let dark_mode = ui.visuals().dark_mode;
        let (origin, span) = crate::ui::wallpaper::cover_crop(viewport.size(), texture.size_vec2());
        let uv = Rect::from_min_size(origin, span);
        bg_painter.image(texture.id(), viewport, uv, Color32::WHITE);
        let scrim = ThemeTokens::background_scrim(dark_mode, self.persisted.background_opacity);
        if scrim.a() > 0 {
            bg_painter.rect_filled(viewport, 0.0, scrim);
        }
    }
}

impl App {
    /// Marks the current wallpaper import as active.
    pub(in crate::app) fn handle_background_import_started(&mut self, seq: u64) {
        if seq == self.background.background_import_seq {
            self.background.background_importing = true;
            self.background.background_error = None;
        }
    }
}
