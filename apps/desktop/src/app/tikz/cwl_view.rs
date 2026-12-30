//! Inline `.cwl` file list styled consistently with the Pinned Formulas picker.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::TextKey,
    perf::tooltip::attach_hover_text,
    theme,
    ui::{self, scroll},
};
use eframe::egui::{self, Align2, CornerRadius, Rect, Vec2};
use std::path::PathBuf;

const CWL_INNER_MARGIN: egui::Margin = egui::Margin::symmetric(8, 8);
const NUMBER_WIDTH: f32 = 28.0;
const NAME_LEFT_PADDING: f32 = 8.0;
const ACTION_GAP: f32 = 6.0;
const ACTION_RIGHT_PADDING: f32 = 4.0;
const ROW_FONT_SIZE: f32 = 13.0;

impl App {
    /// Opens the inline `.cwl` manager inside the left TikZ pane and refreshes the list.
    pub(super) fn open_tikz_cwl_manager(&mut self, ctx: &egui::Context) {
        self.reset_tikz_completion();
        self.tikz.save_menu_open = false;
        self.tikz.template_draft = None;
        self.tikz.template_error = None;
        self.tikz.template_missing_placeholder_warning = false;
        self.tikz.cwl_error = None;
        self.tikz.cwl_manager_open = true;
        self.tikz.vocab.refresh_cwl_files();
        ctx.request_repaint();
    }

    /// Closes the inline `.cwl` manager and restores focus to the TikZ code input.
    pub(super) fn close_tikz_cwl_manager(&mut self, ctx: &egui::Context) {
        self.tikz.cwl_manager_open = false;
        self.tikz.cwl_error = None;
        self.tikz.focus_editor = true;
        self.restore_tikz_code_focus(ctx);
    }

    /// Draws the inline `.cwl` manager header and Pinned-Formulas-styled file list.
    pub(super) fn draw_tikz_cwl_manager(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        let enabled = self.tikz_controls_enabled();
        let keyboard_available = ui.is_enabled()
            && enabled
            && !self.navigation.keyboard_handled
            && !self.navigation.zone_nav.overlay_open
            && !self.is_zone_nav_blocked(ui.ctx());
        if keyboard_available
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close_tikz_cwl_manager(ui.ctx());
            return;
        }

