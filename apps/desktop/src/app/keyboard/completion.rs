//! Command input, completion popup, and commit behavior.

use super::*;
use crate::i18n::TextKey;

impl App {
    /// Routes key presses for the inline `\command` popup and resets brace scope on navigation.
    pub(in crate::app) fn handle_command_key(
        &mut self,
        key: egui::Key,
        modifiers: egui::Modifiers,
    ) -> bool {
        use egui::Key;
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
                if input.is_command_prefix() {
                    let count = commands::suggestions(&input.name).len();
                    if count > 0 {
                        input.selected = if key == Key::ArrowDown {
                            (input.selected + 1) % count
                        } else {
                            (input.selected + count - 1) % count
                        };
                        input.needs_scroll = true;
                        self.clear_command_error();
                    }
                }
                true
            }
            Key::Tab => {
                if input.is_command_prefix() {
                    if let Some(command) = commands::suggestions(&input.name).get(input.selected) {
                        input.set_name_end(command.name);
                        self.clear_command_error();
                    }
                }
                true
            }
            Key::Enter => {
                self.commit_command(true);
                true
            }
            Key::Escape => {
                self.dismiss_command_input();
                true
            }
            Key::Backspace => {
                if !input.backspace() {
                    self.command_input = None;
                }
                self.clear_command_error();
                true
            }
            Key::Delete => {
                input.delete();
                self.clear_command_error();
                true
            }
            Key::ArrowLeft => {
                input.move_left();
                true
            }
            Key::ArrowRight => {
                input.move_right();
                true
            }
            Key::Home => {
                input.move_home();
                true
            }
            Key::End => {
                input.move_end();
                true
            }
            _ => false,
        }
    }

    /// Renders the floating inline `\command` entry and autocomplete list near the caret.
    pub(in crate::app) fn draw_command_popup(&mut self, ui: &mut egui::Ui, anchor: Pos2) {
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
            self.dismiss_command_input();
            ui.memory_mut(|mem| mem.request_focus(canvas_id));
            return;
        }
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
            if paste_at_start {
                ui.input_mut(|input| {
                    for event in &mut input.events {
                        if let egui::Event::Paste(text) = event {
                            if text.starts_with('\\') {
                                text.remove(0);
                            }
                        }
                    }
                });
            }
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
            let enter_pressed = ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter)
            });
            if enter_pressed {
                if self.commit_command(true) {
                    ui.memory_mut(|mem| mem.request_focus(canvas_id));
                    ui.ctx().request_repaint();
                    return;
                }
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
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
                self.dismiss_command_input();
                ui.memory_mut(|mem| mem.request_focus(canvas_id));
                return;
            }
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
                if let Some(input) = &mut self.command_input {
                    if input.is_command_prefix() {
                        if let Some(command) =
                            commands::suggestions(&input.name).get(input.selected)
                        {
                            input.set_name_end(command.name);
                            self.clear_command_error();
                        }
                    }
                }
            }
            let has_suggestions = self.command_input.as_ref().is_some_and(|input| {
                input.is_command_prefix() && !commands::suggestions(&input.name).is_empty()
            });
            if has_suggestions {
                let down = ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                });
                let up = ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                });
                if down || up {
                    if let Some(input) = &mut self.command_input {
                        let count = commands::suggestions(&input.name).len();
                        if count > 0 {
                            input.selected = if down {
                                (input.selected + 1) % count
                            } else {
                                (input.selected + count - 1) % count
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
                .is_some_and(|input| input.is_alphabetic_prefix())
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
        let mut accept = None;
        let mut popup_edited = false;
        egui::Area::new(egui::Id::unique("canvas-command-popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(240.0);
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
                    let box_resp = egui::Frame::new()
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
                    let text_resp = box_resp.inner;
                    if input.needs_focus {
                        text_resp.request_focus();
                        input.needs_focus = false;
                    }
                    popup_edited = text_resp.changed();
                    if popup_edited {
                        input.selected = 0;
                        input.needs_scroll = true;
                    }
                    if let Some(state) = egui::TextEdit::load_state(ui.ctx(), cmd_id) {
                        if let Some(range) = state.cursor.char_range() {
                            input.cursor = usize::from(range.primary.index).min(input.char_len());
                        }
                    }

                    let selected = input.selected;
                    let scroll_to_selected = std::mem::take(&mut input.needs_scroll);
                    let is_prefix = input.is_command_prefix();
                    let candidates = if is_prefix {
                        commands::suggestions(&input.name)
                    } else {
                        Vec::new()
                    };
                    if is_prefix && candidates.is_empty() {
                        ui.label(self.tr(TextKey::CompletionNoMatches));
                    }
                    let mut render_candidates = |ui: &mut egui::Ui| {
                        for (index, command) in candidates.iter().enumerate() {
                            let is_selected = index == selected;
                            let item_text = format!(
                                "\\{}   {}",
                                command.name,
                                crate::i18n::palette_item_label(self.language, command.label)
                            );
                            let resp = crate::ui::widgets::with_selectable_style(
                                ui,
                                tokens,
                                is_selected,
                                |ui| ui.selectable_label(is_selected, item_text),
                            );
                            if is_selected && scroll_to_selected {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                accept = Some(index);
                            }
                        }
                    };
                    if candidates.len() > 8 {
                        crate::ui::scroll::show_styled_scroll_area(
                            ui,
                            tokens,
                            egui::ScrollArea::vertical()
                                .id_salt("canvas-command-suggestions")
                                .max_height(220.0)
                                .auto_shrink([false, true]),
                            |ui| render_candidates(ui),
                        );
                    } else {
                        render_candidates(ui);
                    }
                    if is_prefix {
                        ui.weak(self.tr(TextKey::CompletionSelectHint));
                    } else {
                        ui.weak(self.tr(TextKey::CompletionInsertHint));
                    }
                });
            });
        if popup_edited {
            self.clear_command_error();
        }
        if let Some(index) = accept {
            if let Some(input) = &mut self.command_input {
                input.selected = index;
            }
            if self.commit_command(true) {
                ui.memory_mut(|mem| mem.request_focus(canvas_id));
                ui.ctx().request_repaint();
            } else {
                ui.memory_mut(|mem| mem.request_focus(cmd_id));
                ui.ctx().request_repaint();
            }
        }
    }

    /// Inserts the highlighted suggestion or parses the raw command buffer into `editor`.
    pub(in crate::app) fn commit_command(&mut self, choose_suggestion: bool) -> bool {
        let Some(input) = &self.command_input else {
            return true;
        };
        if input.name.trim().is_empty() {
            self.dismiss_command_input();
            return true;
        }
        let command = if !input.is_command_prefix() {
            None
        } else if choose_suggestion {
            commands::suggestions(&input.name)
                .get(input.selected)
                .copied()
        } else {
            commands::exact(&input.name)
        };
        if let Some(command) =
            command.filter(|cmd| commands::is_argument_requiring_command(cmd.name))
        {
            let msg = commands::bare_command_error(command.name);
            if let Some(cmd_input) = self.command_input.as_mut() {
                cmd_input.set_name_end(command.name);
            }
            self.command_error = Some(msg.clone());
            self.status = msg;
            return false;
        }
        let result = if let Some(command) = command {
            palette::template(command.source).map(|math| (math, command.source.contains("#?")))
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
        self.menu_navigation.reset();
        self.command_input = None;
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
}
