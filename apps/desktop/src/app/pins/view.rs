//! Toolbar, rendered slot previews and pointer gestures.

use super::{normalize, App, Placement, PIN_BUTTON_WIDTH};
use crate::{app::zone_nav::ZoneKind, i18n::TextKey, theme, ui};
use eframe::egui::{self, Vec2};

impl App {
    /// Reports whether pin navigation owns the command popup.
    pub(in crate::app) fn is_pin_picker_open(&self) -> bool {
        self.pins.open
    }

    /// Enables pin actions on either editor surface while its controls are available.
    pub(in crate::app) fn can_use_pins(&self, ui: &egui::Ui) -> bool {
        ui.is_enabled()
    }

    /// Refreshes pin availability before processing keyboard and pointer actions.
    pub(in crate::app) fn sync_pin_availability(&mut self, ui: &egui::Ui) -> bool {
        let enabled = self.can_use_pins(ui);
        self.pins.disabled = !enabled;
        enabled
    }

    /// Draws the wide, centered pin action and its formula picker.
    pub(in crate::app) fn draw_pin_toolbar(&mut self, ui: &mut egui::Ui) {
        self.route_menu_navigation(ui);
        let enabled = self.sync_pin_availability(ui);
        if !enabled && self.pins.open && !self.has_pin_removal_confirmation() {
            self.dismiss_pin_navigation();
            self.dismiss_command_input();
        }
        let selected = if self.is_source_pin_context() {
            self.selected_source_pin_math()
        } else {
            self.document.editor.selected_math().map(normalize)
        };
        let pinned = selected.as_ref().is_some_and(|math| {
            self.pins
                .store
                .slots
                .iter()
                .flatten()
                .any(|saved| saved == math)
        });
        let tokens = self.theme_tokens(ui);
        let name = if pinned { "pin-pinned" } else { "pin" };
        let tint = if enabled && !pinned && self.active_accent_seed().is_some() {
            tokens.accent
        } else {
            tokens.icon_tint(pinned, enabled)
        };
        let image = self.palette.ui_icons.image(ui.ctx(), name, 16.0, tint);
        let has_selection = selected.is_some()
            || (self.is_source_pin_context()
                && self
                    .pins
                    .source_cursor
                    .is_some_and(|cursor| !cursor.is_empty()));
        let hint = if has_selection {
            self.tr_fmt(
                TextKey::PinsPinSelected,
                &[(
                    "shortcut",
                    &crate::shortcuts::PIN_SELECTION_SHORTCUT.to_string(),
                )],
            )
        } else {
            self.tr(TextKey::PinsTitle).into()
        };
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                ui.add_sized(
                    Vec2::new(PIN_BUTTON_WIDTH, crate::theme::BUTTON_HEIGHT),
                    egui::Button::new(image),
                )
            })
            .inner
            .on_hover_text(hint);
        ui::focus::paint_response_focus_ring(
            ui,
            &response,
            theme::CONTROL_CORNER_RADIUS,
            tokens,
            false,
        );
        self.register_zone_response(ZoneKind::Footer, &response);
        if response.clicked() && self.pins.selection_drag.is_none() {
            if self.pins.open {
                if !self.has_pin_removal_confirmation() {
                    self.dismiss_pin_picker(ui.ctx());
                }
            } else {
                self.pins.placement = Placement::Footer;
                self.pin_selection();
            }
        }
        if !enabled
            && self.navigation.active_editor_focus == crate::settings::StartupFocus::Latex
            && ui.input(|input| {
                (input.pointer.any_pressed() || input.pointer.any_click())
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|position| response.rect.contains(position))
            })
        {
            self.navigation.pending_focus_restore = Some(crate::settings::StartupFocus::Latex);
        }

        self.pins.anchor = Some(response.rect.right_top() - Vec2::new(0.0, 6.0));
        self.pins.toolbar = Some(response.rect);
        self.pins.drop_target = enabled.then_some((response.rect, ui.ctx().cumulative_frame_nr()));
        #[cfg(test)]
        {
            self.pins.toolbar_enabled = response.enabled();
        }
        if !self.pins.open || self.has_pin_removal_confirmation() {
            return;
        }
        let focus = if self.pins.source.is_some() {
            "pinned-formulas-source-navigation"
        } else {
            "equation-canvas"
        };
        ui.memory_mut(|memory| memory.request_focus(egui::Id::unique(focus)));
        let events = ui.input(|input| input.events.clone());
        for event in events
            .into_iter()
            .filter(|_| !self.navigation.keyboard_handled)
            .collect::<Vec<_>>()
        {
            match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if self.handle_pin_key(key, modifiers) {
                        ui.input_mut(|input| {
                            input.consume_key(modifiers, key);
                        });
                    }
                }
                egui::Event::Text(text)
                    if text.chars().all(|character| character.is_ascii_digit()) =>
                {
                    self.handle_pin_text(&text);
                    ui.input_mut(|input| {
                        input.events.retain(
                            |event| !matches!(event, egui::Event::Text(other) if other == &text),
                        )
                    });
                }
                _ => {}
            }
        }
        if !self.pins.open || self.has_pin_removal_confirmation() {
            return;
        }
        if self.pins.placement == Placement::Footer {
            self.draw_pin_popup(ui);
        }
    }
}
