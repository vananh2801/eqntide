//! Reuse matching PNGs, publish Office updates, and save standalone diagrams.

use super::compile::CompilePurpose;
use crate::{
    app::{session::write_export_atomically, App, AppTab},
    i18n::TextKey,
    runtime,
    settings::TikzSaveFormat,
    status::StatusMessage,
    ui, Event,
};
use eframe::egui;
use eqntide::tikz;
use std::{path::PathBuf, sync::Arc};

/// Stable popup ID for the standalone TikZ save format picker.
pub(super) fn tikz_save_popup_id() -> egui::Id {
    egui::Id::unique("tikz-save-format-popup")
}

impl App {
    /// Selects the format of the standalone split Save control.
    pub(super) fn select_tikz_save_format(&mut self, format: TikzSaveFormat) {
        if self.persisted.tikz_save_format != format {
            self.persisted.tikz_save_format = format;
            self.preferences.settings_dirty = true;
        }
        self.tikz.save_menu_open = false;
    }

    /// Saves the active diagram, compiling only when the requested format needs it.
    pub(in crate::app) fn save_tikz(&mut self) {
        self.reset_tikz_completion();
        if self.office.busy || self.tikz.job.is_some() {
            return;
        }
        self.navigation.tab = AppTab::Tikz;
        if self.tikz.source.code.trim().is_empty() {
            self.tikz.set_notice(TextKey::TikzCodeHint);
            self.office.pending = None;
            return;
        }
        self.tikz.save_menu_open = false;
        if self.office.is_tikz {
            if self.tikz.matching_preview().is_some() {
                self.submit_tikz_session();
            } else {
                self.start_tikz_compile(CompilePurpose::Office);
            }
            return;
        }

        let format = self.persisted.tikz_save_format;
        let Some(path) = self.choose_tikz_export_path(format) else {
            self.office.pending = None;
            return;
        };
        self.export_tikz_to(path, format);
    }

    /// Exports the selected format to an already chosen path.
    pub(super) fn export_tikz_to(&mut self, mut path: PathBuf, format: TikzSaveFormat) {
        if path.extension().is_none() {
            path.set_extension(format.extension());
        }
        match format {
            TikzSaveFormat::Png if self.tikz.matching_preview().is_some() => {
                self.save_cached_tikz_png(path);
            }
            TikzSaveFormat::Png => self.start_tikz_compile(CompilePurpose::Png(path)),
            TikzSaveFormat::Svg => self.start_tikz_compile(CompilePurpose::Svg(path)),
            TikzSaveFormat::Tex => {
                let source = &self.tikz.source;
                let document = tikz::compose_tex_document(&source.code, &source.template);
                self.write_tikz_export(path, document.as_bytes());
            }
        }
    }

    /// Writes the existing raster without recompiling or changing its pixels.
    pub(super) fn save_cached_tikz_png(&mut self, path: PathBuf) {
        let Some(preview) = self.tikz.matching_preview() else {
            return;
        };
        let png = Arc::clone(&preview.png);
        self.write_tikz_export(path, &png);
    }

    /// Persists the prepared bytes and reports the outcome in the TikZ status bar.
    pub(super) fn write_tikz_export(&mut self, path: PathBuf, bytes: &[u8]) {
        match write_export_atomically(&path, bytes) {
            Ok(()) => {
                self.tikz.mark_clean();
                self.tikz.set_notice(TextKey::TikzSaved);
            }
            Err(error) => {
                self.office.pending = None;
                self.tikz.set_notice(StatusMessage::format(
                    TextKey::TikzSaveError,
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    /// Posts matching PNG bytes and dimensions to the existing session update endpoint.
    pub(super) fn submit_tikz_session(&mut self) {
        let Some(id) = self.office.session.clone() else {
            return;
        };
        let Some(preview) = self.tikz.matching_preview() else {
            return;
        };
        let png = Arc::clone(&preview.png);
        let source = preview.source.clone();
        let size = self.tikz.office_size(preview.size_pt);
        let tx = self.tx.clone();
        let queued = self.queued_session_ids_on_close();
        self.office.busy = true;
        self.tikz.set_notice(TextKey::TikzReturning);
        std::thread::spawn(move || {
            let body = serde_json::json!({
                "kind": "tikz",
                "tikz_code": source.code,
                "tikz_template": source.template,
                "tikz_engine": source.engine,
                "tikz_dpi": source.dpi,
                "tikz_background": source.background,
                "tikz_png_base64": eqntide::base64_encode(&png),
                "width_pt": size.x,
                "height_pt": size.y,
            });
            let result = runtime::post(&format!("/session/{id}/update"), &body).map(|_| ());
            if result.is_ok() {
                for id in queued {
                    let _ = runtime::post(&format!("/session/{id}/cancel"), &serde_json::json!({}));
                }
            }
            let _ = tx.send(Event::Finished(result));
        });
    }

    /// Closes the split save menu when keyboard input or a tab transition dismisses it.
    pub(in crate::app) fn sync_tikz_save_menu(&mut self, ui: &egui::Ui) {
        self.tikz.update_max_texture_side(ui.ctx());
        if !self.tikz.save_menu_open {
            return;
        }
        let invalid = self.navigation.tab != AppTab::Tikz
            || self.office.is_tikz
            || self.has_blocking_modal()
            || self.tikz.job.is_some();
        let escape_consumed = !invalid
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if invalid || escape_consumed {
            self.tikz.save_menu_open = false;
            let popup_id = tikz_save_popup_id();
            let keyboard_trigger = if escape_consumed {
                ui::dropdown::take_keyboard_menu_trigger(ui.ctx(), popup_id)
            } else {
                ui::dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
                None
            };
            if let Some(menu_id) = keyboard_trigger {
                ui.memory_mut(|mem| {
                    mem.move_focus(egui::FocusDirection::None);
                    mem.request_focus(menu_id);
                });
                self.mark_keyboard_focus_visible(ui.ctx());
            }
            ui.ctx().request_repaint();
        }
    }

    fn choose_tikz_export_path(&mut self, format: TikzSaveFormat) -> Option<PathBuf> {
        #[cfg(test)]
        if let Some(path) = self.tikz.export_path.take() {
            return Some(path);
        }
        let extension = format.extension();
        rfd::FileDialog::new()
            .add_filter(self.tr(format.save_label()), &[extension])
            .set_file_name(format!("diagram.{extension}"))
            .save_file()
    }
}

impl TikzSaveFormat {
    /// Localized primary action and format picker entry.
    pub(super) fn save_label(self) -> TextKey {
        match self {
            Self::Png => TextKey::TikzSavePng,
            Self::Svg => TextKey::TikzSaveSvg,
            Self::Tex => TextKey::TikzSaveTex,
        }
    }
}
