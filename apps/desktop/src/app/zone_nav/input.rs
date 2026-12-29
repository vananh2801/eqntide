//! Standalone `Alt`-tap detection, overlay actions, `Ctrl+Tab`, and zone-scoped `Tab` input.

use eframe::egui::{self, Event, Key};

/// Action emitted by keyboard input while the numbered zone overlay is open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OverlayAction {
    /// No overlay action triggered this frame.
    None,
    /// Jump immediately to the 0-based zone index and close the overlay.
    Jump(usize),
    /// Move the red active highlight forward (`true`) or backward (`false`).
    StepHighlight(bool),
    /// Confirm focus movement to the highlighted zone and close the overlay.
    Confirm,
    /// Cancel the overlay without moving focus.
    Cancel,
}

/// Stateful detector distinguishing standalone `Alt` taps from `Alt+<key>`, `Ctrl+Alt+<key>`,
/// `Alt+Tab` focus loss, and pointer or scroll gestures.
#[derive(Default)]
pub(super) struct AltTapDetector {
    armed: bool,
    alt_down: bool,
    last_frame: Option<u64>,
}

impl AltTapDetector {
    /// Processes chronological frame events at most once per `frame_nr` and returns `true` when a
    /// standalone `Alt` tap completes.
    pub(super) fn process_frame_events(
        &mut self,
        frame_nr: u64,
        events: &[Event],
        blocked: bool,
    ) -> bool {
        if self.last_frame == Some(frame_nr) {
            return false;
        }
        self.last_frame = Some(frame_nr);
        self.process_events(events, blocked)
    }

    /// Processes chronological frame events and returns `true` when a standalone `Alt` tap completes.
    pub(super) fn process_events(&mut self, events: &[Event], blocked: bool) -> bool {
        if blocked {
            self.armed = false;
        }
        let mut toggled = false;
        for event in events {
            match event {
                Event::WindowFocused(false) => {
                    self.armed = false;
                    self.alt_down = false;
                }
                Event::PointerButton { pressed: true, .. }
                | Event::MouseWheel { .. }
                | Event::Paste(_) => {
                    self.armed = false;
                }
                Event::Text(text) => {
                    if !text.is_empty() {
                        self.armed = false;
                    }
                }
                Event::Ime(ime_event) => {
                    // Wayland/X11 IMEs emit passive empty preedits when Alt is pressed inside
                    // focused text/code editors; only disarm on actual composition activity.
                    if is_meaningful_ime_event(ime_event) {
                        self.armed = false;
                    }
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat,
                    modifiers,
                } if is_alt_key(*key, *physical_key) => {
                    let other_mods = modifiers.ctrl || modifiers.command || modifiers.shift;
                    if *pressed {
                        if !blocked && !other_mods && !*repeat && !self.alt_down {
                            self.armed = true;
                        } else if other_mods || blocked {
                            self.armed = false;
                        }
                        self.alt_down = true;
                    } else {
                        if !blocked && self.armed {
                            toggled = !toggled;
                        }
                        self.armed = false;
                        self.alt_down = false;
                    }
                }
                Event::Key { pressed: true, .. } => {
                    self.armed = false;
                }
                Event::ModifiersChanged(mods) => {
                    let other_mods = mods.ctrl || mods.command || mods.shift;
                    if mods.alt {
                        if !self.alt_down {
                            self.armed = !blocked && !other_mods;
                        } else if other_mods || blocked {
                            self.armed = false;
                        }
                        self.alt_down = true;
                    } else {
                        if self.alt_down && !blocked && self.armed {
                            toggled = !toggled;
                        }
                        self.armed = false;
                        self.alt_down = false;
                    }
                }
                _ => {}
            }
        }
        toggled
    }
}

/// Returns whether a primary or secondary pointer button was pressed this frame.
pub(super) fn has_pointer_press(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input.pointer.any_pressed()
            || input
                .events
                .iter()
                .any(|event| matches!(event, Event::PointerButton { pressed: true, .. }))
    })
}

