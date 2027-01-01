//! Keyboard shortcut handling, canvas text/IME input, and inline LaTeX command popup.

use super::{completion::keys::placeholder_nav_direction, App, Intent, StartupFocus};
use crate::{commands, palette, theme};
use eframe::egui::{self, Color32};
use eqntide_editor::{Caret, Move};

mod completion;
mod menu_navigation;

pub(in crate::app) use menu_navigation::{MenuNavigation, MenuOwner};

impl App {
    /// Strips `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, and `Ctrl+W` key presses before `egui::TextEdit`
    /// handles them as Emacs/Readline deletions when focus is outside the Equation Canvas.
    pub(in crate::app) fn suppress_text_edit_readline_chords(&self, ctx: &egui::Context) {
        if self.shortcut_ui.shortcut_capture.is_some() {
            return;
        }
        let canvas_focused =
            ctx.memory(|mem| mem.has_focus(Self::editor_focus_id(StartupFocus::Canvas)));
        let command_input_focused = self.canvas_input.command_input.is_some()
            && ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input")));
        if canvas_focused && !command_input_focused {
            return;
        }
        let tikz_uncomment = self.is_tikz_code_input_focused(ctx)
            && !self.is_zone_nav_blocked(ctx)
            && !self.navigation.zone_nav.overlay_open;
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: key @ (egui::Key::H | egui::Key::K | egui::Key::U | egui::Key::W),
                        pressed: true,
                        modifiers,
                        ..
                    } if (modifiers.ctrl || modifiers.command)
                        && !(*key == egui::Key::U && tikz_uncomment && is_plain_ctrl(*modifiers))
                )
            });
        });
    }

    /// Processes keyboard, clipboard, IME, and text events while the equation canvas is focused.
    pub(in crate::app) fn handle_canvas_keyboard(&mut self, ui: &mut egui::Ui) {
        let pins_enabled = self.sync_pin_availability(ui);
        let events = ui.input(|input| input.events.clone());
        let before = self.document.editor.revision();
        for event in events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = &event
            {
                if pins_enabled && self.handle_pin_key(*key, *modifiers) {
                    continue;
                }
                if self.handle_command_key(*key, *modifiers) {
                    continue;
                }
            }
            match event {
                egui::Event::Copy => self.copy_selection_latex(ui.ctx()),
                egui::Event::Cut | egui::Event::Paste(_) if self.is_pin_picker_open() => {}
                egui::Event::Paste(text) if self.canvas_input.command_input.is_some() => {
                    if let Some(input) = &mut self.canvas_input.command_input {
                        let pasted = if input.cursor == 0 {
                            text.strip_prefix('\\').unwrap_or(&text)
                        } else {
                            &text
                        };
                        for character in pasted.chars() {
                            input.insert_char(character);
                        }
                        input.suggestions_open = false;
                    }
                    self.clear_command_error();
                    self.resolve_pin_command();
                    ui.input_mut(|input| {
                        input
                            .events
                            .retain(|event| !matches!(event, egui::Event::Paste(_)))
                    });
                }
                egui::Event::Cut => {
                    self.canvas_input.command_input = None;
                    self.canvas_input.latex_groups.clear();
                    self.canvas_input.expects_latex_group = false;
                    if self.document.editor.selected_math().is_some() {
                        self.copy_selection_latex(ui.ctx());
                        self.document.editor.delete(true);
                    }
                }
                egui::Event::Paste(text) => {
                    self.canvas_input.command_input = None;
                    self.canvas_input.latex_groups.clear();
                    self.canvas_input.expects_latex_group = false;
                    if self.is_caret_in_text() {
                        self.document.editor.insert_text(&text);
                    } else if text.trim_start().starts_with('<') {
                        match eqntide::service::decode_input_to_mathml(&text, "auto") {
                            Ok(math) => self.document.editor.insert_math(&math),
                            Err(err) => self.status = err.to_string().into(),
                        }
                    } else if text.contains('\\') {
                        if let Err(error) = self.insert_canvas_latex(&text) {
                            self.canvas_input.command_input =
                                Some(commands::Input::rejected_paste(text));
                            self.canvas_input.command_error = Some(error.clone());
                            self.status = error.into();
                        }
                    } else if text.contains('{') && text.contains('}') {
                        if self.insert_canvas_latex(&text).is_err() {
                            self.document.editor.insert_text(&text);
                        }
                    } else {
                        self.document.editor.insert_text(&text);
                    }
                }
                egui::Event::Text(text) => {
                    if self.canvas_input.ime.is_empty() {
                        self.handle_canvas_text(&text);
                    }
                }
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                    self.canvas_input.ime = text
                }
                egui::Event::WindowFocused(false) => self.canvas_input.ime.clear(),
                egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                    self.canvas_input.ime.clear();
                    self.handle_canvas_text(&text);
                }
                egui::Event::Ime(egui::ImeEvent::DeleteSurrounding {
                    before_chars,
                    after_chars,
                }) => {
                    for _ in 0..before_chars {
                        self.document.editor.delete(true);
                    }
                    for _ in 0..after_chars {
                        self.document.editor.delete(false);
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    use egui::Key;
                    if modifiers.command && !modifiers.alt && key == Key::Z {
                        if modifiers.shift {
                            self.document.editor.redo();
                        } else {
                            self.document.editor.undo();
                        }
                    } else if modifiers.command
                        && !modifiers.alt
                        && !modifiers.shift
                        && key == Key::Y
                    {
                        self.document.editor.redo();
                    } else if modifiers.command
                        && !modifiers.alt
                        && !modifiers.shift
                        && key == Key::A
                    {
                        self.document.editor.select_all();
                    } else if let Some(source) =
                        crate::shortcuts::ShortcutChord::from_egui_event(key, modifiers)
                            .filter(|chord| chord.is_valid_palette_chord())
                            .and_then(|chord| self.shortcut_ui.shortcuts.source_for(chord))
                    {
                        self.canvas_input.command_input = None;
                        self.canvas_input.latex_groups.clear();
                        self.canvas_input.expects_latex_group = false;
                        self.insert_template(source);
                    } else if let Some(direction) = placeholder_nav_direction(key, modifiers)
                        .filter(|_| self.canvas_input.ime.is_empty())
                    {
                        self.document
                            .editor
                            .move_caret(direction.into_move(), false);
                    } else if !modifiers.command && self.canvas_input.ime.is_empty() {
                        match key {
                            Key::ArrowLeft => {
                                self.document.editor.move_caret(Move::Left, modifiers.shift)
                            }
                            Key::ArrowRight => self
                                .document
                                .editor
                                .move_caret(Move::Right, modifiers.shift),
                            Key::ArrowUp => self.move_caret_vertically(false, modifiers.shift),
                            Key::ArrowDown => self.move_caret_vertically(true, modifiers.shift),
                            Key::Home => {
                                self.document.editor.move_caret(Move::Home, modifiers.shift)
                            }
                            Key::End => self.document.editor.move_caret(Move::End, modifiers.shift),
                            Key::Enter if !modifiers.alt => {
                                if !self.exit_text_run(self.document.editor.caret().node)
                                    && self.document.editor.insert_row_or_promote_fence()
                                {
                                    self.canvas_input.latex_groups.clear();
                                    self.canvas_input.expects_latex_group = false;
                                }
                            }
                            Key::Backspace => self.document.editor.delete(true),
                            Key::Delete => self.document.editor.delete(false),
                            Key::Escape => {
                                self.office.pending = Some(Intent::Close);
                                ui.ctx().input_mut(|input| {
                                    let _ = input.consume_key(modifiers, Key::Escape);
                                });
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if self.document.editor.revision() != before {
            self.mark_canvas_changed();
        }
    }

    /// Returns `true` when the caret is currently positioned inside an `<mtext>` run.
    pub(in crate::app) fn is_caret_in_text(&self) -> bool {
        self.document
            .editor
            .node(self.document.editor.caret().node)
            .is_some_and(|node| node.tag == "mtext")
    }

    /// Applies typed canvas characters, opening `\command` popups, scripts, fractions, or braces.
    pub(in crate::app) fn handle_canvas_text(&mut self, text: &str) {
        if self.handle_pin_text(text) {
            return;
        }
        for ch in text.chars() {
            if let Some(input) = &mut self.canvas_input.command_input {
                if ch.is_whitespace() && input.suggestions_open && input.is_alphabetic_prefix() {
                    continue;
                }
                input.insert_char(ch);
                Self::sync_command_suggestions_on_edit(input);
                self.clear_command_error();
                self.resolve_pin_command();
                continue;
            }
            if self.is_caret_in_text() {
                if !ch.is_control() {
                    self.document.editor.insert_text(&ch.to_string());
                }
                continue;
            }
            match ch {
                '\\' => {
                    self.canvas_input.expects_latex_group = false;
                    self.status.clear();
                    self.canvas_input.command_input = Some(commands::Input::opened());
                }
                '{' if self.canvas_input.expects_latex_group => {
                    self.canvas_input
                        .latex_groups
                        .push(self.document.editor.caret().node);
                    self.canvas_input.expects_latex_group = false;
                }
                '}' if self.document.editor.try_collapse_braced_ordinary_operator() => {
                    self.canvas_input.expects_latex_group = false;
                }
                '}' if !self.canvas_input.latex_groups.is_empty() => self.close_latex_group(),
                '^' | '_' | '/' => {
                    let source = match ch {
                        '^' => "^{#?}",
                        '_' => "_{#?}",
                        _ => r"\frac{#?}{#?}",
                    };
                    if let Ok(template) = palette::template(source) {
                        self.document
                            .editor
                            .insert_template_wrapping_previous(&template);
                        self.mark_canvas_changed();
                    }
                    if ch != '/' {
                        self.canvas_input.expects_latex_group = true;
                    }
                }
                ch if ch.is_whitespace() => {}
                _ => {
                    self.canvas_input.expects_latex_group = false;
                    self.document.editor.insert_text(&ch.to_string());
                }
            }
        }
    }

    /// Moves the caret outside the `<mtext>` node `id` if it points to a text run.
    pub(in crate::app) fn exit_text_run(&mut self, id: u64) -> bool {
        if !self
            .document
            .editor
            .node(id)
            .is_some_and(|node| node.tag == "mtext")
        {
            return false;
        }
        let Some(mut path) = self.document.editor.path(id) else {
            return false;
        };
        while let Some(index) = path.pop() {
            let Some(parent_id) = self.document.editor.id_at_path(&path) else {
                return false;
            };
            if self
                .document
                .editor
                .node(parent_id)
                .is_some_and(|node| node.is_row())
            {
                self.document.editor.set_caret(
                    Caret {
                        node: parent_id,
                        offset: index + 1,
                    },
                    false,
                );
                if self.canvas_input.latex_groups.last() == Some(&id) {
                    self.canvas_input.latex_groups.pop();
                }
                self.canvas_input.expects_latex_group = false;
                return true;
            }
        }
        false
    }

    /// Advances or exits the enclosing `{...}` scope captured on the canvas.
    pub(in crate::app) fn close_latex_group(&mut self) {
        let Some(start) = self.canvas_input.latex_groups.pop() else {
            return;
        };
        if self.exit_text_run(start) {
            return;
        }
        let Some(mut path) = self.document.editor.path(start) else {
            return;
        };
        while let Some(index) = path.pop() {
            let Some(parent_id) = self.document.editor.id_at_path(&path) else {
                return;
            };
            let Some(parent) = self.document.editor.node(parent_id) else {
                return;
            };
            if !matches!(
                parent.tag.as_str(),
                "mfrac"
                    | "mroot"
                    | "msqrt"
                    | "msub"
                    | "msup"
                    | "msubsup"
                    | "munder"
                    | "mover"
                    | "munderover"
            ) {
                continue;
            }
            if parent.tag == "mfrac" && index == 0 {
                if let Some(denom) = parent.children.get(1) {
                    self.canvas_input.expects_latex_group = true;
                    self.document.editor.set_caret(
                        Caret {
                            node: denom.id,
                            offset: 0,
                        },
                        false,
                    );
                }
                return;
            }
            while let Some(index) = path.pop() {
                let Some(id) = self.document.editor.id_at_path(&path) else {
                    return;
                };
                if self
                    .document
                    .editor
                    .node(id)
                    .is_some_and(|node| node.is_row())
                {
                    self.document.editor.set_caret(
                        Caret {
                            node: id,
                            offset: index + 1,
                        },
                        false,
                    );
                    return;
                }
            }
            return;
        }
    }
}

/// Returns whether only the physical Control modifier is active.
pub(super) fn is_plain_ctrl(modifiers: egui::Modifiers) -> bool {
    modifiers.ctrl && !modifiers.alt && !modifiers.shift && !modifiers.mac_cmd
}
