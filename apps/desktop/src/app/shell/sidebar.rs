//! Category navigation with optional labels.

use super::{SIDEBAR_BUTTON_HEIGHT, SIDEBAR_CATEGORY_ICON_SIZE};
use crate::{
    app::{zone_nav::ZoneKind, App},
    palette, theme, ui,
};
use eframe::egui::{self, AtomExt, Vec2};

impl App {
    /// Renders category buttons with optional labels in the left sidebar.
    pub(super) fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let enabled = ui.is_enabled();
        self.handle_sidebar_arrow_navigation(ui, enabled);
        let button_size = Vec2::new(ui.available_width(), SIDEBAR_BUTTON_HEIGHT);
        egui::Grid::new("sidebar-categories")
            .num_columns(1)
            .spacing(Vec2::splat(theme::SPACE_SM))
            .show(ui, |ui| {
                ui.spacing_mut().button_padding = Vec2::new(theme::SPACE_LG, theme::SPACE_XS);
                for group in palette::UI_GROUPS {
                    let selected = self.persisted.category == group.id;
                    let icon_color = tokens.icon_tint(selected, enabled);
                    let image = self.palette.ui_icons.sidebar_image(
                        ui.ctx(),
                        group.icons[0],
                        self.persisted.icon_style,
                        SIDEBAR_CATEGORY_ICON_SIZE,
                        icon_color,
                    );
                    let button = if self.persisted.sidebar_collapsed {
                        egui::Button::new(image)
                    } else {
                        egui::Button::new((
                            image,
                            egui::Atom::default().atom_size(Vec2::new(theme::SPACE_LG, 0.0)),
                            crate::i18n::palette_group_label(
                                self.persisted.language,
                                group.id,
                                group.label,
                            ),
                            egui::Atom::grow(),
                        ))
                    };
                    let response =
                        ui::controls::with_selectable_style(ui, tokens, selected, |ui| {
                            ui.add(
                                button
                                    .frame_when_inactive(selected)
                                    .gap(0.0)
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .min_size(button_size),
                            )
                        });
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Button,
                            enabled,
                            selected,
                            crate::i18n::palette_group_label(
                                self.persisted.language,
                                group.id,
                                group.label,
                            ),
                        )
                    });
                    let response = if self.persisted.sidebar_collapsed {
                        response.on_hover_text(crate::i18n::palette_group_label(
                            self.persisted.language,
                            group.id,
                            group.label,
                        ))
                    } else {
                        response
                    };
                    ui::focus::paint_response_focus_ring(
                        ui,
                        &response,
                        theme::CONTROL_CORNER_RADIUS,
                        tokens,
                        false,
                    );
                    self.register_zone_response(ZoneKind::Sidebar, &response);
                    if selected {
                        self.set_zone_default(ZoneKind::Sidebar, response.id);
                    }
                    if response.clicked() {
                        if !selected {
                            self.persisted.category = group.id.into();
                            self.preferences.settings_dirty = true;
                        }
                        if response.clicked_by(egui::PointerButton::Primary) {
                            self.navigation.pending_focus_restore =
                                Some(self.navigation.active_editor_focus);
                        } else {
                            response.request_focus();
                            self.mark_keyboard_focus_visible(ui.ctx());
                        }
                    }
                    ui.end_row();
                }
            });
    }

    fn handle_sidebar_arrow_navigation(&mut self, ui: &egui::Ui, enabled: bool) {
        if !enabled || self.navigation.zone_nav.overlay_open || self.is_zone_nav_blocked(ui.ctx()) {
            return;
        }
        let focused = ui.memory(|mem| mem.focused());
        let Some(button_ids) = self
            .navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::Sidebar)
            .map(|entry| entry.control_ids.as_slice())
            .filter(|ids| !ids.is_empty())
        else {
            return;
        };
        let Some(pos) =
            focused.and_then(|active| button_ids.iter().position(|item| *item == active))
        else {
            return;
        };
        let down =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
        if down || up {
            let next_pos = if down {
                (pos + 1) % button_ids.len()
            } else {
                (pos + button_ids.len() - 1) % button_ids.len()
            };
            let next_id = button_ids[next_pos];
            self.mark_keyboard_focus_visible(ui.ctx());
            ui.memory_mut(|mem| mem.request_focus(next_id));
        }
    }
}
