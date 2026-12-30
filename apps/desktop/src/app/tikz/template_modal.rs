//! Inline `tikz.tex` template actions, placeholder validation, and warning dialog.

use crate::{
    app::{App, AppTab},
    i18n::TextKey,
    status::StatusMessage,
    ui::modal,
};
use eframe::egui;
use eqntide::tikz;

const TEMPLATE_WARNING_INNER_WIDTH: f32 = 380.0;

/// Available actions on the inline template draft.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateAction {
    /// Restore the built-in default template.
    Reset,
    /// Validate, persist, apply, and return to the TikZ code editor.
    Save,
}

impl App {
    /// Switches the left TikZ pane into inline template editing mode.
    pub(super) fn open_tikz_template_editor(&mut self, ctx: &egui::Context) {
        self.reset_tikz_completion();
        self.tikz.save_menu_open = false;
        self.tikz.cwl_manager_open = false;
        self.tikz.cwl_error = None;
        self.tikz.template_error = None;
        self.tikz.template_missing_placeholder_warning = false;
        if self.tikz.template_draft.is_none() {
            self.tikz.template_draft = Some(self.tikz.source.template.clone());
            self.tikz.reset_template_editor = true;
        }
        self.tikz.focus_editor = true;
        if let Some(id) = self.tikz.template_editor_id {
            ctx.memory_mut(|mem| {
                mem.move_focus(egui::FocusDirection::None);
                mem.request_focus(id);
            });
        }
        ctx.request_repaint();
    }

    /// Leaves inline template editing mode and restores focus to the TikZ code input.
    pub(super) fn close_tikz_template_editor(&mut self, ctx: &egui::Context) {
        self.reset_tikz_completion();
        self.tikz.template_draft = None;
        self.tikz.template_error = None;
        self.tikz.template_missing_placeholder_warning = false;
        self.tikz.focus_editor = true;
        self.restore_tikz_code_focus(ctx);
    }

    /// Validates, persists, and applies the inline template draft, returning to TikZ code on success.
    pub(in crate::app) fn save_tikz_template_draft(&mut self, ctx: &egui::Context) {
        self.reset_tikz_completion();
        if !self.tikz.can_save_template() {
            if let Some(draft) = &self.tikz.template_draft {
                if !has_active_tikz_placeholder(draft) {
                    self.tikz.template_missing_placeholder_warning = true;
                    ctx.request_repaint();
                    return;
                }
            }
            self.close_tikz_template_editor(ctx);
            return;
        }
        self.run_configured_template_action(TemplateAction::Save);
        if !self.tikz.is_editing_template() {
            self.tikz.focus_editor = true;
            self.restore_tikz_code_focus(ctx);
        } else {
            ctx.request_repaint();
        }
    }

    /// Resets the default template and reloads the inline template editor with it.
    pub(super) fn reset_tikz_template_draft(&mut self, ctx: &egui::Context) {
        self.reset_tikz_completion();
        self.run_configured_template_action(TemplateAction::Reset);
        self.tikz.focus_editor = true;
        if let Some(id) = self.tikz.template_editor_id {
            ctx.memory_mut(|mem| {
                mem.move_focus(egui::FocusDirection::None);
                mem.request_focus(id);
            });
        }
        ctx.request_repaint();
    }

