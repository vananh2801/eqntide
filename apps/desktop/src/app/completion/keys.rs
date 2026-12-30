//! Focus locks and key interception before completion text edits.

use super::CompletionPopupState;
use crate::commands;
use eframe::egui::{self, Event, Key, Modifiers};
use eqntide_editor::Move;

/// Focus keys owned by a completion editor.
#[derive(Clone, Copy)]
pub(in crate::app) struct CompletionKeyConfig {
    /// Keeps horizontal arrows inside the canvas command textbox.
    pub(in crate::app) lock_horizontal_arrows: bool,
    /// Keeps vertical arrows and Escape inside the editor while it owns them.
    pub(in crate::app) lock_menu_keys: bool,
}

impl CompletionKeyConfig {
    /// Installs the focus filter for the focused text editor.
    pub(in crate::app) fn lock_focus(self, ui: &mut egui::Ui, id: egui::Id) {
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, self.focus_filter()));
    }

    /// Blocks focus traversal and intercepts Ctrl+Space and Tab before the text edit.
    pub(in crate::app) fn intercept(
        self,
        ui: &mut egui::Ui,
        id: egui::Id,
        state: &mut CompletionPopupState,
    ) -> CompletionKeys {
        self.lock_focus(ui, id);
        // Clear the focus direction queued before a filter could take effect on the first frame.
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        ui.input_mut(|input| {
            let reopen = consume_ctrl_space(&mut input.events, &mut state.ctrl_space_held);
            let tab = consume_with_optional_shift(input, Key::Tab);
            input
                .events
                .retain(|event| !matches!(event, Event::Text(text) if text == "\t"));
            CompletionKeys { reopen, tab }
        })
    }

    fn focus_filter(self) -> egui::EventFilter {
        egui::EventFilter {
            tab: true,
            horizontal_arrows: self.lock_horizontal_arrows,
            vertical_arrows: self.lock_menu_keys,
            escape: self.lock_menu_keys,
        }
    }
}

/// Result of intercepting the keys that are always reserved by a completion editor.
pub(in crate::app) struct CompletionKeys {
    /// A Ctrl+Space press requested opening suggestions.
    pub(in crate::app) reopen: bool,
    /// A Tab or Shift+Tab press was swallowed.
    pub(in crate::app) tab: bool,
}

/// Direction of a Ctrl+Arrow placeholder jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PlaceholderNavDirection {
    /// Advance to the next placeholder.
    Next,
    /// Move to the previous placeholder.
    Previous,
}

impl PlaceholderNavDirection {
    /// Maps the direction to the corresponding canvas editor movement.
    pub(in crate::app) const fn into_move(self) -> Move {
        match self {
            Self::Next => Move::NextPlaceholder,
            Self::Previous => Move::PreviousPlaceholder,
        }
    }

    /// Finds the next or previous empty text placeholder from a character cursor.
    pub(in crate::app) fn empty_placeholder(self, text: &str, cursor_char: usize) -> Option<usize> {
        match self {
            Self::Next => commands::next_empty_placeholder(text, cursor_char),
            Self::Previous => commands::previous_empty_placeholder(text, cursor_char),
        }
    }
}

/// Captures Enter and Shift+Enter when the caller owns the completion action.
pub(in crate::app) fn consume_enter(ui: &mut egui::Ui) -> bool {
    ui.input_mut(|input| consume_with_optional_shift(input, Key::Enter))
}

/// Checks whether a key matches the Ctrl+Space completion shortcut.
pub(in crate::app) fn is_ctrl_space(key: Key, modifiers: Modifiers) -> bool {
    key == Key::Space && modifiers.ctrl && !modifiers.alt && !modifiers.shift
}

/// Finds the direction for Ctrl+ArrowLeft or Ctrl+ArrowRight.
pub(in crate::app) const fn placeholder_nav_direction(
    key: Key,
    modifiers: Modifiers,
) -> Option<PlaceholderNavDirection> {
    let ctrl = modifiers.ctrl || modifiers.command;
    if !ctrl || modifiers.alt || modifiers.shift {
        return None;
    }
    match key {
        Key::ArrowRight => Some(PlaceholderNavDirection::Next),
        Key::ArrowLeft => Some(PlaceholderNavDirection::Previous),
        _ => None,
    }
}

