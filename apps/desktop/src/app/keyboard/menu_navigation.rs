//! Shared application-timed arrow navigation for command and pinned menus.

use super::super::App;
use crate::commands;
use eframe::egui::{self, Event, Key};
use std::time::Duration;

const INITIAL_DELAY: f64 = 0.350;
const REPEAT_INTERVAL: f64 = 0.100;

/// One menu's ownership identity, including edits that reset a held command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum MenuOwner {
    /// Ordinary command suggestions for this active token span and prefix.
    Command(usize, usize, String),
    /// LaTeX source box command suggestions for this active token owner key.
    SourceCommand(String),
    /// Pin navigation, replacement, or keyboard movement.
    Pins(u8),
}

/// Frame-deduplicated state for one menu's held direction.
#[derive(Default)]
pub(in crate::app) struct MenuNavigation {
    owner: Option<MenuOwner>,
    frame: Option<u64>,
    held: Option<(Key, f64)>,
}

impl MenuNavigation {
    /// Discards an in-progress hold without replaying it in another menu.
    pub(in crate::app) fn reset(&mut self) {
        self.held = None;
        self.owner = None;
    }

    fn advance(
        &mut self,
        owner: Option<MenuOwner>,
        frame: u64,
        now: f64,
        focused: bool,
        events: &mut Vec<Event>,
    ) -> Vec<Key> {
        if self.owner != owner || !focused {
            self.held = None;
            self.owner = owner;
        }
        if self.frame == Some(frame) {
            return Vec::new();
        }
        self.frame = Some(frame);
        if self.owner.is_none() || !focused {
            return Vec::new();
        }
        let mut steps = Vec::new();
        events.retain(|event| {
            let Event::Key {
                key: key @ (Key::ArrowUp | Key::ArrowDown),
                pressed,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if !pressed {
                if self.held.is_some_and(|(held, _)| held == *key) {
                    self.held = None;
                }
                return false;
            }
            if !modifiers.is_none() {
                return true;
            }
            if !repeat {
                steps.push(*key);
                self.held = Some((*key, now + INITIAL_DELAY));
            }
            false
        });
        if steps.is_empty() {
            if let Some((key, deadline)) = self.held {
                if now + 1e-9 >= deadline {
                    steps.push(key);
                    self.held = Some((key, now + REPEAT_INTERVAL));
                }
            }
        }
        steps
    }
}

impl App {
    /// Routes each menu arrow once and schedules only the next held-key deadline.
    pub(in crate::app) fn route_menu_navigation(&mut self, ui: &egui::Ui) {
        let frame = ui.ctx().cumulative_frame_nr();
        if self.menu_navigation.frame == Some(frame) {
            return;
        }
        let owner = if !ui.is_enabled()
            || self.tab != 0
            || self.busy
            || self.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_conflict.is_some()
            || self.batch_details.is_some()
            || self.has_pin_removal_confirmation()
        {
            None
        } else if self.is_pin_picker_open() {
            Some(MenuOwner::Pins(self.pin_navigation_mode()))
        } else if let Some(source_owner) = self.source_completion.token_owner() {
            Some(MenuOwner::SourceCommand(source_owner.to_owned()))
        } else {
            self.command_input
                .as_ref()
                .filter(|input| input.suggestions_open)
                .and_then(|input| {
                    let token = input.active_token()?;
                    let is_exact_pin = token.is_leading && input.name == "pin";
                    if is_exact_pin {
                        return None;
                    }
                    let has_suggestions =
                        commands::has_any_suggestion_for_token(&token, !token.is_leading);
                    has_suggestions.then_some(MenuOwner::Command(
                        token.start_byte,
                        token.end_byte,
                        token.prefix,
                    ))
                })
        };
        let steps = ui.input_mut(|input| {
            self.menu_navigation
                .advance(owner, frame, input.time, input.focused, &mut input.events)
        });
        for key in steps {
            if self.is_pin_picker_open() {
                self.handle_pin_key(key, egui::Modifiers::NONE);
            } else if self.source_completion.open {
                self.handle_source_completion_key(ui.ctx(), key);
            } else {
                self.handle_command_key(key, egui::Modifiers::NONE);
            }
        }
        if let Some((_, deadline)) = self.menu_navigation.held {
            let remaining = ui.input(|input| (deadline - input.time).max(0.0));
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(remaining));
        }
    }
}

#[cfg(test)]
mod tests;