    /// Draws the missing `{{TIKZ_CODE}}` warning modal when triggered by a template action.
    pub(in crate::app) fn draw_tikz_template_warning_modal(&mut self, ctx: &egui::Context) {
        let warning_id = egui::Id::unique("tikz-template-missing-placeholder-dialog");
        if !self.tikz.template_missing_placeholder_warning {
            modal::clear_focus_state(ctx, warning_id);
            return;
        }
        let Some(input) = modal::ModalInput::begin(ctx, warning_id, true) else {
            self.dismiss_missing_placeholder_warning(ctx, warning_id);
            return;
        };
        let tokens = self.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        let outer_width = TEMPLATE_WARNING_INNER_WIDTH + 2.0 * f32::from(modal::MODAL_INNER_MARGIN);
        let mut dismissed = false;
        let mut focus = modal::ModalFocusState::default();
        let response = modal::centered_modal(ctx, warning_id, outer_width).show(ctx, |ui| {
            ui.set_width(TEMPLATE_WARNING_INNER_WIDTH);
            ui.vertical_centered(|ui| {
                ui.heading(self.tr(TextKey::TikzTemplateMissingPlaceholderTitle));
            });
            modal::add_vertical_gap(ui, modal::MODAL_HEADING_SPACING);
            ui.label(self.tr(TextKey::TikzTemplateMissingPlaceholderMessage));
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            let close_label = self.tr(TextKey::CommonClose);
            modal::centered_button_row(ui, &[close_label], |ui| {
                let button = modal::action_button(ui, tokens, close_label);
                focus.tab_ids.push(button.id);
                focus.button_ids.push(button.id);
                focus.default_id = Some(button.id);
                if button.clicked() {
                    dismissed = true;
                }
            });
        });

        if dismissed || response.backdrop_response.clicked() {
            self.dismiss_missing_placeholder_warning(ctx, warning_id);
        } else {
            focus.layer_id = Some(response.response.layer_id);
            input.store(focus);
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
        self.tikz.template_missing_placeholder_warning = false;
        if action == TemplateAction::Save && !has_active_tikz_placeholder(&draft) {
            self.tikz.template_draft = Some(draft);
            self.tikz.template_missing_placeholder_warning = true;
            return;
        }
        let result = match action {
            TemplateAction::Save => save(&draft).map(|()| draft.clone()),
            TemplateAction::Reset => reset(),
        };
        match result {
            Ok(template) => {
                self.tikz.source.template = template;
                self.tikz.vocab.invalidate_template();
                self.sync_tikz_vocab();
                if action == TemplateAction::Reset {
                    self.tikz.template_draft = Some(self.tikz.source.template.clone());
                    self.tikz.reset_template_editor = true;
                }
                self.tikz.set_notice(if action == TemplateAction::Reset {
                    TextKey::TikzTemplateReset
                } else {
                    TextKey::TikzTemplateSaved
                });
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

    /// Restores keyboard focus to the TikZ code input when the TikZ tab is interactive.
    pub(super) fn restore_tikz_code_focus(&mut self, ctx: &egui::Context) {
        if self.navigation.tab == AppTab::Tikz && self.tikz_controls_enabled() {
            if let Some(id) = self
                .tikz
                .code_editor_id
                .or_else(|| self.tikz_code_input_id())
            {
                ctx.memory_mut(|mem| {
                    mem.move_focus(egui::FocusDirection::None);
                    mem.request_focus(id);
                });
                ctx.request_repaint();
            }
        }
    }

    fn run_configured_template_action(&mut self, action: TemplateAction) {
        #[cfg(test)]
        if let Some(dir) = self.tikz.template_config_dir.clone() {
            self.apply_tikz_template_action(
                action,
                |text| tikz::save_tikz_template_in(&dir, text),
                || tikz::reset_tikz_template_in(&dir),
            );
            return;
        }
        self.apply_tikz_template_action(
            action,
            tikz::save_tikz_template,
            tikz::reset_tikz_template,
        );
    }

    fn dismiss_missing_placeholder_warning(&mut self, ctx: &egui::Context, warning_id: egui::Id) {
        self.tikz.template_missing_placeholder_warning = false;
        modal::clear_focus_state(ctx, warning_id);
        self.tikz.focus_editor = true;
        if self.navigation.tab == AppTab::Tikz && self.tikz_controls_enabled() {
            let target = if self.tikz.is_editing_template() {
                self.tikz.template_editor_id
            } else {
                self.tikz
                    .code_editor_id
                    .or_else(|| self.tikz_code_input_id())
            };
            if let Some(id) = target {
                ctx.memory_mut(|mem| {
                    mem.move_focus(egui::FocusDirection::None);
                    mem.request_focus(id);
                });
            }
        }
        ctx.request_repaint();
    }
}

/// Reports whether `template` contains `{{TIKZ_CODE}}` outside `%` comments.
pub(super) fn has_active_tikz_placeholder(template: &str) -> bool {
    template.lines().any(|line| {
        let mut backslashes = 0usize;
        let mut cut = line.len();
        for (index, ch) in line.char_indices() {
            if ch == '\\' {
                backslashes += 1;
                continue;
            }
            if ch == '%' && backslashes.is_multiple_of(2) {
                cut = index;
                break;
            }
            backslashes = 0;
        }
        line[..cut].contains(tikz::TIKZ_CODE_PLACEHOLDER)
    })
}
