//! Editable TikZ source, clean baseline, and cached preview state.

use super::{
    compile::CompileJob, completion::TikzCompletionState, layout::TikzLayout, vocab::TikzVocab,
};
use crate::{settings::Settings, status::StatusMessage};
use eframe::egui;
use eqntide::tikz::{self, TikzSourceMetadata};
use std::sync::Arc;

/// Editable scaffold for a new diagram.
pub(super) const INITIAL_CODE: &str = "\\begin{tikzpicture}\n\n\\end{tikzpicture}";

/// Draft and transient controls of the TikZ workspace.
pub(in crate::app) struct TikzState {
    /// Current source and options.
    pub(super) source: TikzSourceMetadata,
    /// Cached analysis and layout for the code input.
    pub(super) layout: TikzLayout,
    /// Dynamic completion vocabulary derived from template, packages, and TeX probes.
    pub(super) vocab: TikzVocab,
    /// Transient suggestions for the code input.
    pub(super) completion: TikzCompletionState,
    /// Whether the next editor frame must reset the widget's figure-specific state.
    pub(super) reset_editor: bool,
    /// Whether the next template editor frame must reset its cursor and undo state.
    pub(super) reset_template_editor: bool,
    /// Whether the next frame should focus the active left-pane text editor.
    pub(super) focus_editor: bool,
    /// Persistent egui widget ID of the TikZ code TextEdit once drawn.
    pub(super) code_editor_id: Option<egui::Id>,
    /// Persistent egui widget ID of the inline TikZ template TextEdit once drawn.
    pub(super) template_editor_id: Option<egui::Id>,
    /// Whether an edit or navigation outside TextEdit moved the caret.
    pub(super) scroll_to_caret: bool,
    /// Source at the last open or save.
    baseline: TikzSourceMetadata,
    /// Desired Office width in points, independent of render settings.
    pub(super) width_pt: Option<f32>,
    baseline_width_pt: Option<f32>,
    /// Whether the workspace has loaded a template and preferences.
    initialized: bool,
    /// Most recent successful raster output.
    pub(super) preview: Option<Preview>,
    /// User pan offset applied to the preview canvas in logical pixels.
    pub(super) preview_pan: egui::Vec2,
    /// Cached 2x2 repeating transparency grid for the active theme mode.
    pub(super) checker: Option<(bool, egui::TextureHandle)>,
    /// Active background compilation and its cancellation flag.
    pub(super) job: Option<CompileJob>,
    /// Template draft being edited in the left pane.
    pub(in crate::app) template_draft: Option<String>,
    /// Error from the last template action.
    pub(super) template_error: Option<StatusMessage>,
    /// Whether the missing `{{TIKZ_CODE}}` warning dialog is open over the TikZ workspace.
    pub(in crate::app) template_missing_placeholder_warning: bool,
    /// Whether the left TikZ pane is showing the inline `.cwl` manager list.
    pub(super) cwl_manager_open: bool,
    /// Error from the last `.cwl` import or removal action.
    pub(super) cwl_error: Option<StatusMessage>,
    /// Whether the standalone export format menu is open.
    pub(in crate::app) save_menu_open: bool,
    /// Whether the footer requested a preview in this frame.
    pub(in crate::app) preview_clicked: bool,
    /// Whether the footer requested a save in this frame.
    pub(in crate::app) save_clicked: bool,
    /// Destination supplied by an editor integration test in place of the native dialog.
    #[cfg(test)]
    pub(super) export_path: Option<std::path::PathBuf>,
    /// Isolated config directory supplied by tests for saving or resetting `tikz_template.tex`.
    #[cfg(test)]
    pub(super) template_config_dir: Option<std::path::PathBuf>,
    /// Result or diagnostic message for the status bar.
    pub(super) notice: Option<StatusMessage>,
    /// Compiler log associated with the current error.
    pub(super) error_log: Option<String>,
}

impl Default for TikzState {
    fn default() -> Self {
        let source = TikzSourceMetadata {
            v: tikz::TIKZ_METADATA_VERSION,
            code: INITIAL_CODE.into(),
            template: tikz::DEFAULT_TIKZ_TEMPLATE.into(),
            engine: Default::default(),
            dpi: tikz::DEFAULT_TIKZ_DPI,
            background: Default::default(),
        };
        Self {
            baseline: source.clone(),
            source,
            layout: TikzLayout::default(),
            vocab: TikzVocab::default(),
            completion: TikzCompletionState::default(),
            reset_editor: false,
            reset_template_editor: false,
            focus_editor: false,
            code_editor_id: None,
            template_editor_id: None,
            scroll_to_caret: false,
            width_pt: None,
            baseline_width_pt: None,
            initialized: false,
            preview: None,
            preview_pan: egui::Vec2::ZERO,
            checker: None,
            job: None,
            template_draft: None,
            template_error: None,
            template_missing_placeholder_warning: false,
            cwl_manager_open: false,
            cwl_error: None,
            save_menu_open: false,
            preview_clicked: false,
            save_clicked: false,
            #[cfg(test)]
            export_path: None,
            #[cfg(test)]
            template_config_dir: None,
            notice: None,
            error_log: None,
        }
    }
}

