//! Single-line suggestion rows, optional virtual scrolling, and the popup footer.

use crate::commands::Command;
use crate::i18n::{self, Language};
use crate::theme::ThemeTokens;
use crate::ui::{popup, scroll};
use eframe::egui;

const MAX_VISIBLE_ROWS: usize = popup::LATEX_POPUP_MAX_VISIBLE_ROWS;

/// Geometry shared by the popup placement and its suggestion rows.
pub(in crate::app) struct SuggestionListLayout {
    width: f32,
    row_height: f32,
    item_spacing_y: f32,
}

impl SuggestionListLayout {
    /// Measures a suggestion list at the given inner popup width.
    pub(in crate::app) fn new(ui: &egui::Ui, width: f32) -> Self {
        Self {
            width,
            row_height: scroll::button_row_height(ui),
            item_spacing_y: ui.spacing().item_spacing.y,
        }
    }

    /// Returns the height of the full five-row viewport.
    pub(in crate::app) fn max_height(&self) -> f32 {
        popup::latex_popup_list_max_height(self.row_height, self.item_spacing_y)
    }

    /// Returns the list height capped at the viewport height.
    pub(in crate::app) fn height(&self, count: usize) -> f32 {
        self.row_height * count.min(MAX_VISIBLE_ROWS) as f32
            + self.item_spacing_y * count.min(MAX_VISIBLE_ROWS).saturating_sub(1) as f32
    }
}

/// User action produced by the shared suggestion renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PopupOutcome {
    /// No suggestion was clicked.
    Idle,
    /// The user clicked the suggestion at this index.
    Accept(usize),
}

/// Rendering inputs supplied by the popup owner.
pub(in crate::app) struct SuggestionPopup<'a> {
    /// Width and row sizing used for both placement and rendering.
    pub(in crate::app) layout: SuggestionListLayout,
    /// Stable per-editor scroll area identifier.
    pub(in crate::app) scroll_id: &'static str,
    /// Current control colors.
    pub(in crate::app) tokens: ThemeTokens,
    /// Locale used for catalog labels.
    pub(in crate::app) language: Language,
    /// Keyboard hint to display below the suggestions.
    pub(in crate::app) hint: &'a str,
}

impl SuggestionPopup<'_> {
    /// Draws the list and footer, scrolling to the selected row only on request.
    pub(in crate::app) fn draw(
        self,
        ui: &mut egui::Ui,
        candidates: &[Command],
        selected: usize,
        scroll_to_selected: bool,
    ) -> PopupOutcome {
        let selected = selected.min(candidates.len().saturating_sub(1));
        let mut outcome = PopupOutcome::Idle;
        let mut render_row = |ui: &mut egui::Ui, index: usize, row_width: f32| {
            let command = candidates[index];
            let response = popup::latex_suggestion_row(
                ui,
                self.tokens,
                index == selected,
                row_width,
                self.layout.row_height,
                command.name,
                i18n::palette_item_label(self.language, command.label),
            );
            if response.clicked() {
                outcome = PopupOutcome::Accept(index);
            }
        };

        if candidates.len() > MAX_VISIBLE_ROWS {
            let scroll_row_width = popup::latex_popup_row_width(self.layout.width, true);
            let max_height = self.layout.max_height();
            scroll::show_styled_scroll_rows(
                ui,
                self.tokens,
                egui::ScrollArea::vertical()
                    .id_salt(self.scroll_id)
                    .min_scrolled_height(max_height)
                    .max_height(max_height)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false]),
                self.layout.row_height,
                candidates.len(),
                |ui, row_range| {
                    let row_width = scroll_row_width.min(ui.available_width()).max(1.0);
                    ui.set_max_width(row_width);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    if scroll_to_selected {
                        scroll::scroll_to_virtual_row(
                            ui,
                            row_range.start,
                            selected,
                            self.layout.row_height,
                        );
                    }
                    for index in row_range {
                        render_row(ui, index, row_width);
                    }
                },
            );
        } else {
            let row_width = popup::latex_popup_row_width(self.layout.width, false)
                .min(ui.available_width())
                .max(1.0);
            for index in 0..candidates.len() {
                render_row(ui, index, row_width);
            }
        }
        ui.add(egui::Label::new(egui::RichText::new(self.hint).weak()).truncate());
        outcome
    }
}
