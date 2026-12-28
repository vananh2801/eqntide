//! Record shortcut changes and preserve editor key bindings.

use crate::{
    app::{App, ShortcutConflictDialog},
    i18n::TextKey,
    shortcuts::{ShortcutChord, ShortcutKey},
};
use eframe::egui;

impl App {
    /// Persists active palette shortcut overrides and triggers an immediate settings flush.
    pub(in crate::app) fn sync_shortcut_overrides(&mut self) {
        self.persisted.palette_shortcuts = self.shortcut_ui.shortcuts.to_overrides();
        self.preferences.settings_dirty = true;
        self.flush_settings();
    }

    /// Processes pending keyboard input for the active shortcut.
    pub(super) fn process_shortcut_capture(&mut self, ctx: &egui::Context) {
        let Some(target_source) = self.shortcut_ui.shortcut_capture else {
            return;
        };

        let outcome = ctx.input_mut(|input| {
            let mut result = CaptureOutcome::None;
            input.events.retain(|event| {
                if !matches!(result, CaptureOutcome::None) {
                    return true;
                }
                match event {
                    egui::Event::Copy => {
                        result = CaptureOutcome::Chord(ShortcutChord::cmd(ShortcutKey::C));
                        false
                    }
                    egui::Event::Cut => {
                        result = CaptureOutcome::Chord(ShortcutChord::cmd(ShortcutKey::X));
                        false
                    }
                    egui::Event::Paste(_) => {
                        result = CaptureOutcome::Chord(ShortcutChord::cmd(ShortcutKey::V));
                        false
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if *key == egui::Key::Escape {
                            result = CaptureOutcome::Cancel;
                            return false;
                        }
                        if matches!(key, egui::Key::Backspace | egui::Key::Delete)
                            && !modifiers.command
                            && !modifiers.ctrl
                            && !modifiers.alt
                            && !modifiers.shift
                        {
                            result = CaptureOutcome::Clear;
                            return false;
                        }
                        if let Some(chord) = ShortcutChord::from_egui_event(*key, *modifiers) {
                            if chord.is_valid_palette_chord() {
                                result = CaptureOutcome::Chord(chord);
                            } else {
                                result = CaptureOutcome::Invalid;
                            }
                        } else if is_reserved_editing_or_navigation_key(*key, *modifiers) {
                            result = CaptureOutcome::Reserved;
                        } else {
                            result = CaptureOutcome::Invalid;
                        }
                        false
                    }
                    egui::Event::Text(_) => false,
                    _ => true,
                }
            });
            result
        });

        match outcome {
            CaptureOutcome::None => {}
            CaptureOutcome::Cancel => {
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
            }
            CaptureOutcome::Clear => {
                self.shortcut_ui.shortcuts.clear_binding(target_source);
                self.sync_shortcut_overrides();
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
            }
            CaptureOutcome::Invalid => {
                self.shortcut_ui.shortcut_capture_error =
                    Some(self.tr(TextKey::ShortcutsCaptureHint).into());
            }
            CaptureOutcome::Reserved => {
                self.shortcut_ui.shortcut_capture_error =
                    Some(self.tr(TextKey::ShortcutsReservedHint).into());
            }
            CaptureOutcome::Chord(chord) => {
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
                match self
                    .shortcut_ui
                    .shortcuts
                    .check_assignment(target_source, chord)
                {
                    Ok(()) => {
                        self.shortcut_ui
                            .shortcuts
                            .replace_binding(target_source, chord);
                        self.sync_shortcut_overrides();
                    }
                    Err(conflict) => {
                        self.shortcut_ui.shortcut_conflict = Some(ShortcutConflictDialog {
                            target_source,
                            attempted_chord: chord,
                            target_previous: self.shortcut_ui.shortcuts.binding_for(target_source),
                            conflict,
                        });
                    }
                }
            }
        }
    }
}
enum CaptureOutcome {
    None,
    Cancel,
    Clear,
    Invalid,
    Reserved,
    Chord(ShortcutChord),
}

fn is_reserved_editing_or_navigation_key(key: egui::Key, modifiers: egui::Modifiers) -> bool {
    let has_modifier = modifiers.command || modifiers.ctrl || modifiers.alt || modifiers.shift;
    match key {
        egui::Key::Tab
        | egui::Key::Enter
        | egui::Key::Space
        | egui::Key::Home
        | egui::Key::End
        | egui::Key::Insert => true,
        egui::Key::Backspace | egui::Key::Delete => has_modifier,
        egui::Key::ArrowLeft
        | egui::Key::ArrowRight
        | egui::Key::ArrowUp
        | egui::Key::ArrowDown => modifiers.command || modifiers.ctrl || modifiers.alt,
        _ => false,
    }
}