        let mut add_clicked = false;
        let mut save_clicked = false;
        let mut add_id: Option<egui::Id> = None;
        let header = ui
            .horizontal(|ui| {
                ui.set_height(theme::BUTTON_HEIGHT);
                ui.add_enabled_ui(enabled, |ui| {
                    let add_response = attach_hover_text(
                        ui::buttons::standard_button(ui, self.tr(TextKey::TikzCwlAddButton)),
                        self.tr(TextKey::TikzAddCwlTooltip),
                    );
                    self.register_zone_response(ZoneKind::TikzHeader, &add_response);
                    add_id = Some(add_response.id);
                    if add_response.clicked() {
                        add_clicked = true;
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        let save_response =
                            ui::buttons::standard_button(ui, self.tr(TextKey::CommonSave));
                        self.register_zone_response(ZoneKind::TikzHeader, &save_response);
                        if save_response.clicked() {
                            save_clicked = true;
                        }
                    });
                });
            })
            .response;
        self.register_zone_rect(ZoneKind::TikzHeader, header.rect);
        if let Some(id) = add_id {
            self.set_zone_default(ZoneKind::TikzHeader, id);
        }
        ui.add_space(theme::SPACE_XS);
        if save_clicked {
            self.close_tikz_cwl_manager(ui.ctx());
            return;
        }
        if add_clicked {
            self.spawn_tikz_cwl_picker();
        }

        if let Some(error) = &self.tikz.cwl_error {
            let message = error.localized(self.persisted.language);
            attach_hover_text(
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&message).color(ui.visuals().error_fg_color),
                    )
                    .truncate(),
                ),
                &message,
            );
            ui.add_space(theme::SPACE_XS);
        }

        let pal = self.active_canvas_palette(tokens.dark_mode);
        let colors = self.tikz.layout.palette(tokens, pal).1;
        let entries = self.tikz.vocab.cwl_files().to_vec();
        let box_size = ui.available_size().max(Vec2::ZERO);
        let scroll_height = box_size.y;
        let mut remove_path: Option<PathBuf> = None;

        let list_frame = egui::Frame::new()
            .fill(colors.code_bg)
            .corner_radius(CornerRadius::ZERO)
            .show(ui, |ui| {
                ui.set_min_size(box_size);
                ui.set_max_width(box_size.x);
                ui.set_max_height(scroll_height);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                let area = egui::ScrollArea::vertical()
                    .id_salt("tikz-cwl-scroll")
                    .max_width(box_size.x)
                    .max_height(scroll_height)
                    .min_scrolled_height(scroll_height)
                    .auto_shrink([false, false]);
                scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                    egui::Frame::NONE
                        .inner_margin(CWL_INNER_MARGIN)
                        .show(ui, |ui| {
                            let inner_width = ui.available_width();
                            ui.set_min_width(inner_width);
                            ui.set_max_width(inner_width);
                            ui.add_enabled_ui(enabled, |ui| {
                                if entries.is_empty() {
                                    ui.add_space(theme::SPACE_XS);
                                    ui.label(
                                        egui::RichText::new(self.tr(TextKey::TikzCwlEmpty))
                                            .font(egui::FontId::proportional(ROW_FONT_SIZE))
                                            .color(tokens.text_muted),
                                    );
                                } else {
                                    for (index, entry) in entries.iter().enumerate() {
                                        let trash_response = self.draw_cwl_entry_row(
                                            ui,
                                            tokens,
                                            index,
                                            inner_width,
                                            &entry.name,
                                        );
                                        self.register_zone_response(
                                            ZoneKind::TikzCode,
                                            &trash_response,
                                        );
                                        if trash_response.clicked() {
                                            remove_path = Some(entry.path.clone());
                                        }
                                    }
                                }
                            });
                        });
                });
            });

        if !entries.is_empty() {
            self.register_zone_rect(ZoneKind::TikzCode, list_frame.response.rect);
        }
        if let Some(path) = remove_path {
            self.remove_tikz_cwl_file(&path);
            ui.ctx().request_repaint();
        }
    }

    fn draw_cwl_entry_row(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        index: usize,
        width: f32,
        name: &str,
    ) -> egui::Response {
        let can_manage = ui.is_enabled();
        let row_height = (ui.text_style_height(&egui::TextStyle::Button)
            + ui.spacing().button_padding.y * 2.0)
            .ceil();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_height), egui::Sense::hover());
        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("tikz-cwl-row", index))
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let ui = &mut row_ui;

        let actions_width = theme::COMPACT_BUTTON_HEIGHT + ACTION_RIGHT_PADDING;
        let label_rect = Rect::from_min_max(
            egui::pos2(rect.left() + NUMBER_WIDTH, rect.top()),
            egui::pos2(
                (rect.right() - actions_width - ACTION_GAP).max(rect.left() + NUMBER_WIDTH),
                rect.bottom(),
            ),
        );
        let row_hovered = can_manage && ui.rect_contains_pointer(label_rect);
        if row_hovered {
            ui.painter().rect_filled(
                label_rect,
                theme::COMPACT_CORNER_RADIUS,
                ui.visuals().widgets.hovered.weak_bg_fill,
            );
        }

        ui.painter().text(
            egui::pos2(rect.left() + NUMBER_WIDTH * 0.5, rect.center().y),
            Align2::CENTER_CENTER,
            format!("{}", index + 1),
            egui::FontId::proportional(ROW_FONT_SIZE),
            tokens.text_muted,
        );

        let text_rect = Rect::from_min_max(
            egui::pos2(
                (label_rect.left() + NAME_LEFT_PADDING).min(label_rect.right()),
                label_rect.top(),
            ),
            label_rect.max,
        );
        let mut text_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        attach_hover_text(
            text_ui.add(
                egui::Label::new(
                    egui::RichText::new(name)
                        .font(egui::FontId::proportional(ROW_FONT_SIZE))
                        .color(tokens.text_primary),
                )
                .truncate(),
            ),
            name,
        );

        let trash_rect = Rect::from_center_size(
            egui::pos2(
                rect.right() - ACTION_RIGHT_PADDING - theme::COMPACT_BUTTON_HEIGHT * 0.5,
                rect.center().y,
            ),
            Vec2::splat(theme::COMPACT_BUTTON_HEIGHT),
        );
        let trash_tint = if !can_manage {
            tokens.text_disabled
        } else if ui.rect_contains_pointer(trash_rect) {
            tokens.error_fg
        } else {
            tokens.text_primary.gamma_multiply(0.8)
        };
        let image =
            self.palette
                .ui_icons
                .image(ui.ctx(), "trash", ui::icons::UI_ICON_SIZE, trash_tint);
        ui.spacing_mut().button_padding = Vec2::splat(2.0);
        let tooltip = format!("{} ({name})", self.tr(TextKey::TikzCwlRemoveTooltip));
        let trash = ui
            .add_enabled_ui(can_manage, |ui| {
                ui.put(
                    trash_rect,
                    egui::Button::new(image).frame_when_inactive(false),
                )
            })
            .inner;
        ui::focus::paint_response_focus_ring(
            ui,
            &trash,
            theme::COMPACT_CORNER_RADIUS,
            tokens,
            false,
        );
        attach_hover_text(trash, &tooltip)
    }
}