/// Consumes `Esc`, `Tab`/`Shift+Tab`, `Enter`, and `1..=9` while the zone overlay is open,
/// swallowing remaining non-Alt text and key presses so focused code editors stay untouched.
pub(super) fn consume_overlay_key(ctx: &egui::Context, zone_count: usize) -> OverlayAction {
    ctx.input_mut(|input| {
        let action = if input.consume_key(egui::Modifiers::NONE, Key::Escape) {
            OverlayAction::Cancel
        } else if let Some(forward) = consume_plain_tab_from_events(&mut input.events) {
            OverlayAction::StepHighlight(forward)
        } else if input.consume_key(egui::Modifiers::SHIFT, Key::Enter)
            || input.consume_key(egui::Modifiers::NONE, Key::Enter)
        {
            OverlayAction::Confirm
        } else {
            let digit_keys = [
                (Key::Num1, "1"),
                (Key::Num2, "2"),
                (Key::Num3, "3"),
                (Key::Num4, "4"),
                (Key::Num5, "5"),
                (Key::Num6, "6"),
                (Key::Num7, "7"),
                (Key::Num8, "8"),
                (Key::Num9, "9"),
            ];
            let mut matched = OverlayAction::None;
            for (idx, (key, text_digit)) in digit_keys.into_iter().enumerate() {
                if consume_exact_unmodified_key(&mut input.events, key) {
                    input
                        .events
                        .retain(|event| !matches!(event, Event::Text(text) if text == text_digit));
                    if idx < zone_count {
                        matched = OverlayAction::Jump(idx);
                    }
                    break;
                }
            }
            matched
        };
        input.events.retain(|event| match event {
            Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut => false,
            Event::Key {
                key,
                physical_key,
                pressed: true,
                ..
            } => is_alt_key(*key, *physical_key),
            _ => true,
        });
        action
    })
}

/// Consumes `Ctrl+Tab` (`Some(true)`) or `Ctrl+Shift+Tab` (`Some(false)`), matching Shift first.
pub(super) fn consume_ctrl_tab(ctx: &egui::Context) -> Option<bool> {
    ctx.input_mut(|input| {
        let mut direction = None;
        let mut saw_shift = false;
        input.events.retain(|event| {
            let Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
                ..
            } = *event
            else {
                return true;
            };
            let has_ctrl = modifiers.ctrl || modifiers.command;
            if has_ctrl && !modifiers.alt {
                if modifiers.shift {
                    direction = Some(false);
                    saw_shift = true;
                } else if !saw_shift {
                    direction = Some(true);
                }
                return false;
            }
            true
        });
        if direction.is_some() {
            strip_tab_text(&mut input.events);
        }
        direction
    })
}

/// Consumes plain `Tab` (`Some(true)`) or `Shift+Tab` (`Some(false)`), ignoring `Ctrl`/`Alt` chords.
pub(super) fn consume_zone_tab(ctx: &egui::Context) -> Option<bool> {
    ctx.input_mut(|input| consume_plain_tab_from_events(&mut input.events))
}

fn consume_plain_tab_from_events(events: &mut Vec<Event>) -> Option<bool> {
    let mut direction = None;
    let mut saw_shift = false;
    events.retain(|event| {
        let Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } = *event
        else {
            return true;
        };
        if !modifiers.ctrl && !modifiers.command && !modifiers.alt {
            if modifiers.shift {
                direction = Some(false);
                saw_shift = true;
            } else if !saw_shift {
                direction = Some(true);
            }
            return false;
        }
        true
    });
    if direction.is_some() {
        strip_tab_text(events);
    }
    direction
}

fn consume_exact_unmodified_key(events: &mut Vec<Event>, target: Key) -> bool {
    let mut matched = false;
    events.retain(|event| {
        if let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = *event
        {
            if key == target && modifiers.is_none() {
                matched = true;
                return false;
            }
        }
        true
    });
    matched
}

fn is_alt_key(key: Key, physical_key: Option<Key>) -> bool {
    matches!(key, Key::AltLeft | Key::AltRight)
        || matches!(physical_key, Some(Key::AltLeft | Key::AltRight))
}

fn is_meaningful_ime_event(event: &egui::ImeEvent) -> bool {
    match event {
        egui::ImeEvent::Preedit { text, .. } | egui::ImeEvent::Commit(text) => !text.is_empty(),
        egui::ImeEvent::DeleteSurrounding {
            before_chars,
            after_chars,
        } => *before_chars > 0 || *after_chars > 0,
        _ => false,
    }
}

