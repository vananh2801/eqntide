//! Single-line suggestion rows, optional virtual scrolling, and the popup footer.

use crate::commands::Command;
use crate::i18n::{self, Language};
use crate::theme::{self, ThemeTokens};
use crate::ui::{controls, popup, scroll};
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

/// Generic single-line suggestion entry displayed by [`SuggestionPopup::draw_rows`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct SuggestionRow<'a> {
    /// Primary token or syntax text shown at the start of the row.
    pub(in crate::app) primary: &'a str,
    /// Optional secondary description shown after spacing.
    pub(in crate::app) secondary: &'a str,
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
    /// Draws `Command` candidates using localized equation-catalog labels.
    pub(in crate::app) fn draw(
        self,
        ui: &mut egui::Ui,
        candidates: &[Command],
        selected: usize,
        scroll_to_selected: bool,
    ) -> PopupOutcome {
        let language = self.language;
        let tokens = self.tokens;
        let row_height = self.layout.row_height;
        self.draw_indexed(
            ui,
            candidates.len(),
            selected,
            scroll_to_selected,
            |ui, index, is_selected, row_width| {
                let command = candidates[index];
                popup::latex_suggestion_row(
                    ui,
                    tokens,
                    is_selected,
                    row_width,
                    row_height,
                    command.name,
                    i18n::palette_item_label(language, command.label),
                )
            },
        )
    }

    /// Draws generic suggestion rows without modifying their leading characters.
    pub(in crate::app) fn draw_rows<'row>(
        self,
        ui: &mut egui::Ui,
        count: usize,
        selected: usize,
        scroll_to_selected: bool,
        row_at: impl Fn(usize) -> SuggestionRow<'row>,
    ) -> PopupOutcome {
        let tokens = self.tokens;
        let row_height = self.layout.row_height;
        self.draw_indexed(
            ui,
            count,
            selected,
            scroll_to_selected,
            |ui, index, is_selected, row_width| {
                let row = row_at(index);
                let item_text = format_suggestion_row(row.primary, row.secondary);
                suggestion_row_button(ui, tokens, is_selected, row_width, row_height, item_text)
            },
        )
    }

    fn draw_indexed(
        self,
        ui: &mut egui::Ui,
        count: usize,
        selected: usize,
        scroll_to_selected: bool,
        mut render_row: impl FnMut(&mut egui::Ui, usize, bool, f32) -> egui::Response,
    ) -> PopupOutcome {
        let selected = selected.min(count.saturating_sub(1));
        let mut outcome = PopupOutcome::Idle;
        let mut emit_row = |ui: &mut egui::Ui, index: usize, row_width: f32| {
            if render_row(ui, index, index == selected, row_width).clicked() {
                outcome = PopupOutcome::Accept(index);
            }
        };

        if count > MAX_VISIBLE_ROWS {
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
                count,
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
                        emit_row(ui, index, row_width);
                    }
                },
            );
        } else {
            let row_width = popup::latex_popup_row_width(self.layout.width, false)
                .min(ui.available_width())
                .max(1.0);
            for index in 0..count {
                emit_row(ui, index, row_width);
            }
        }
        ui.add(egui::Label::new(egui::RichText::new(self.hint).weak()).truncate());
        outcome
    }
}

fn suggestion_row_button(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    is_selected: bool,
    row_width: f32,
    row_height: f32,
    item_text: String,
) -> egui::Response {
    let button = egui::Button::selectable(is_selected, item_text)
        .corner_radius(theme::COMPACT_CORNER_RADIUS)
        .truncate()
        .min_size(egui::Vec2::new(row_width, row_height));
    if is_selected {
        controls::with_selectable_style(ui, tokens, true, |ui| ui.add(button))
    } else {
        ui.add(button)
    }
}

fn format_suggestion_row(primary: &str, secondary: &str) -> String {
    if secondary.is_empty() {
        sanitize_single_line(primary)
    } else {
        sanitize_single_line(&format!("{primary}   {secondary}"))
    }
}

fn sanitize_single_line(raw: &str) -> String {
    if raw.contains(['\r', '\n']) {
        raw.chars()
            .map(|ch| if matches!(ch, '\r' | '\n') { ' ' } else { ch })
            .collect()
    } else {
        raw.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn draw_rows_renders_generic_rows_and_footer_without_adding_backslash() {
        let ctx = egui::Context::default();
        let tokens = ThemeTokens::for_mode(false);
        let rows = [
            SuggestionRow {
                primary: r"\draw",
                secondary: "Draw path",
            },
            SuggestionRow {
                primary: "tikzpicture",
                secondary: "Environment",
            },
            SuggestionRow {
                primary: "line width=",
                secondary: "",
            },
        ];
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let layout = SuggestionListLayout::new(ui, 360.0);
            let popup = SuggestionPopup {
                layout,
                scroll_id: "test-generic-rows",
                tokens,
                language: Language::default(),
                hint: "Enter accept",
            };
            let outcome = popup.draw_rows(ui, rows.len(), 1, false, |index| rows[index]);
            assert_eq!(outcome, PopupOutcome::Idle);
        });
        output.textures_delta.clear();
        let texts = collect_texts(&output.shapes);
        assert!(texts.iter().any(|text| text == r"\draw   Draw path"));
        assert!(texts.iter().any(|text| text == "tikzpicture   Environment"));
        assert!(texts.iter().any(|text| text == "line width="));
        assert!(texts.iter().any(|text| text == "Enter accept"));
    }

    #[test]
    fn draw_rows_caps_visible_rows_at_five_with_virtual_scroll() {
        let ctx = egui::Context::default();
        let tokens = ThemeTokens::for_mode(true);
        let rows: Vec<SuggestionRow<'_>> = [
            ("alpha", "1"),
            ("beta", "2"),
            ("gamma", "3"),
            ("delta", "4"),
            ("epsilon", "5"),
            ("zeta", "6"),
            ("eta", "7"),
        ]
        .into_iter()
        .map(|(primary, secondary)| SuggestionRow { primary, secondary })
        .collect();
        let mut measured_height = 0.0;
        let mut max_height = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let layout = SuggestionListLayout::new(ui, 360.0);
            max_height = layout.max_height();
            measured_height = layout.height(rows.len());
            let popup = SuggestionPopup {
                layout,
                scroll_id: "test-virtual-rows",
                tokens,
                language: Language::default(),
                hint: "Hint",
            };
            assert_eq!(
                popup.draw_rows(ui, rows.len(), 0, true, |index| rows[index]),
                PopupOutcome::Idle
            );
        });
        output.textures_delta.clear();
        assert_eq!(measured_height, max_height);
        let texts = collect_texts(&output.shapes);
        assert!(texts.iter().any(|text| text == "alpha   1"));
        assert!(!texts.iter().any(|text| text == "eta   7"));
    }

    #[test]
    fn format_suggestion_row_strips_newlines_and_omits_empty_secondary_gap() {
        assert_eq!(
            format_suggestion_row("line\nwidth=", "stroke\r\noption"),
            "line width=   stroke  option"
        );
        assert_eq!(format_suggestion_row("dashed", ""), "dashed");
    }
}
