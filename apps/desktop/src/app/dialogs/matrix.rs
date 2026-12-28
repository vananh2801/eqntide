//! Matrix dialog actions and layout.

use crate::app::AppTab;
use crate::{app::App, i18n::TextKey, ui::modal};
use crate::{app::MatrixDialog, ui::dropdown};
use eframe::egui;

const MATRIX_MIN_INNER_WIDTH: f32 = 260.0;
const MATRIX_COMBO_WIDTH: f32 = 156.0;

impl App {
    /// Inserts a custom matrix template into the editor and marks the canvas dirty.
    pub(in crate::app) fn insert_custom_matrix(&mut self, settings: &MatrixDialog) {
        let matrix = eqntide::catalog::matrix(settings.rows, settings.columns, settings.fence);
        self.canvas_input.command_input = None;
        self.canvas_input.latex_groups.clear();
        self.canvas_input.expects_latex_group = false;
        self.document.editor.insert_template(&matrix);
        self.mark_canvas_changed();
    }

    /// Renders the modal custom matrix configuration dialog when open.
    pub(in crate::app) fn draw_matrix_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("custom-matrix-dialog");
        let Some(mut settings) = self.matrix_dialog.take() else {
            modal::clear_focus_state(ctx, modal_id);
            return;
        };
        if self.office.pending.is_some() || self.navigation.tab != AppTab::Editor {
            modal::clear_focus_state(ctx, modal_id);
            return;
        }
        let Some(input) = modal::ModalInput::begin(ctx, modal_id, true) else {
            self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
            return;
        };

        let tokens = self.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        let default_outer_width =
            MATRIX_MIN_INNER_WIDTH + f32::from(modal::MODAL_INNER_MARGIN) * 2.0;
        let mut insert = false;
        let mut cancel = false;
        let mut rows_id = egui::Id::NULL;
        let mut cols_id = egui::Id::NULL;
        let mut fence_id = egui::Id::NULL;
        let mut insert_id = egui::Id::NULL;
        let mut cancel_id = egui::Id::NULL;

        let response = modal::centered_modal(ctx, modal_id, default_outer_width).show(ctx, |ui| {
            ui.set_min_width(MATRIX_MIN_INNER_WIDTH);
            ui.vertical_centered(|ui| {
                ui.heading(self.tr(TextKey::MatrixTitle));
            });
            modal::add_vertical_gap(ui, modal::MODAL_HEADING_SPACING);
            let grid_resp = egui::Grid::new("matrix-settings")
                .spacing([32.0, 10.0])
                .show(ui, |ui| {
                    ui.label(self.tr(TextKey::MatrixRows));
                    rows_id = ui
                        .add(egui::DragValue::new(&mut settings.rows).range(1..=20))
                        .id;
                    ui.end_row();
                    ui.label(self.tr(TextKey::MatrixColumns));
                    cols_id = ui
                        .add(egui::DragValue::new(&mut settings.columns).range(1..=20))
                        .id;
                    ui.end_row();
                    ui.label(self.tr(TextKey::MatrixDelimiters));
                    const FENCES: &[(&str, TextKey)] = &[
                        ("none", TextKey::MatrixNone),
                        ("parentheses", TextKey::MatrixParentheses),
                        ("brackets", TextKey::MatrixBrackets),
                        ("braces", TextKey::MatrixBraces),
                        ("bars", TextKey::MatrixBars),
                        ("double-bars", TextKey::MatrixDoubleBars),
                        ("left-brace", TextKey::MatrixLeftBrace),
                        ("left-bracket", TextKey::MatrixLeftBracket),
                    ];
                    let fence_label = FENCES
                        .iter()
                        .find(|(value, _)| *value == settings.fence)
                        .map_or(self.tr(TextKey::MatrixParentheses), |&(_, key)| {
                            self.tr(key)
                        });
                    fence_id = dropdown::Selector::new(
                        ui,
                        &mut self.palette.ui_icons,
                        tokens,
                        "matrix-fence",
                        MATRIX_COMBO_WIDTH,
                        fence_label,
                    )
                    .show(egui::RectAlign::BOTTOM_START, |ui| {
                        for &(value, key) in FENCES {
                            dropdown::select_value(
                                ui,
                                tokens,
                                &mut settings.fence,
                                value,
                                self.tr(key),
                            );
                        }
                    })
                    .id;
                    ui.end_row();
                });
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            let button_row_width = grid_resp.response.rect.width().max(MATRIX_MIN_INNER_WIDTH);
            modal::button_row(
                ui,
                button_row_width,
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let cancel_resp =
                        modal::action_button(ui, tokens, self.tr(TextKey::CommonCancel));
                    cancel_id = cancel_resp.id;
                    cancel = cancel_resp.clicked();

                    let insert_resp =
                        modal::action_button(ui, tokens, self.tr(TextKey::CommonSave));
                    insert_id = insert_resp.id;
                    insert = insert_resp.clicked();
                },
            );
        });

        if insert {
            self.insert_custom_matrix(&settings);
            modal::clear_focus_state(ctx, modal_id);
            self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
        } else if cancel {
            modal::clear_focus_state(ctx, modal_id);
            self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
        } else {
            let next_state = modal::ModalFocusState {
                layer_id: Some(response.response.layer_id),
                tab_ids: vec![rows_id, cols_id, fence_id, insert_id, cancel_id],
                button_ids: vec![insert_id, cancel_id],
                default_id: Some(insert_id),
            };
            input.store(next_state);
            self.matrix_dialog = Some(settings);
        }
    }
}
