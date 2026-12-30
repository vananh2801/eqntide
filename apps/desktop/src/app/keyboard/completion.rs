//! Command input, completion popup, and commit behavior.

use super::*;
use crate::{
    app::completion::{
        self, cycle_selection,
        keys::{self, CompletionKeyConfig, PlaceholderNavDirection},
        popup::{PopupOutcome, SuggestionListLayout, SuggestionPopup},
        Suggestions,
    },
    i18n::TextKey,
};

const COMMAND_KEYS: CompletionKeyConfig = CompletionKeyConfig {
    lock_horizontal_arrows: true,
    lock_menu_keys: true,
};

impl App {
    /// Routes key presses for the inline `\command` popup and resets brace scope on navigation.
    pub(in crate::app) fn handle_command_key(
        &mut self,
        key: egui::Key,
        modifiers: egui::Modifiers,
    ) -> bool {
        use egui::Key;
        if self.canvas_input.command_input.is_some() && keys::is_ctrl_space(key, modifiers) {
            self.reopen_command_suggestions();
            return true;
        }
        if let Some(direction) = keys::placeholder_nav_direction(key, modifiers) {
            if self.jump_command_placeholder(direction) {
                return true;
            }
        }
        if modifiers.command {
            if key == Key::Z && self.canvas_input.command_input.is_some() {
                self.dismiss_command_input();
                self.canvas_input.latex_groups.clear();
                self.canvas_input.expects_latex_group = false;
                return true;
            }
            if !matches!(key, Key::S | Key::C) {
                self.dismiss_command_input();
                self.canvas_input.latex_groups.clear();
                self.canvas_input.expects_latex_group = false;
            }
            return false;
        }
        let Some(input) = &mut self.canvas_input.command_input else {
            if matches!(
                key,
                Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::ArrowUp
                    | Key::ArrowDown
                    | Key::Home
                    | Key::End
            ) {
                self.canvas_input.latex_groups.clear();
                self.canvas_input.expects_latex_group = false;
            }
            return false;
        };
        match key {
            Key::ArrowDown | Key::ArrowUp => {
                self.move_command_selection(key);
                true
            }
            Key::Tab => true,
            Key::Enter => {
                if !self.apply_selected_command_suggestion() {
                    self.commit_command();
                }
                true
            }
            Key::Escape => {
                if self.has_command_suggestions() {
                    if let Some(input) = &mut self.canvas_input.command_input {
                        input.suggestions_open = false;
                    }
                } else {
                    self.dismiss_command_input();
                }
                true
            }
            Key::Backspace => {
                if !input.backspace() {
                    self.canvas_input.command_input = None;
                } else {
                    Self::sync_command_suggestions_on_edit(input);
                }
                self.clear_command_error();
                true
            }
            Key::Delete => {
                input.delete();
                Self::sync_command_suggestions_on_edit(input);
                self.clear_command_error();
                true
            }
            Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                match key {
                    Key::ArrowLeft => input.move_left(),
                    Key::ArrowRight => input.move_right(),
                    Key::Home => input.move_home(),
                    _ => input.move_end(),
                }
                close_command_suggestions_if_off_token(input);
                true
            }
            _ => false,
        }
    }

    /// Renders the floating inline `\command` entry and autocomplete list near the caret.
    pub(in crate::app) fn draw_command_popup(&mut self, ui: &mut egui::Ui, caret: egui::Rect) {
        self.route_menu_navigation(ui);
        self.resolve_pin_command();
        if self.is_pin_picker_open() {
            return;
        }
        if self.canvas_input.command_input.is_none() {
            return;
        }
        let cmd_id = egui::Id::unique("canvas-command-input");
        let canvas_id = egui::Id::unique("equation-canvas");
        let has_input_focus = ui.memory(|mem| mem.has_focus(cmd_id));
        let escape_blurred_new_input = ui.memory(|mem| mem.focused().is_none())
            && self
                .canvas_input
                .command_input
                .as_ref()
                .is_some_and(|input| !input.needs_focus);
        if (has_input_focus || escape_blurred_new_input)
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if self.has_command_suggestions() {
                if let Some(input) = &mut self.canvas_input.command_input {
                    input.suggestions_open = false;
                }
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            } else {
                self.dismiss_command_input();
                ui.memory_mut(|mem| mem.request_focus(canvas_id));
                return;
            }
        }
        let edit_intent = if has_input_focus {
            let Some(edit_intent) = self.prepare_command_edit(ui, cmd_id, canvas_id) else {
                return;
            };
            edit_intent
        } else {
            CommandEditIntent::default()
        };

        let tokens = self.theme_tokens(ui);
        let language = self.persisted.language;
        let no_matches_text = self.tr(TextKey::CompletionNoMatches);
        let select_hint = self.tr(TextKey::CompletionSelectHint);
        let insert_hint = self.tr(TextKey::CompletionInsertHint);
        let popup_frame = egui::Frame::popup(ui.style());
        let margin = popup_frame.total_margin().sum();
        let bounds = crate::ui::popup::caret_popup_bounds(ui);
        let outer_spacing_y = ui.spacing().item_spacing.y;
        let textbox_inner_height = ui
            .text_style_height(&egui::TextStyle::Monospace)
            .max(ui.spacing().interact_size.y);
        let textbox_frame_height = textbox_inner_height + 10.0;
        let width = crate::ui::popup::latex_popup_width(bounds, margin);
        let list_layout = SuggestionListLayout::new(ui, width);
        let hint_height = ui.text_style_height(&egui::TextStyle::Body);
        let max_inner_height = textbox_frame_height
            + outer_spacing_y
            + list_layout.max_height()
            + outer_spacing_y
            + hint_height;
        let max_height = max_inner_height + margin.y;
        let textbox_center_offset = popup_frame.total_margin().top + textbox_frame_height * 0.5;
        let anchor = {
            let Some(input) = &mut self.canvas_input.command_input else {
                return;
            };
            let anchor = match input.popup_anchor {
                Some(existing) => crate::ui::popup::clamp_locked_placement(
                    existing,
                    egui::Align2::LEFT_TOP,
                    bounds,
                    width,
                    max_height,
                    margin,
                    ui.ctx().pixels_per_point(),
                ),
                None => {
                    crate::ui::popup::caret_canvas_command_position(
                        ui,
                        caret,
                        width,
                        max_inner_height,
                        textbox_center_offset,
                    )
                    .0
                }
            };
            input.popup_anchor = Some(anchor);
            anchor
        };
        let mut accept: Option<(commands::ActiveToken, commands::Command)> = None;
        let mut popup_edited = false;
        #[cfg(test)]
        let mut rendered_textbox_rect = None;
        let area_resp = crate::ui::popup::anchored_area(
            egui::Id::unique("canvas-command-popup"),
            anchor,
            egui::Align2::LEFT_TOP,
        )
        .show(ui.ctx(), |ui| {
            popup_frame.show(ui, |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                let Some(input) = &mut self.canvas_input.command_input else {
                    return;
                };
                if input.sync_cursor {
                    keys::set_text_cursor(ui.ctx(), cmd_id, input.cursor.min(input.char_len()));
                    input.sync_cursor = false;
                }
                let box_resp = egui::Frame::new()
                    .fill(tokens.control_bg)
                    .corner_radius(theme::CONTROL_CORNER_RADIUS)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let prefix_clicked = input.has_implicit_backslash()
                                && ui
                                    .add(
                                        egui::Label::new(
                                            egui::RichText::new("\\")
                                                .monospace()
                                                .color(tokens.accent),
                                        )
                                        .sense(egui::Sense::click()),
                                    )
                                    .clicked();
                            let text_resp = ui.add(
                                egui::TextEdit::singleline(&mut input.name)
                                    .id(cmd_id)
                                    .frame(egui::Frame::NONE)
                                    .background_color(Color32::TRANSPARENT)
                                    .font(egui::TextStyle::Monospace)
                                    .text_color(tokens.text_primary)
                                    .align(egui::Align2::LEFT_CENTER)
                                    .desired_width(f32::INFINITY)
                                    .lock_focus(true),
                            );
                            if prefix_clicked {
                                keys::set_text_cursor(ui.ctx(), cmd_id, 0);
                                input.cursor = 0;
                                text_resp.request_focus();
                            }
                            text_resp
                        })
                        .inner
                    });
                #[cfg(test)]
                {
                    rendered_textbox_rect = Some(box_resp.response.rect);
                }
                let text_resp = box_resp.inner;
                if input.needs_focus {
                    text_resp.request_focus();
                    input.needs_focus = false;
                }
                popup_edited = text_resp.changed();
                if let Some(state) = egui::TextEdit::load_state(ui.ctx(), cmd_id) {
                    if let Some(range) = state.cursor.char_range() {
                        input.cursor = usize::from(range.primary.index).min(input.char_len());
                    }
                }
                if popup_edited {
                    input.selected = 0;
                    input.needs_scroll = true;
                    if edit_intent.had_paste {
                        input.suggestions_open = false;
                    } else if edit_intent.had_typing_or_delete {
                        Self::sync_command_suggestions_on_edit(input);
                    }
                }

                let resolved = if input.suggestions_open {
                    self.canvas_input
                        .command_completion
                        .resolve_canvas_suggestions(input)
                } else {
                    self.canvas_input.command_completion.clear_candidates();
                    None
                };
                input.suggestions_open = resolved.is_some();
                let candidates = resolved
                    .as_ref()
                    .map_or(&[][..], |(_, rows)| rows.as_slice());
                if input.suggestions_open && candidates.is_empty() {
                    ui.add(egui::Label::new(no_matches_text).truncate());
                }
                let popup = SuggestionPopup {
                    layout: list_layout,
                    scroll_id: "canvas-command-suggestions",
                    tokens,
                    language,
                    hint: if candidates.is_empty() {
                        insert_hint
                    } else {
                        select_hint
                    },
                };
                let scroll_to_selected = std::mem::take(&mut input.needs_scroll);
                if let PopupOutcome::Accept(index) =
                    popup.draw(ui, candidates, input.selected, scroll_to_selected)
                {
                    if let Some((token, candidates)) = resolved {
                        accept = Some((token, candidates[index]));
                    }
                }
            });
        });
        #[cfg(test)]
        if let Some(input) = &mut self.canvas_input.command_input {
            input.popup_textbox_rect = rendered_textbox_rect;
            input.popup_rect = Some(area_resp.response.rect);
        }
        #[cfg(not(test))]
        let _ = area_resp;
        if popup_edited {
            self.clear_command_error();
            ui.ctx().request_repaint();
        }
        if let Some((token, command)) = accept {
            if let Some(input) = &mut self.canvas_input.command_input {
                input.apply_snippet(&token, command);
                self.canvas_input.command_completion.clear_candidates();
                self.clear_command_error();
            }
            ui.memory_mut(|mem| mem.request_focus(cmd_id));
            ui.ctx().request_repaint();
        }
    }

    /// Commits empty structural templates or parses the full buffered expression into `editor`.
    pub(in crate::app) fn commit_command(&mut self) -> bool {
        let Some(input) = &self.canvas_input.command_input else {
            return true;
        };
        if input.name.trim().is_empty() {
            self.dismiss_command_input();
            return true;
        }
        let (prefix, template) = if input.has_implicit_backslash() {
            ("\\", commands::match_empty_structural_template(&input.name))
        } else {
            ("", None)
        };
        let result = if let Some(command) = template {
            palette::template(command.source).map(|math| (math, true))
        } else {
            Self::parse_desktop_latex(&format!("{prefix}{}", input.name)).map(|math| (math, false))
        };
        match result {
            Ok((math, template)) => {
                self.canvas_input.command_input = None;
                self.canvas_input.command_completion.clear_candidates();
                self.canvas_input.command_error = None;
                self.canvas_input.expects_latex_group = template;
                if template {
                    self.document.editor.insert_template(&math);
                } else {
                    self.document.editor.insert_math(&math);
                }
                self.mark_canvas_changed();
                true
            }
            Err(msg) => {
                self.canvas_input.command_error = Some(msg.clone());
                self.status = msg.into();
                false
            }
        }
    }

    /// Closes the inline `\command` popup and clears any associated command error.
    pub(in crate::app) fn dismiss_command_input(&mut self) {
        if self.canvas_input.command_input.take().is_some() {
            self.navigation.menu_navigation.reset();
        }
        self.canvas_input.command_completion.clear_candidates();
        self.clear_command_error();
    }

    /// Clears `command_error` and removes it from the status bar if it is still displayed.
    pub(in crate::app) fn clear_command_error(&mut self) {
        if let Some(error) = self.canvas_input.command_error.take() {
            if self.status == error.clone().into() {
                self.status.clear();
            }
        }
    }

    /// Updates catalog visibility after a direct edit of the command buffer.
    pub(super) fn sync_command_suggestions_on_edit(input: &mut commands::Input) {
        input.suggestions_open = completion::should_auto_open_canvas_suggestions(input);
    }

    /// Resolves currently open canvas suggestions for key handling and menu ownership.
    pub(super) fn command_suggestions(&mut self) -> Option<Suggestions> {
        let input = self
            .canvas_input
            .command_input
            .as_ref()
            .filter(|input| input.suggestions_open)?;
        self.canvas_input
            .command_completion
            .resolve_canvas_suggestions(input)
    }

    fn has_command_suggestions(&mut self) -> bool {
        self.command_suggestions()
            .is_some_and(|(_, candidates)| !candidates.is_empty())
    }

    fn reopen_command_suggestions(&mut self) {
        let Some(input) = &mut self.canvas_input.command_input else {
            return;
        };
        let has_candidates = self
            .canvas_input
            .command_completion
            .resolve_suggestions(&input.name, input.cursor, input.has_implicit_backslash())
            .is_some_and(|(_, candidates)| !candidates.is_empty());
        if has_candidates {
            input.suggestions_open = true;
            input.selected = 0;
            input.needs_scroll = true;
            self.clear_command_error();
        }
    }

    fn move_command_selection(&mut self, key: egui::Key) {
        let Some((_, candidates)) = self.command_suggestions() else {
            return;
        };
        if let Some(input) = &mut self.canvas_input.command_input {
            if cycle_selection(
                &mut input.selected,
                &mut input.needs_scroll,
                candidates.len(),
                key,
            ) {
                self.clear_command_error();
            }
        }
    }

    fn apply_selected_command_suggestion(&mut self) -> bool {
        let Some((token, candidates)) = self.command_suggestions() else {
            return false;
        };
        let Some(input) = &mut self.canvas_input.command_input else {
            return false;
        };
        let Some(&command) = candidates
            .get(input.selected)
            .or_else(|| candidates.first())
        else {
            return false;
        };
        input.apply_snippet(&token, command);
        self.canvas_input.command_completion.clear_candidates();
        self.clear_command_error();
        true
    }

    fn jump_command_placeholder(&mut self, direction: PlaceholderNavDirection) -> bool {
        let Some(input) = &mut self.canvas_input.command_input else {
            return false;
        };
        let prior_cursor = input.cursor;
        input.clamp_cursor();
        if let Some(target) = direction.empty_placeholder(&input.name, input.cursor) {
            input.cursor = target;
            input.sync_cursor = true;
            close_command_suggestions_if_off_token(input);
        }
        if input.cursor != prior_cursor {
            self.canvas_input.command_completion.clear_candidates();
        }
        true
    }

    fn prepare_command_edit(
        &mut self,
        ui: &mut egui::Ui,
        cmd_id: egui::Id,
        canvas_id: egui::Id,
    ) -> Option<CommandEditIntent> {
        use egui::{Key, Modifiers};

        let keys = COMMAND_KEYS.intercept(ui, cmd_id, &mut self.canvas_input.command_completion);
        if keys.reopen {
            self.reopen_command_suggestions();
        }
        if keys.reopen || keys.tab {
            ui.memory_mut(|mem| mem.request_focus(cmd_id));
            ui.ctx().request_repaint();
        }
        if keys::consume_enter(ui) {
            let committed = !self.apply_selected_command_suggestion() && self.commit_command();
            ui.memory_mut(|mem| mem.request_focus(if committed { canvas_id } else { cmd_id }));
            ui.ctx().request_repaint();
            if committed {
                return None;
            }
        }
        if self
            .canvas_input
            .command_input
            .as_ref()
            .is_some_and(|input| input.name.is_empty())
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Backspace))
        {
            self.dismiss_command_input();
            ui.memory_mut(|mem| mem.request_focus(canvas_id));
            return None;
        }
        if let Some(direction) = keys::consume_placeholder_nav_key(ui) {
            self.jump_command_placeholder(direction);
            ui.memory_mut(|mem| mem.request_focus(cmd_id));
            ui.ctx().request_repaint();
        }
        let (down, up) = ui.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::ArrowDown),
                input.consume_key(Modifiers::NONE, Key::ArrowUp),
            )
        });
        if down || up {
            self.move_command_selection(if down { Key::ArrowDown } else { Key::ArrowUp });
        }
        if self
            .canvas_input
            .command_input
            .as_ref()
            .is_some_and(|input| input.suggestions_open && input.is_alphabetic_prefix())
        {
            ui.input_mut(|input| {
                input.events.retain(|event| match event {
                    egui::Event::Text(text) => !text.chars().all(char::is_whitespace),
                    egui::Event::Key {
                        key: Key::Space, ..
                    } => false,
                    _ => true,
                });
            });
        }
        Some(classify_command_edit(
            ui,
            cmd_id,
            self.canvas_input.command_input.as_ref()?,
        ))
    }
}

