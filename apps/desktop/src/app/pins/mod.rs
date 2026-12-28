//! Pinned selection actions and keyboard navigation.
//!
//! Active selection --> stable slots --> picker --> active editor insertion

mod confirmation;
mod placement;
mod popup;
mod previews;
mod selection_drag;
mod source;
mod store;
mod view;

use super::App;
use crate::i18n::TextKey;
use crate::shortcuts::{ShortcutChord, PIN_SELECTION_SHORTCUT};
use eframe::egui::{self, Align2, Pos2, Rect};
use eqntide::mathml::MathNode;
use placement::Placement;
use store::{normalize, Store};

/// Logical width of the footer pin button.
pub(super) const PIN_BUTTON_WIDTH: f32 = 68.0;

/// Pin collection and transient picker state.
#[derive(Default)]
pub(crate) struct Pins {
    store: Store,
    open: bool,
    disabled: bool,
    source: Option<source::SourcePicker>,
    source_cursor: Option<egui::text::CCursorRange>,
    source_edit: Option<source::SourceEdit>,
    source_error: Option<String>,
    selected: usize,
    needs_scroll: bool,
    dismissed_frame: Option<u64>,
    opening_frame: Option<u64>,
    moving: Option<usize>,
    dragging: Option<usize>,
    /// Canvas-fragment gesture, separate from picker reordering.
    selection_drag: Option<selection_drag::SelectionDrag>,
    /// Suppresses canvas edits through the release of a cancelled gesture.
    selection_drag_cancelled: bool,
    /// Enabled footer drop bounds and the frame that produced them.
    drop_target: Option<(Rect, u64)>,
    pending: Option<MathNode>,
    removal: Option<(usize, MathNode)>,
    anchor: Option<Pos2>,
    placement: Placement,
    locked_placement: Option<(Pos2, Align2)>,
    canvas_caret: Option<Rect>,
    source_caret: Option<Rect>,
    picker_caret: Option<Rect>,
    #[cfg(test)]
    rows: [Option<egui::Rect>; 10],
    #[cfg(test)]
    highlights: [Option<egui::Rect>; 10],
    #[cfg(test)]
    images: [Option<egui::Rect>; 10],
    #[cfg(test)]
    handles: [Option<egui::Rect>; 10],
    #[cfg(test)]
    trash: [Option<egui::Rect>; 10],
    preview_width: f32,
    toolbar: Option<egui::Rect>,
    #[cfg(test)]
    toolbar_enabled: bool,
    #[cfg(test)]
    popup: Option<egui::Rect>,
    #[cfg(test)]
    scroll_viewport: Option<egui::Rect>,
    previews: std::collections::HashMap<String, previews::Preview>,
}

impl Pins {
    /// Returns the latest clipped equation-canvas caret rectangle for UI regression tests.
    #[cfg(test)]
    pub(in crate::app) fn canvas_caret(&self) -> Option<Rect> {
        self.canvas_caret
    }

    /// Clears cached popup and active selection-drag formula previews.
    pub(super) fn clear_previews(&mut self) {
        self.previews.clear();
        if let Some(drag) = &mut self.selection_drag {
            drag.clear_preview();
        }
    }
}

impl App {
    /// Prevents dismissing clicks from also editing the underlying canvas selection.
    pub(super) fn blocks_pin_canvas_pointer(&self, context: &egui::Context) -> bool {
        self.pins.open || self.pins.dismissed_frame == Some(context.cumulative_frame_nr())
    }

    /// Loads user formulas from the supplied configuration directory.
    pub(super) fn load_pins(&mut self, directory: &std::path::Path) {
        let path = directory.join("pinned-formulas.json");
        self.pins.store = match Store::load(path.clone()) {
            Ok(store) => store,
            Err(error) => {
                self.status = error;
                Store::protected(path)
            }
        };
    }

    /// Dismisses pin navigation without changing the canvas or saved formulas.
    pub(super) fn dismiss_pin_navigation(&mut self) {
        self.navigation.menu_navigation.reset();
        self.finish_source_pin(None);
        self.pins.open = false;
        self.pins.pending = None;
        self.pins.moving = None;
        self.pins.dragging = None;
        self.pins.locked_placement = None;
    }