/// Returns the requested slot direction without stealing ordinary word movement.
pub(in crate::app) fn placeholder_nav_event(event: &Event) -> Option<PlaceholderNavDirection> {
    match *event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => placeholder_nav_direction(key, modifiers),
        _ => None,
    }
}

/// Consumes matching Ctrl+Arrow presses and returns the last direction.
pub(in crate::app) fn consume_placeholder_nav_key(
    ui: &mut egui::Ui,
) -> Option<PlaceholderNavDirection> {
    ui.input_mut(|input| {
        let mut matched = None;
        input.events.retain(|event| {
            if let Some(direction) = placeholder_nav_event(event) {
                matched = Some(direction);
                return false;
            }
            true
        });
        matched
    })
}

/// Sets the text widget caret to a single character index.
pub(in crate::app) fn set_text_cursor(
    ctx: &egui::Context,
    id: egui::Id,
    cursor_char: usize,
) -> egui::text::CCursorRange {
    let range = egui::text::CCursorRange::one(egui::text::CCursor::new(cursor_char));
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
    range
}

/// Consumes Ctrl+Space and paired text, including a release after Ctrl is lifted.
pub(in crate::app) fn consume_ctrl_space(events: &mut Vec<Event>, held: &mut bool) -> bool {
    let mut matched = false;
    let mut reopen = false;
    events.retain(|event| {
        let Event::Key {
            key: Key::Space,
            modifiers,
            pressed,
            ..
        } = *event
        else {
            return true;
        };
        let shortcut = is_ctrl_space(Key::Space, modifiers);
        // A release can arrive after Ctrl itself was released.
        let consume = shortcut || (!pressed && *held);
        *held = pressed && shortcut;
        matched |= consume;
        reopen |= pressed && shortcut;
        !consume
    });
    if matched {
        events.retain(|event| !matches!(event, Event::Text(text) if text == " "));
    }
    reopen
}

fn consume_with_optional_shift(input: &mut egui::InputState, key: Key) -> bool {
    // Match Shift first because egui also matches Shift with NONE.
    let shifted = input.consume_key(Modifiers::SHIFT, key);
    let plain = input.consume_key(Modifiers::NONE, key);
    shifted || plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
        Event::Key {
            key,
            modifiers,
            pressed,
            physical_key: None,
            repeat: false,
        }
    }

    #[test]
    fn ctrl_space_consumes_press_release_and_paired_text() {
        for release_modifiers in [Modifiers::CTRL, Modifiers::NONE] {
            let mut held = false;
            let mut events = vec![
                Event::Text(" ".into()),
                key(Key::Space, Modifiers::CTRL, true),
                Event::Text("keep".into()),
            ];
            assert!(consume_ctrl_space(&mut events, &mut held));
            assert_eq!(events, [Event::Text("keep".into())]);

            let release = key(Key::Space, release_modifiers, false);
            let mut events = vec![release, Event::Text(" ".into())];
            assert!(!consume_ctrl_space(&mut events, &mut held));
            assert!(events.is_empty());

            let ordinary = key(Key::Space, Modifiers::NONE, true);
            let mut events = vec![ordinary.clone(), Event::Text(" ".into())];
            assert!(!consume_ctrl_space(&mut events, &mut held));
            assert_eq!(events, [ordinary, Event::Text(" ".into())]);
        }
    }

    #[test]
    fn intercept_swallows_tab_text_and_enter_with_or_without_shift() {
        let ctx = egui::Context::default();
        let mut state = CompletionPopupState::default();
        ctx.run_ui(
            egui::RawInput {
                events: vec![
                    key(Key::Tab, Modifiers::NONE, true),
                    key(Key::Tab, Modifiers::SHIFT, true),
                    key(Key::Enter, Modifiers::NONE, true),
                    key(Key::Enter, Modifiers::SHIFT, true),
                    Event::Text("\t".into()),
                    Event::Text("keep".into()),
                ],
                ..Default::default()
            },
            |ui| {
                let keys = CompletionKeyConfig {
                    lock_horizontal_arrows: false,
                    lock_menu_keys: false,
                }
                .intercept(ui, egui::Id::unique("completion-test"), &mut state);
                assert!(keys.tab);
                assert!(!keys.reopen);
                assert!(consume_enter(ui));
                ui.input(|input| assert_eq!(input.events, [Event::Text("keep".into())]));
            },
        )
        .textures_delta
        .clear();
    }
}