#[derive(Default)]
struct CommandEditIntent {
    had_paste: bool,
    had_typing_or_delete: bool,
}

fn classify_command_edit(
    ui: &mut egui::Ui,
    cmd_id: egui::Id,
    command: &commands::Input,
) -> CommandEditIntent {
    let paste_at_start = if command.sync_cursor {
        command.cursor == 0
    } else {
        egui::TextEdit::load_state(ui.ctx(), cmd_id)
            .and_then(|state| state.cursor.char_range())
            .map_or(command.cursor == 0, |range| {
                usize::from(range.primary.index.min(range.secondary.index)) == 0
            })
    };
    ui.input_mut(|input| {
        let mut intent = CommandEditIntent::default();
        for event in &mut input.events {
            match event {
                egui::Event::Paste(text) => {
                    intent.had_paste = true;
                    if paste_at_start && text.starts_with('\\') {
                        text.remove(0);
                    }
                }
                egui::Event::Text(_)
                | egui::Event::Ime(egui::ImeEvent::Commit(_))
                | egui::Event::Key {
                    key: egui::Key::Backspace | egui::Key::Delete,
                    pressed: true,
                    ..
                } => intent.had_typing_or_delete = true,
                _ => {}
            }
        }
        intent
    })
}

fn close_command_suggestions_if_off_token(input: &mut commands::Input) {
    if input.suggestions_open
        && completion::active_token(&input.name, input.cursor, input.has_implicit_backslash())
            .is_none()
    {
        input.suggestions_open = false;
    }
}