    /// Dismisses the open picker, clears any active trigger, and restores invoking focus.
    pub(super) fn dismiss_pin_picker(&mut self, context: &egui::Context) {
        let target = self.pin_focus_target();
        self.dismiss_pin_navigation();
        self.pins.dismissed_frame = Some(context.cumulative_frame_nr());
        self.dismiss_command_input();
        self.navigation.pending_focus_restore = Some(target);
    }

    /// Opens stable-slot navigation with the first occupied position selected.
    pub(super) fn open_pins(&mut self) {
        if self.pins.disabled {
            return;
        }
        if !self.pins.open {
            self.pins.picker_caret = None;
            self.pins.opening_frame = None;
            self.pins.locked_placement = None;
        }
        self.pins.open = true;
        self.pins.needs_scroll = true;
        self.pins.selected = self
            .pins
            .store
            .slots
            .iter()
            .position(Option::is_some)
            .unwrap_or(0);
    }

    /// Pins the selection without duplicates, or opens navigation when no selection exists.
    pub(super) fn pin_selection(&mut self) {
        if self.pins.disabled {
            return;
        }
        if self.pins.source.is_some() {
            return;
        }
        if self.navigation.active_editor_focus == crate::settings::StartupFocus::Latex {
            self.pin_source_selection();
            return;
        }
        self.navigation.pending_focus_restore = Some(crate::settings::StartupFocus::Canvas);
        let Some(math) = self.document.editor.selected_math().map(normalize) else {
            self.open_pins();
            return;
        };
        self.save_pin_snapshot(math);
    }

    /// Identifies navigation modes that must not share a held arrow.
    pub(in crate::app) fn pin_navigation_mode(&self) -> u8 {
        if self.pins.pending.is_some() {
            1
        } else if self.pins.moving.is_some() {
            2
        } else {
            0
        }
    }

    /// Routes picker commands before ordinary canvas key handling.
    pub(super) fn handle_pin_key(&mut self, key: egui::Key, modifiers: egui::Modifiers) -> bool {
        if self.has_pin_removal_confirmation() {
            return true;
        }
        if self.pins.open {
            match key {
                egui::Key::Escape => {
                    if self.pins.moving.take().is_none() && self.pins.dragging.take().is_none() {
                        let target = self.pin_focus_target();
                        self.dismiss_pin_navigation();
                        self.dismiss_command_input();
                        self.navigation.pending_focus_restore = Some(target);
                    }
                }
                egui::Key::ArrowDown => {
                    self.pins.selected = (self.pins.selected + 1) % 10;
                    self.pins.needs_scroll = true;
                }
                egui::Key::ArrowUp => {
                    self.pins.selected = (self.pins.selected + 9) % 10;
                    self.pins.needs_scroll = true;
                }
                egui::Key::Enter => self.activate_pin(self.pins.selected),
                egui::Key::Delete => self.remove_pin(self.pins.selected),
                egui::Key::M if modifiers.ctrl => {
                    if self.pins.pending.is_none()
                        && self.pins.store.slots[self.pins.selected].is_some()
                    {
                        self.pins.moving = Some(self.pins.selected);
                    }
                }
                egui::Key::Backspace if self.canvas_input.command_input.is_some() => {
                    self.pins.open = false;
                    if let Some(input) = &mut self.canvas_input.command_input {
                        input.set_name_end("pi");
                    }
                }
                _ => return false,
            }
            return true;
        }
        if ShortcutChord::from_egui_event(key, modifiers) == Some(PIN_SELECTION_SHORTCUT) {
            self.pin_selection_at_caret();
            return true;
        }
        false
    }

    /// Detects a complete desktop command without changing the shared parser.
    pub(super) fn resolve_pin_command(&mut self) {
        if self.pins.disabled || self.has_pin_removal_confirmation() {
            return;
        }
        let name = self
            .canvas_input
            .command_input
            .as_ref()
            .map(|input| input.name.clone())
            .unwrap_or_default();
        if name == "pin" && !self.pins.open {
            self.pins.placement = Placement::Canvas;
            self.open_pins();
        }
        if let Some(digit) = name
            .strip_prefix("pin")
            .filter(|suffix| suffix.len() == 1)
            .and_then(|suffix| suffix.chars().next())
            .and_then(|digit| digit.to_digit(10))
        {
            self.pins.placement = Placement::Canvas;
            self.open_pins();
            self.pins.selected = (digit as usize + 9) % 10;
            if let Some(input) = &mut self.canvas_input.command_input {
                input.set_name_end("pin");
            }
            self.activate_pin(self.pins.selected);
        }
    }

