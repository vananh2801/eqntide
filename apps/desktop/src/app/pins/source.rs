//! Source-editor pin selection, temporary commands, and undoable text replacement.

use super::{normalize, App, Placement};
use crate::{i18n::TextKey, settings::StartupFocus};
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
};
use std::{ops::Range, time::Instant};

/// Source range reserved for a picker insertion, including an optional temporary command.
pub(super) struct SourcePicker {
    range: Range<usize>,
    trigger: String,
    cursor: CCursorRange,
}

/// Text-edit history and cursor update applied before the source widget handles input.
pub(super) struct SourceEdit {
    before: String,
    before_cursor: CCursorRange,
    after_cursor: CCursorRange,
}

impl App {
    /// Exposes selection-validation errors without replacing source parse errors.
    pub(in crate::app) fn source_pin_error(&self) -> Option<&str> {
        self.pins.source_error.as_deref()
    }

    /// Clears pin validation feedback when the document is edited.
    pub(in crate::app) fn clear_source_pin_error(&mut self) {
        self.pins.source_error = None;
        if self
            .status
            .localized(self.persisted.language)
            .starts_with(self.tr(TextKey::PinsCannotPinPrefix))
        {
            self.status.clear();
        }
    }

    /// Identifies source-origin navigation even while its picker owns keyboard focus.
    pub(in crate::app) fn is_source_pin_context(&self) -> bool {
        self.pins.source.is_some() || self.navigation.active_editor_focus == StartupFocus::Latex
    }

    /// Reports whether the source widget must pause text editing for pin navigation.
    pub(in crate::app) fn is_source_pin_picker_open(&self) -> bool {
        self.pins.open && self.pins.source.is_some()
    }

    /// Returns the editor surface to restore after a pin operation.
    pub(super) fn pin_focus_target(&self) -> StartupFocus {
        if self.is_source_pin_context() {
            StartupFocus::Latex
        } else {
            StartupFocus::Canvas
        }
    }

    /// Resolves the selected source fragment for the footer's saved-formula indicator.
    pub(super) fn selected_source_pin_math(&self) -> Option<eqntide::mathml::MathNode> {
        let range = byte_range(&self.source.latex, self.pins.source_cursor?);
        if range.is_empty() {
            return None;
        }
        Self::parse_desktop_latex(&self.source.latex[range])
            .ok()
            .map(normalize)
    }

    /// Validates only the selected source fragment before saving its structured formula.
    pub(super) fn pin_source_selection(&mut self) {
        let cursor = self
            .pins
            .source_cursor
            .unwrap_or_else(|| CCursorRange::one(CCursor::new(0)));
        let range = byte_range(&self.source.latex, cursor);
        if range.is_empty() {
            self.start_source_picker(range, String::new(), cursor);
            return;
        }
        let source = &self.source.latex[range];
        let result = if source.trim().is_empty() {
            Err(self.tr(TextKey::PinsEmptySelection).to_owned())
        } else {
            Self::parse_desktop_latex(source)
        };
        match result {
            Ok(math) => {
                self.pins.source_error = None;
                self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
                self.save_pin_snapshot(normalize(math));
                if self.pins.pending.is_some() {
                    let index = char_byte(&self.source.latex, usize::from(cursor.primary.index));
                    self.start_source_picker(index..index, String::new(), cursor);
                }
            }
            Err(error) => {
                let message = self.tr_fmt(TextKey::PinsCannotPin, &[("error", &error)]);
                self.status = message.clone().into();
                self.pins.source_error = Some(message);
                self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
            }
        }
    }

    /// Replaces a source trigger verbatim, or removes it on cancellation.
    pub(super) fn finish_source_pin(&mut self, replacement: Option<String>) -> bool {
        let Some(source) = self.pins.source.take() else {
            return false;
        };
        let target = source.range;
        if self.source.latex.get(target.clone()) != Some(source.trigger.as_str()) {
            self.pins.open = false;
            self.status = TextKey::PinsSourceChanged.into();
            self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
            return true;
        }
        let original = self.source.latex.clone();
        let mut clean = original.clone();
        clean.replace_range(target.clone(), "");
        let before_cursor = CCursorRange::one(CCursor::new(clean[..target.start].chars().count()));
        let after_cursor = if let Some(text) = replacement.as_deref() {
            self.source.latex.replace_range(target.clone(), text);
            CCursorRange::one(CCursor::new(
                self.source.latex[..target.start + text.len()]
                    .chars()
                    .count(),
            ))
        } else if source.trigger.is_empty() {
            source.cursor
        } else {
            self.source.latex = clean.clone();
            before_cursor
        };
        let before = if replacement.is_some() {
            clean
        } else {
            original
        };
        if self.source.latex != before || !source.trigger.is_empty() {
            self.mark_source_changed(Instant::now());
        }
        self.pins.source_edit = Some(SourceEdit {
            before,
            before_cursor,
            after_cursor,
        });
        self.pins.open = false;
        self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
        true
    }