impl TikzState {
    /// Reports whether the left pane is currently editing the `tikz.tex` template.
    pub(super) fn is_editing_template(&self) -> bool {
        self.template_draft.is_some()
    }

    /// Reports whether the inline template draft has unsaved changes compared to the active template.
    pub(super) fn can_save_template(&self) -> bool {
        self.template_draft
            .as_deref()
            .is_some_and(|draft| draft != self.source.template)
    }

    /// Reports whether resetting the template would change either the draft or the active template.
    pub(super) fn can_reset_template(&self) -> bool {
        self.source.template != tikz::DEFAULT_TIKZ_TEMPLATE
            || self
                .template_draft
                .as_deref()
                .is_some_and(|draft| draft != tikz::DEFAULT_TIKZ_TEMPLATE)
    }

    /// Returns the text buffer currently shown in the left TikZ editor pane.
    pub(super) fn active_text(&self) -> &str {
        self.template_draft.as_deref().unwrap_or(&self.source.code)
    }

    /// Returns a mutable reference to the text buffer shown in the left TikZ editor pane.
    pub(super) fn active_text_mut(&mut self) -> &mut String {
        self.template_draft
            .as_mut()
            .unwrap_or(&mut self.source.code)
    }

    /// Reports source and render option changes since opening or saving.
    pub(in crate::app) fn is_dirty(&self) -> bool {
        self.source != self.baseline || self.width_pt != self.baseline_width_pt
    }

    /// Returns the preview only if its complete source snapshot still matches.
    pub(super) fn matching_preview(&self) -> Option<&Preview> {
        self.preview
            .as_ref()
            .filter(|preview| preview.source == self.source)
    }

    /// Initializes a blank workspace from the persisted defaults on first use.
    pub(super) fn initialize(&mut self, settings: &Settings) {
        if !self.initialized {
            #[cfg(test)]
            {
                self.source.template = self
                    .template_config_dir
                    .as_deref()
                    .map_or_else(tikz::load_tikz_template, tikz::load_tikz_template_in);
            }
            #[cfg(not(test))]
            {
                self.source.template = tikz::load_tikz_template();
            }
            self.source.engine = settings.tikz_engine;
            self.source.dpi = settings.tikz_dpi;
            self.reset_editor = true;
            self.mark_clean();
            self.initialized = true;
        }
    }

    /// Replaces the editable figure and resets its transient UI state.
    pub(super) fn open(&mut self, source: TikzSourceMetadata, width_pt: Option<f32>) {
        let checker = self.checker.take();
        let mut vocab = std::mem::take(&mut self.vocab);
        vocab.reset_for_figure();
        *self = Self {
            baseline: source.clone(),
            source,
            vocab,
            width_pt,
            baseline_width_pt: width_pt,
            initialized: true,
            reset_editor: true,
            checker,
            ..Self::default()
        };
    }

    /// Scales both Office dimensions from the rendered aspect ratio.
    pub(super) fn office_size(&self, natural: egui::Vec2) -> egui::Vec2 {
        match self.width_pt {
            Some(width) => egui::vec2(width, width * natural.y / natural.x),
            None => natural,
        }
    }

    /// Records the current figure as the clean baseline.
    pub(in crate::app) fn mark_clean(&mut self) {
        self.baseline.clone_from(&self.source);
        self.baseline_width_pt = self.width_pt;
    }

    /// Signals the compiler to stop without blocking the current frame.
    pub(in crate::app) fn cancel_compile(&self) {
        if let Some(job) = &self.job {
            job.cancel();
        }
    }

    /// Sets a status notice and clears any earlier compiler log.
    pub(in crate::app) fn set_notice(&mut self, message: impl Into<StatusMessage>) {
        self.notice = Some(message.into());
        self.error_log = None;
    }
}

/// Rendered PNG, source snapshot, and physical size.
pub(super) struct Preview {
    /// Source fingerprint for cache reuse.
    pub(super) source: TikzSourceMetadata,
    /// Uploaded PNG pixels.
    pub(super) texture: egui::TextureHandle,
    /// Original PNG with source metadata.
    pub(super) png: Arc<[u8]>,
    /// Width and height in PostScript points.
    pub(super) size_pt: egui::Vec2,
}