    /// Consumes at most one slot choice per text event while navigating saved formulas.
    pub(super) fn handle_pin_text(&mut self, text: &str) -> bool {
        if self.has_pin_removal_confirmation() {
            return true;
        }
        if !self.pins.open {
            return false;
        }
        for character in text.chars() {
            if let Some(digit) = character.to_digit(10) {
                self.pins.selected = (digit as usize + 9) % 10;
                self.activate_pin(self.pins.selected);
                break;
            }
        }
        true
    }
}

impl App {
    fn save_pin_snapshot(&mut self, math: MathNode) {
        self.clear_source_pin_error();
        let mut slots = self.pins.store.slots.clone();
        if let Some(index) = slots.iter().position(|slot| slot.as_ref() == Some(&math)) {
            self.pins.selected = index;
            self.status = crate::status::StatusMessage::format(
                TextKey::PinsAlreadyPinned,
                &[("slot", &((index + 1) % 10).to_string())],
            );
            return;
        } else if let Some(index) = slots.iter().position(Option::is_none) {
            slots[index] = Some(math);
        } else {
            self.pins.pending = Some(math);
            self.pins.moving = None;
            self.pins.dragging = None;
            self.open_pins();
            return;
        }
        self.commit_pins(slots);
    }

    fn commit_pins(&mut self, slots: [Option<MathNode>; 10]) -> bool {
        match self.pins.store.commit(slots) {
            Ok(()) => {
                self.pins.previews.clear();
                true
            }
            Err(error) => {
                self.status = error;
                false
            }
        }
    }

    fn activate_pin(&mut self, index: usize) {
        if let Some(source) = self.pins.moving.take() {
            let mut slots = self.pins.store.slots.clone();
            slots.swap(source, index);
            self.commit_pins(slots);
        } else if let Some(math) = self.pins.pending.clone() {
            let mut slots = self.pins.store.slots.clone();
            slots[index] = Some(math);
            if self.commit_pins(slots) {
                let target = self.pin_focus_target();
                self.dismiss_pin_navigation();
                self.dismiss_command_input();
                self.navigation.pending_focus_restore = Some(target);
            }
        } else if let Some(math) = self.pins.store.slots[index].clone() {
            if self.finish_source_pin(Some(math.to_latex())) {
                return;
            }
            let previous: std::collections::HashSet<_> = self
                .document
                .editor
                .canonical_stops()
                .into_iter()
                .map(|caret| caret.node)
                .collect();
            self.document.editor.insert_math(&math);
            if let Some(caret) = self
                .document
                .editor
                .canonical_stops()
                .into_iter()
                .find(|caret| {
                    !previous.contains(&caret.node)
                        && self.document.editor.node(caret.node).is_some_and(|node| {
                            node.text.is_empty()
                                && node.children.is_empty()
                                && (node.is_row() || node.is_token())
                        })
                })
            {
                self.document.editor.set_caret(caret, false);
            }
            self.mark_canvas_changed();
            self.dismiss_command_input();
            self.pins.open = false;
            self.navigation.pending_focus_restore = Some(crate::settings::StartupFocus::Canvas);
        } else {
            self.status = crate::status::StatusMessage::format(
                TextKey::PinsEmptySlot,
                &[("slot", &((index + 1) % 10).to_string())],
            );
        }
    }

    fn remove_pin(&mut self, index: usize) {
        if self.pins.pending.is_some() {
            return;
        }
        if let Some(math) = self.pins.store.slots[index].clone() {
            self.pins.removal = Some((index, math));
            self.navigation.pending_focus_restore = None;
        }
    }

    fn confirm_pin_removal(&mut self) -> bool {
        let Some((index, math)) = self.pins.removal.clone() else {
            return false;
        };
        if self.pins.store.slots[index].as_ref() != Some(&math) {
            self.status = TextKey::PinsFormulaChanged.into();
            return false;
        }
        let mut slots = self.pins.store.slots.clone();
        slots[index] = None;
        if self.commit_pins(slots) {
            self.pins.removal = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests;
