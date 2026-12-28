//! Edit the per-figure template or persist a new template default.

use crate::{
    app::App,
    i18n::TextKey,
    perf::tooltip::attach_hover_text,
    status::StatusMessage,
    theme,
    ui::{modal, scroll},
};
use eframe::egui;
use eqntide::tikz;

const TEMPLATE_INNER_WIDTH: f32 = 620.0;
const TEMPLATE_EDITOR_HEIGHT: f32 = 252.0;
const TEMPLATE_FRAME_VERTICAL_MARGIN: i8 = 4;
const TEMPLATE_INNER_MARGIN: egui::Margin = egui::Margin::symmetric(10, 4);

impl App {
    /// Starts editing a copy of the current diagram template.
    pub(super) fn open_tikz_template_modal(&mut self) {
        self.tikz.save_menu_open = false;
        self.tikz.template_error = None;
        self.tikz.template_draft = Some(self.tikz.source.template.clone());
    }

    /// Draws the template form and routes its keyboard and button actions.
    pub(in crate::app) fn draw_tikz_template_modal(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("tikz-template-modal");
        if self.tikz.template_draft.is_none() {
            modal::clear_focus_state(ctx, id);
            return;
        }
        let Some(input) = modal::ModalInput::begin(ctx, id, true) else {
            self.tikz.template_draft = None;
            return;
        };
        let tokens = self.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        let pal = self.active_canvas_palette(tokens.dark_mode);
        let outer_width = TEMPLATE_INNER_WIDTH + 2.0 * f32::from(modal::MODAL_INNER_MARGIN);
        let mut action = None;
        let mut focus = modal::ModalFocusState::default();
        let response = modal::centered_modal(ctx, id, outer_width).show(ctx, |ui| {
            ui.set_width(TEMPLATE_INNER_WIDTH);
            ui.heading(self.tr(TextKey::TikzTemplateTitle));
            modal::add_vertical_gap(ui, theme::SPACE_SM);
            ui.label(
                egui::RichText::new(self.tr(TextKey::TikzTemplateHint)).color(tokens.text_muted),
            );
            modal::add_vertical_gap(ui, modal::MODAL_HEADING_SPACING);
            let box_width = ui.available_width();
            let scroll_height =
                (TEMPLATE_EDITOR_HEIGHT - 2.0 * f32::from(TEMPLATE_FRAME_VERTICAL_MARGIN)).max(0.0);
            let editor = egui::Frame::new()
                .fill(pal.bg)
                .corner_radius(theme::CONTROL_CORNER_RADIUS)
                .inner_margin(egui::Margin::symmetric(0, TEMPLATE_FRAME_VERTICAL_MARGIN))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(box_width, scroll_height));
                    ui.set_max_width(box_width);
                    ui.set_max_height(scroll_height);
                    ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                    ui.visuals_mut().text_cursor.stroke = egui::Stroke::new(1.5, pal.caret);
                    ui.visuals_mut().selection.bg_fill = pal.selection_bg;
                    ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, pal.caret);
                    let area = egui::ScrollArea::vertical()
                        .id_salt("tikz-template-scroll")
                        .max_width(box_width)
                        .max_height(scroll_height)
                        .min_scrolled_height(scroll_height)
                        .auto_shrink([false, false]);
                    scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                        let inner_width = ui.available_width();
                        let text = self.tikz.template_draft.as_mut().unwrap();
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .font(egui::TextStyle::Monospace)
                                .text_color(pal.ink)
                                .frame(egui::Frame::NONE.inner_margin(TEMPLATE_INNER_MARGIN))
                                .desired_width(f32::INFINITY)
                                .min_size(egui::vec2(inner_width, scroll_height)),
                        )
                    })
                    .inner
                })
                .inner;
            focus.tab_ids.push(editor.id);
            focus.default_id = Some(editor.id);
            if let Some(error) = &self.tikz.template_error {
                let message = error.localized(self.persisted.language);
                ui.add_space(theme::SPACE_XS);
                attach_hover_text(
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&message).color(ui.visuals().error_fg_color),
                        )
                        .truncate(),
                    ),
                    &message,
                );
            }
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            let buttons = [
                (TemplateAction::Reset, self.tr(TextKey::TikzResetDefault)),
                (TemplateAction::Apply, self.tr(TextKey::TikzApplyTemplate)),
                (TemplateAction::Save, self.tr(TextKey::TikzSaveDefault)),
                (TemplateAction::Cancel, self.tr(TextKey::CommonCancel)),
            ];
            modal::centered_button_row(ui, &buttons.map(|(_, label)| label), |ui| {
                for (choice, label) in buttons {
                    let button = modal::action_button(ui, tokens, label);
                    focus.tab_ids.push(button.id);
                    focus.button_ids.push(button.id);
                    if button.clicked() {
                        action = Some(choice);
                    }
                }
            });
        });

        if let Some(action) = action {
            self.apply_tikz_template_action(
                action,
                tikz::save_tikz_template,
                tikz::reset_tikz_template,
            );
        } else if response.backdrop_response.clicked() {
            self.tikz.template_draft = None;
        }
        if self.tikz.template_draft.is_some() {
            focus.layer_id = Some(response.response.layer_id);
            input.store(focus);
        } else {
            modal::clear_focus_state(ctx, id);
        }
    }

    /// Applies one template action using the supplied persistence functions.
    pub(super) fn apply_tikz_template_action(
        &mut self,
        action: TemplateAction,
        save: impl FnOnce(&str) -> eqntide::Result<()>,
        reset: impl FnOnce() -> eqntide::Result<String>,
    ) {
        let Some(draft) = self.tikz.template_draft.take() else {
            return;
        };
        self.tikz.template_error = None;
        let result = match action {
            TemplateAction::Cancel => return,
            TemplateAction::Apply => Ok(draft.clone()),
            TemplateAction::Save => save(&draft).map(|()| draft.clone()),
            TemplateAction::Reset => reset(),
        };
        match result {
            Ok(template) => {
                self.tikz.source.template = template;
                if action == TemplateAction::Reset {
                    self.tikz.template_draft = Some(self.tikz.source.template.clone());
                }
                if action != TemplateAction::Apply {
                    self.tikz.set_notice(if action == TemplateAction::Reset {
                        TextKey::TikzTemplateReset
                    } else {
                        TextKey::TikzTemplateSaved
                    });
                }
            }
            Err(error) => {
                self.tikz.template_draft = Some(draft);
                self.tikz.template_error = Some(StatusMessage::format(
                    TextKey::TikzTemplateError,
                    &[("error", &error.to_string())],
                ));
            }
        }
    }
}

/// Available actions on the editable template draft.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateAction {
    /// Restore the built-in default.
    Reset,
    /// Apply to the figure only.
    Apply,
    /// Persist and apply a new default.
    Save,
    /// Close the modal without applying the draft.
    Cancel,
}