    /// Applies source insertion history so Ctrl+Z and Ctrl+Y use the normal TextEdit undoer.
    pub(in crate::app) fn apply_source_pin_edit(&mut self, context: &egui::Context) {
        let Some(edit) = self.pins.source_edit.take() else {
            return;
        };
        let source_id = Self::editor_focus_id(StartupFocus::Latex);
        let mut state = egui::TextEdit::load_state(context, source_id).unwrap_or_default();
        if edit.before != self.source.latex {
            let mut undoer = state.undoer();
            undoer.add_undo(&(edit.before_cursor, edit.before));
            undoer.add_undo(&(edit.after_cursor, self.source.latex.clone()));
            state.set_undoer(undoer);
        }
        state.cursor.set_char_range(Some(edit.after_cursor));
        state.store(context, source_id);
        context.memory_mut(|memory| memory.request_focus(source_id));
    }

    /// Captures source selection and opens the picker as soon as a typed pin command ends.
    pub(in crate::app) fn sync_source_pin_context(&mut self, ui: &egui::Ui, typed: bool) {
        if !ui.is_enabled()
            || self.office.busy
            || self.office.pending.is_some()
            || self.pins.source.is_some()
        {
            return;
        }
        let source_id = Self::editor_focus_id(StartupFocus::Latex);
        let Some(cursor) = egui::TextEdit::load_state(ui.ctx(), source_id)
            .and_then(|state| state.cursor.char_range())
        else {
            return;
        };
        self.pins.source_cursor = Some(cursor);
        if !typed || !ui.memory(|memory| memory.has_focus(source_id)) || !cursor.is_empty() {
            return;
        }
        let end = char_byte(&self.source.latex, usize::from(cursor.primary.index));
        let prefix = &self.source.latex[..end];
        let (length, digit) = if prefix.ends_with(r"\pin") {
            (4, None)
        } else if prefix.len() >= 5
            && prefix.as_bytes()[prefix.len() - 1].is_ascii_digit()
            && prefix[..prefix.len() - 1].ends_with(r"\pin")
        {
            (5, Some(prefix.as_bytes()[prefix.len() - 1] - b'0'))
        } else {
            return;
        };
        let range = end - length..end;
        let preceding_backslashes = prefix[..range.start]
            .bytes()
            .rev()
            .take_while(|&byte| byte == b'\\')
            .count();
        if preceding_backslashes % 2 == 1 {
            return;
        }
        let trigger = self.source.latex[range.clone()].to_owned();
        self.navigation.active_editor_focus = StartupFocus::Latex;
        self.pins.placement = Placement::Source;
        self.start_source_picker(range, trigger, cursor);
        if let Some(digit) = digit {
            self.pins.selected = (usize::from(digit) + 9) % 10;
            self.activate_pin(self.pins.selected);
        }
        ui.ctx().request_repaint();
    }

    /// Consumes the fixed pin shortcut in the source editor before TextEdit can reinterpret it.
    pub(in crate::app) fn handle_source_pin_shortcut(&mut self, ui: &egui::Ui) {
        if ui.is_enabled()
            && !self.pins.open
            && ui.memory(|memory| memory.has_focus(Self::editor_focus_id(StartupFocus::Latex)))
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::D))
        {
            self.sync_pin_availability(ui);
            self.navigation.active_editor_focus = StartupFocus::Latex;
            self.pin_selection_at_caret();
            ui.ctx().request_repaint();
        }
    }
}

impl App {
    /// Opens source pin navigation without treating the source text as a canvas command.
    fn start_source_picker(&mut self, range: Range<usize>, trigger: String, cursor: CCursorRange) {
        self.pins.source = Some(SourcePicker {
            range,
            trigger,
            cursor,
        });
        self.pins.disabled = false;
        self.open_pins();
        self.navigation.pending_focus_restore = None;
    }
}

fn char_byte(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(offset, _)| offset)
}

fn byte_range(text: &str, cursor: CCursorRange) -> Range<usize> {
    let first = usize::from(cursor.primary.index);
    let second = usize::from(cursor.secondary.index);
    char_byte(text, first.min(second))..char_byte(text, first.max(second))
}
