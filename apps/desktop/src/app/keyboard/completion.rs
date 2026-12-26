//! Command input, completion popup, and commit behavior.

use super::*;
use crate::i18n::TextKey;
use std::sync::Arc;

impl App {
    /// Routes key presses for the inline `\command` popup and resets brace scope on navigation.
    pub(in crate::app) fn handle_command_key(
        &mut self,
        key: egui::Key,
        modifiers: egui::Modifiers,
    ) -> bool {
        use egui::Key;
        if self.command_input.is_some()
            && modifiers.ctrl
            && !modifiers.alt
            && !modifiers.shift
            && key == Key::Space
        {
            if let Some(input) = &mut self.command_input {
                if Self::try_reopen_command_suggestions(input) {
                    self.clear_command_error();
                }
            }
            return true;
        }
        if let Some(direction) = super::placeholder_nav_direction(key, modifiers) {
            if let Some(input) = &mut self.command_input {
                Self::jump_command_placeholder(input, direction.is_previous());
                return true;
            }
        }
        if modifiers.command {
            if key == Key::Z && self.command_input.is_some() {
                self.dismiss_command_input();
                self.latex_groups.clear();
                self.expects_latex_group = false;
                return true;
            }
            if !matches!(key, Key::S | Key::C) {
                self.dismiss_command_input();
                self.latex_groups.clear();
                self.expects_latex_group = false;
            }
            return false;
        }
        let Some(input) = &mut self.command_input else {
            if matches!(
                key,
                Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::ArrowUp
                    | Key::ArrowDown
                    | Key::Home
                    | Key::End
            ) {
                self.latex_groups.clear();
                self.expects_latex_group = false;
            }
            return false;
        };
        match key {
            Key::ArrowDown | Key::ArrowUp => {
                if let Some((_, candidates)) = Self::active_command_candidates(input) {
                    let count = candidates.len();
                    let selected = input.selected.min(count - 1);
                    input.selected = if key == Key::ArrowDown {
                        (selected + 1) % count
                    } else {
                        (selected + count - 1) % count
                    };
                    input.needs_scroll = true;
                    self.clear_command_error();
                }
                true
            }
            Key::Tab => true,
            Key::Enter => {
                if !self.apply_selected_command_suggestion(None) {
                    self.commit_command(false);
                }
                true
            }
            Key::Escape => {
                if Self::has_active_command_candidates(input, None) {
                    input.suggestions_open = false;
                } else {
                    self.dismiss_command_input();
                }
                true
            }
            Key::Backspace => {
                if !input.backspace() {
                    self.command_input = None;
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
            Key::ArrowLeft => {
                input.move_left();
                Self::close_command_suggestions_if_off_token(input);
                true
            }
            Key::ArrowRight => {
                input.move_right();
                Self::close_command_suggestions_if_off_token(input);
                true
            }
            Key::Home => {
                input.move_home();
                Self::close_command_suggestions_if_off_token(input);
                true
            }
            Key::End => {
                input.move_end();
                Self::close_command_suggestions_if_off_token(input);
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
        if self.command_input.is_none() {
            return;
        }
        let cmd_id = egui::Id::unique("canvas-command-input");
        let canvas_id = egui::Id::unique("equation-canvas");
        let has_input_focus = ui.memory(|mem| mem.has_focus(cmd_id));
        let escape_blurred_new_input = ui.memory(|mem| mem.focused().is_none())
            && self
                .command_input
                .as_ref()
                .is_some_and(|input| !input.needs_focus);
        if (has_input_focus || escape_blurred_new_input)
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            let list_open = self
                .command_input
                .as_ref()
                .is_some_and(|input| Self::has_active_command_candidates(input, None));
            if list_open {
                if let Some(input) = &mut self.command_input {
                    input.suggestions_open = false;
                }
                Self::clear_cached_open_token(ui.ctx());
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            } else {
                Self::clear_cached_open_token(ui.ctx());
                self.dismiss_command_input();
                ui.memory_mut(|mem| mem.request_focus(canvas_id));
                return;
            }
        }
        let mut had_paste = false;
        let mut had_typing_or_delete = false;
        let mut ctrl_space_reopened = false;
        let mut cached_entry = None;
        if has_input_focus {
            let paste_at_start = egui::TextEdit::load_state(ui.ctx(), cmd_id)
                .and_then(|state| state.cursor.char_range())
                .map_or_else(
                    || {
                        self.command_input
                            .as_ref()
                            .is_some_and(|input| input.cursor == 0)
                    },
                    |range| usize::from(range.primary.index.min(range.secondary.index)) == 0,
                );
            ui.input_mut(|input| {
                for event in &mut input.events {
                    match event {
                        egui::Event::Paste(text) => {
                            had_paste = true;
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
                        } => {
                            had_typing_or_delete = true;
                        }
                        _ => {}
                    }
                }
            });
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    cmd_id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
                // Clear any focus_direction queued by begin_pass before frame-1 filter took effect.
                mem.move_focus(egui::FocusDirection::None);
            });
            let ctrl_space_pressed = ui.input_mut(|input| {
                let mut matched = false;
                input.events.retain(|event| {
                    let is_ctrl_space = matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Space,
                            pressed: true,
                            modifiers,
                            ..
                        } if modifiers.ctrl && !modifiers.alt && !modifiers.shift
                    );
                    if is_ctrl_space {
                        matched = true;
                        false
                    } else {
                        true
                    }
                });
                if matched {
                    input
                        .events
                        .retain(|event| !matches!(event, egui::Event::Text(text) if text == " "));
                }
                matched
            });
            if ctrl_space_pressed {
                if let Some(input) = &mut self.command_input {
                    if Self::try_reopen_command_suggestions(input) {
                        self.clear_command_error();
                        Self::clear_cached_open_token(ui.ctx());
                        ctrl_space_reopened = true;
                    }
                }
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            }
            cached_entry = Self::cached_open_token_entry(ui.ctx(), &self.command_input);
            let enter_pressed = ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter)
            });
            if enter_pressed {
                if self.apply_selected_command_suggestion_with_entry(None, cached_entry.as_ref()) {
                    Self::clear_cached_open_token(ui.ctx());
                    cached_entry = None;
                    ui.memory_mut(|mem| mem.request_focus(cmd_id));
                    ui.ctx().request_repaint();
                } else if self.commit_command(false) {
                    Self::clear_cached_open_token(ui.ctx());
                    ui.memory_mut(|mem| mem.request_focus(canvas_id));
                    ui.ctx().request_repaint();
                    return;
                } else {
                    ui.memory_mut(|mem| mem.request_focus(cmd_id));
                    ui.ctx().request_repaint();
                }
            }
            let buffer_empty = self
                .command_input
                .as_ref()
                .is_some_and(|input| input.name.is_empty());
            if buffer_empty
                && ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                })
            {
                Self::clear_cached_open_token(ui.ctx());
                self.dismiss_command_input();
                ui.memory_mut(|mem| mem.request_focus(canvas_id));
                return;
            }
            let swallowed_tab = ui.input_mut(|input| {
                // Match Shift+Tab before Tab because egui ignores extra Shift in NONE.
                let shift_tab = input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                let plain_tab = input.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Text(text) if text == "\t"));
                shift_tab || plain_tab
            });
            if swallowed_tab {
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            }
            if let Some(direction) = super::consume_placeholder_nav_key(ui) {
                let mut cursor_moved = false;
                if let Some(input) = &mut self.command_input {
                    if let Some(slot_chars) =
                        Self::jump_command_placeholder(input, direction.is_previous())
                    {
                        let mut state =
                            egui::TextEdit::load_state(ui.ctx(), cmd_id).unwrap_or_default();
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(slot_chars),
                            )));
                        state.store(ui.ctx(), cmd_id);
                        cursor_moved = true;
                    }
                }
                if cursor_moved {
                    Self::clear_cached_open_token(ui.ctx());
                    cached_entry = None;
                }
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            }
            let has_suggestions = cached_entry.as_ref().map_or_else(
                || {
                    self.command_input
                        .as_ref()
                        .is_some_and(|input| Self::has_active_command_candidates(input, None))
                },
                |(_, cands)| !cands.is_empty(),
            );
            let down = ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
            let up =
                ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
            if has_suggestions && (down || up) {
                if let Some(input) = &mut self.command_input {
                    let resolved = cached_entry
                        .as_ref()
                        .map(|(tok, cands)| (tok.clone(), Arc::clone(cands)))
                        .or_else(|| Self::resolve_open_candidates(ui.ctx(), input, false));
                    if let Some((tok, candidates)) = resolved {
                        cached_entry = Some((tok, Arc::clone(&candidates)));
                        if !candidates.is_empty() {
                            let count = candidates.len();
                            let selected = input.selected.min(count - 1);
                            input.selected = if down {
                                (selected + 1) % count
                            } else {
                                (selected + count - 1) % count
                            };
                            input.needs_scroll = true;
                            self.clear_command_error();
                        }
                    }
                }
            }
            if self
                .command_input
                .as_ref()
                .is_some_and(|input| input.suggestions_open && input.is_alphabetic_prefix())
            {
                ui.input_mut(|input| {
                    input.events.retain(|event| match event {
                        egui::Event::Text(text) => !text.chars().all(char::is_whitespace),
                        egui::Event::Key {
                            key: egui::Key::Space,
                            ..
                        } => false,
                        _ => true,
                    });
                });
            }
        }

        let tokens = self.theme_tokens(ui);
        let language = self.language;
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
        let row_height = crate::ui::scroll::button_row_height(ui);
        let list_max_height =
            crate::ui::popup::latex_popup_list_max_height(row_height, outer_spacing_y);
        let hint_height = ui.text_style_height(&egui::TextStyle::Body);
        let max_inner_height = textbox_frame_height
            + outer_spacing_y
            + list_max_height
            + outer_spacing_y
            + hint_height;
        let max_height = max_inner_height + margin.y;
        let textbox_center_offset = popup_frame.total_margin().top + textbox_frame_height * 0.5;
        let width = crate::ui::popup::latex_popup_width(bounds, margin);
        let anchor = {
            let Some(input) = &mut self.command_input else {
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
                let Some(input) = &mut self.command_input else {
                    return;
                };
                if input.sync_cursor {
                    let mut state =
                        egui::TextEdit::load_state(ui.ctx(), cmd_id).unwrap_or_default();
                    let ccursor = egui::text::CCursor::new(input.cursor.min(input.char_len()));
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
                    state.store(ui.ctx(), cmd_id);
                    input.sync_cursor = false;
                }
                let box_resp =
                    egui::Frame::new()
                        .fill(tokens.control_bg)
                        .corner_radius(theme::CONTROL_CORNER_RADIUS)
                        .stroke(egui::Stroke::NONE)
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let prefix_resp = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new("\\").monospace().color(tokens.accent),
                                    )
                                    .sense(egui::Sense::click()),
                                );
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
                                if prefix_resp.clicked() {
                                    let mut state = egui::TextEdit::load_state(ui.ctx(), cmd_id)
                                        .unwrap_or_default();
                                    state.cursor.set_char_range(Some(
                                        egui::text::CCursorRange::one(egui::text::CCursor::new(0)),
                                    ));
                                    state.store(ui.ctx(), cmd_id);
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
                    cached_entry = None;
                    input.selected = 0;
                    input.needs_scroll = true;
                    if had_paste {
                        input.suggestions_open = false;
                    } else if had_typing_or_delete {
                        Self::sync_command_suggestions_on_edit(input);
                    } else {
                        Self::close_command_suggestions_if_off_token(input);
                    }
                } else if ctrl_space_reopened {
                    cached_entry = None;
                } else {
                    cached_entry = cached_entry
                        .filter(|(tok, _)| {
                            input.suggestions_open
                                && Self::is_cursor_inside_token(&input.name, input.cursor, tok)
                        })
                        .or_else(|| Self::cached_open_entry(ui.ctx(), input));
                    if cached_entry.is_none() {
                        Self::close_command_suggestions_if_off_token(input);
                    }
                }

                let scroll_to_selected = std::mem::take(&mut input.needs_scroll);
                let resolved = if !input.suggestions_open {
                    Self::clear_cached_open_token(ui.ctx());
                    None
                } else {
                    cached_entry.take().or_else(|| {
                        Self::resolve_open_candidates(
                            ui.ctx(),
                            input,
                            popup_edited || ctrl_space_reopened,
                        )
                    })
                };
                let (active_token, candidates) = match resolved {
                    Some((tok, cands)) => (Some(tok), cands),
                    None => (None, Arc::new(Vec::new())),
                };
                if input.suggestions_open && active_token.is_some() && candidates.is_empty() {
                    ui.add(egui::Label::new(no_matches_text).truncate());
                }
                let selected = candidates
                    .len()
                    .checked_sub(1)
                    .map_or(0, |max_idx| input.selected.min(max_idx));
                let is_tall = candidates.len() > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS;
                let mut render_row = |ui: &mut egui::Ui,
                                      index: usize,
                                      command: commands::Command,
                                      row_width: f32| {
                    let resp = crate::ui::popup::latex_suggestion_row(
                        ui,
                        tokens,
                        index == selected,
                        row_width,
                        row_height,
                        command.name,
                        crate::i18n::palette_item_label(language, command.label),
                    );
                    if resp.clicked() {
                        if let Some(tok) = active_token.as_ref() {
                            accept = Some((tok.clone(), command));
                        }
                    }
                    resp
                };
                if is_tall {
                    let scroll_row_width = crate::ui::popup::latex_popup_row_width(width, true);
                    crate::ui::scroll::show_styled_scroll_rows(
                        ui,
                        tokens,
                        egui::ScrollArea::vertical()
                            .id_salt("canvas-command-suggestions")
                            .min_scrolled_height(list_max_height)
                            .max_height(list_max_height)
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .auto_shrink([false, false]),
                        row_height,
                        candidates.len(),
                        |ui, row_range| {
                            let row_width = scroll_row_width.min(ui.available_width()).max(1.0);
                            ui.set_max_width(row_width);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            if scroll_to_selected {
                                crate::ui::scroll::scroll_to_virtual_row(
                                    ui,
                                    row_range.start,
                                    selected,
                                    row_height,
                                );
                            }
                            for index in row_range {
                                render_row(ui, index, candidates[index], row_width);
                            }
                        },
                    );
                } else if !candidates.is_empty() {
                    let row_width = crate::ui::popup::latex_popup_row_width(width, false)
                        .min(ui.available_width())
                        .max(1.0);
                    for (index, &command) in candidates.iter().enumerate() {
                        render_row(ui, index, command, row_width);
                    }
                }
                let hint = if !candidates.is_empty() {
                    select_hint
                } else {
                    insert_hint
                };
                ui.add(egui::Label::new(egui::RichText::new(hint).weak()).truncate());
            });
        });
        #[cfg(test)]
        if let Some(input) = &mut self.command_input {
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
            if let Some(input) = &mut self.command_input {
                input.apply_snippet(&token, command);
                self.clear_command_error();
            }
            Self::clear_cached_open_token(ui.ctx());
            ui.memory_mut(|mem| mem.request_focus(cmd_id));
            ui.ctx().request_repaint();
        }
    }

    /// Commits empty structural templates or parses the full buffered expression into `editor`.
    pub(in crate::app) fn commit_command(&mut self, _choose_suggestion: bool) -> bool {
        let Some(input) = &self.command_input else {
            return true;
        };
        if input.name.trim().is_empty() {
            self.dismiss_command_input();
            return true;
        }
        let result = if let Some(command) = commands::match_empty_structural_template(&input.name) {
            palette::template(command.source).map(|math| (math, true))
        } else {
            Self::parse_desktop_latex(&format!("\\{}", input.name)).map(|math| (math, false))
        };
        match result {
            Ok((math, template)) => {
                self.command_input = None;
                self.command_error = None;
                self.expects_latex_group = template;
                if template {
                    self.editor.insert_template(&math);
                } else {
                    self.editor.insert_math(&math);
                }
                self.mark_canvas_changed();
                true
            }
            Err(msg) => {
                self.command_error = Some(msg.clone());
                self.status = msg;
                false
            }
        }
    }

    /// Closes the inline `\command` popup and clears any associated command error.
    pub(in crate::app) fn dismiss_command_input(&mut self) {
        if self.command_input.take().is_some() {
            self.menu_navigation.reset();
        }
        self.clear_command_error();
    }

    /// Clears `command_error` and removes it from the status bar if it is still displayed.
    pub(in crate::app) fn clear_command_error(&mut self) {
        if let Some(error) = self.command_error.take() {
            if self.status == error {
                self.status.clear();
            }
        }
    }

    pub(super) fn sync_command_suggestions_on_edit(input: &mut commands::Input) {
        input.suggestions_open = Self::should_auto_open_suggestions(input);
    }

    fn jump_command_placeholder(input: &mut commands::Input, backwards: bool) -> Option<usize> {
        input.clamp_cursor();
        let target = if backwards {
            commands::previous_empty_placeholder(&input.name, input.cursor)
        } else {
            commands::next_empty_placeholder(&input.name, input.cursor)
        }?;
        input.cursor = target;
        input.sync_cursor = true;
        Self::close_command_suggestions_if_off_token(input);
        Some(target)
    }

    fn close_command_suggestions_if_off_token(input: &mut commands::Input) {
        if input.suggestions_open && !Self::is_non_pin_active_token(input) {
            input.suggestions_open = false;
        }
    }

    fn is_non_pin_active_token(input: &commands::Input) -> bool {
        input
            .active_token()
            .is_some_and(|tok| !(tok.is_leading && input.name == "pin"))
    }

    fn should_auto_open_suggestions(input: &commands::Input) -> bool {
        let Some(token) = input.active_token() else {
            return false;
        };
        if token.is_leading && input.name == "pin" {
            return false;
        }
        let after = &input.name[token.end_byte..];
        if !input.suggestions_open
            && after
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphanumeric())
        {
            return false;
        }
        if token.prefix.contains('{') && after.starts_with('}') {
            return false;
        }
        if token.prefix.ends_with('}') || token.prefix.ends_with(')') {
            let candidates = commands::suggestions_for_token(&token, !token.is_leading);
            if candidates.len() == 1
                && commands::expand_snippet(candidates[0].source, token.is_leading).text
                    == token.prefix
            {
                return false;
            }
        }
        true
    }

    fn try_reopen_command_suggestions(input: &mut commands::Input) -> bool {
        let Some(token) = input.active_token() else {
            return false;
        };
        if token.is_leading && input.name == "pin" {
            return false;
        }
        if commands::has_any_suggestion_for_token(&token, !token.is_leading) {
            input.suggestions_open = true;
            input.selected = 0;
            input.needs_scroll = true;
            true
        } else {
            false
        }
    }

    fn has_active_command_candidates(
        input: &commands::Input,
        cached_token: Option<&commands::ActiveToken>,
    ) -> bool {
        if !input.suggestions_open {
            return false;
        }
        let Some(token) = cached_token.cloned().or_else(|| input.active_token()) else {
            return false;
        };
        if token.is_leading && input.name == "pin" {
            return false;
        }
        commands::has_any_suggestion_for_token(&token, !token.is_leading)
    }

    fn active_command_candidates(
        input: &commands::Input,
    ) -> Option<(commands::ActiveToken, Vec<commands::Command>)> {
        if !input.suggestions_open {
            return None;
        }
        let token = input.active_token()?;
        if token.is_leading && input.name == "pin" {
            return None;
        }
        let candidates = commands::suggestions_for_token(&token, !token.is_leading);
        if candidates.is_empty() {
            return None;
        }
        Some((token, candidates))
    }

    fn apply_selected_command_suggestion(&mut self, index: Option<usize>) -> bool {
        self.apply_selected_command_suggestion_with_entry(index, None)
    }

    fn apply_selected_command_suggestion_with_entry(
        &mut self,
        index: Option<usize>,
        cached_entry: Option<&(commands::ActiveToken, Arc<Vec<commands::Command>>)>,
    ) -> bool {
        let Some(input) = &mut self.command_input else {
            return false;
        };
        let owned;
        let (token, candidates) = if let Some((tok, cands)) = cached_entry {
            if !input.suggestions_open || cands.is_empty() {
                return false;
            }
            (tok, cands.as_slice())
        } else {
            let Some((tok, cands)) = Self::active_command_candidates(input) else {
                return false;
            };
            owned = (tok, cands);
            (&owned.0, owned.1.as_slice())
        };
        let chosen = index.unwrap_or(input.selected);
        let Some(&command) = candidates.get(chosen).or_else(|| candidates.first()) else {
            return false;
        };
        input.apply_snippet(token, command);
        self.clear_command_error();
        true
    }

    fn cached_open_token_entry(
        ctx: &egui::Context,
        command_input: &Option<commands::Input>,
    ) -> Option<(commands::ActiveToken, Arc<Vec<commands::Command>>)> {
        let input = command_input.as_ref().filter(|inp| inp.suggestions_open)?;
        Self::cached_open_entry(ctx, input)
    }

    fn cached_open_entry(
        ctx: &egui::Context,
        input: &commands::Input,
    ) -> Option<(commands::ActiveToken, Arc<Vec<commands::Command>>)> {
        let entry = ctx.data(|data| {
            data.get_temp::<CachedCommandToken>(egui::Id::unique("canvas-command-open-token"))
        })?;
        if entry.name == input.name
            && entry.token.replace_end_byte <= input.name.len()
            && input.name.is_char_boundary(entry.token.replace_end_byte)
            && Self::is_cursor_inside_token(&input.name, input.cursor, &entry.token)
        {
            Some((entry.token, entry.candidates))
        } else {
            None
        }
    }

    fn resolve_open_candidates(
        ctx: &egui::Context,
        input: &commands::Input,
        force_refresh: bool,
    ) -> Option<(commands::ActiveToken, Arc<Vec<commands::Command>>)> {
        if !input.suggestions_open {
            Self::clear_cached_open_token(ctx);
            return None;
        }
        if !force_refresh {
            if let Some(hit) = Self::cached_open_entry(ctx, input) {
                return Some(hit);
            }
        }
        let Some(token) = input.active_token() else {
            Self::clear_cached_open_token(ctx);
            return None;
        };
        if token.is_leading && input.name == "pin" {
            Self::clear_cached_open_token(ctx);
            return None;
        }
        let candidates = Arc::new(commands::suggestions_for_token(&token, !token.is_leading));
        Self::store_cached_open_token(ctx, &input.name, &token, &candidates);
        Some((token, candidates))
    }

    fn store_cached_open_token(
        ctx: &egui::Context,
        name: &str,
        token: &commands::ActiveToken,
        candidates: &Arc<Vec<commands::Command>>,
    ) {
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("canvas-command-open-token"),
                CachedCommandToken {
                    name: name.to_owned(),
                    token: token.clone(),
                    candidates: Arc::clone(candidates),
                },
            );
        });
    }

    fn clear_cached_open_token(ctx: &egui::Context) {
        ctx.data_mut(|data| {
            data.remove::<CachedCommandToken>(egui::Id::unique("canvas-command-open-token"));
        });
    }

    fn is_cursor_inside_token(
        text: &str,
        cursor_chars: usize,
        token: &commands::ActiveToken,
    ) -> bool {
        let cursor_byte = char_to_byte(text, cursor_chars);
        if token.start_byte > 0 {
            cursor_byte > token.start_byte && cursor_byte <= token.end_byte
        } else {
            cursor_byte <= token.end_byte
        }
    }
}

#[derive(Clone)]
struct CachedCommandToken {
    name: String,
    token: commands::ActiveToken,
    candidates: Arc<Vec<commands::Command>>,
}

fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(byte_idx, _)| byte_idx)
}