fn strip_tab_text(events: &mut Vec<Event>) {
    events.retain(|event| !matches!(event, Event::Text(text) if text == "\t"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, Pos2};

    fn key_event(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn alt_tap_detector_toggles_only_on_standalone_press_and_release() {
        let mut detector = AltTapDetector::default();
        assert!(detector.process_events(
            &[
                Event::ModifiersChanged(Modifiers::ALT),
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::ModifiersChanged(Modifiers::NONE),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));
        assert!(detector.process_events(
            &[
                key_event(Key::AltRight, true, Modifiers::ALT),
                key_event(Key::AltRight, false, Modifiers::NONE),
            ],
            false,
        ));
    }

    #[test]
    fn alt_tap_detector_ignores_chords_focus_loss_clicks_and_scrolls() {
        let mut detector = AltTapDetector::default();

        // Alt+F
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                key_event(Key::F, true, Modifiers::ALT),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));

        // Ctrl+Alt+V
        assert!(!detector.process_events(
            &[
                Event::ModifiersChanged(Modifiers::CTRL),
                Event::ModifiersChanged(Modifiers::CTRL | Modifiers::ALT),
                key_event(Key::V, true, Modifiers::CTRL | Modifiers::ALT),
                Event::ModifiersChanged(Modifiers::NONE),
            ],
            false,
        ));

        // Alt+Tab causing window focus loss
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::WindowFocused(false),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));

        // Pointer press while Alt held
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::PointerButton {
                    pos: Pos2::ZERO,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::ALT,
                },
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));

        // Scroll wheel while Alt held
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: Modifiers::ALT,
                },
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));

        // Blocked by modal/popup
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            true,
        ));

        // Non-empty IME composition disarms Alt tap
        assert!(!detector.process_events(
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::Ime(egui::ImeEvent::Preedit {
                    text: "a".into(),
                    active_range_chars: Some(0..1),
                }),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));
    }

    #[test]
    fn alt_tap_survives_passive_empty_ime_events_stale_key_releases_and_multipass_frames() {
        let mut detector = AltTapDetector::default();
        assert!(detector.process_frame_events(
            1,
            &[
                Event::ModifiersChanged(Modifiers::ALT),
                key_event(Key::AltLeft, true, Modifiers::ALT),
                Event::Ime(egui::ImeEvent::Preedit {
                    text: String::new(),
                    active_range_chars: None,
                }),
                Event::Ime(egui::ImeEvent::Commit(String::new())),
                Event::Text(String::new()),
                key_event(Key::X, false, Modifiers::ALT),
                key_event(Key::AltLeft, false, Modifiers::NONE),
                Event::ModifiersChanged(Modifiers::NONE),
            ],
            false,
        ));
        // Second layout pass in the same frame must not double-process the same events.
        assert!(!detector.process_frame_events(
            1,
            &[
                key_event(Key::AltLeft, true, Modifiers::ALT),
                key_event(Key::AltLeft, false, Modifiers::NONE),
            ],
            false,
        ));
    }

    #[test]
    fn ctrl_tab_matches_shift_first_and_ignores_ctrl_alt_tab() {
        let ctx = egui::Context::default();
        ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(
                    Key::Tab,
                    true,
                    Modifiers::CTRL | Modifiers::SHIFT,
                )],
                ..Default::default()
            },
            |ui| {
                assert_eq!(consume_ctrl_tab(ui.ctx()), Some(false));
            },
        )
        .textures_delta
        .clear();

        ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(Key::Tab, true, Modifiers::CTRL)],
                ..Default::default()
            },
            |ui| {
                assert_eq!(consume_ctrl_tab(ui.ctx()), Some(true));
            },
        )
        .textures_delta
        .clear();

        ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(Key::Tab, true, Modifiers::CTRL | Modifiers::ALT)],
                ..Default::default()
            },
            |ui| {
                assert_eq!(consume_ctrl_tab(ui.ctx()), None);
            },
        )
        .textures_delta
        .clear();
    }
}
