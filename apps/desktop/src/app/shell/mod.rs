//! Frame layout selects the active tab and its footer before drawing content.

mod footer;
mod sidebar;
mod status_bar;
mod window;

use crate::{app::App, theme};
use eframe::egui::{self, Stroke, Vec2};

/// Minimum logical window size (width, height in DIP) enforced on native and Wayland viewports.
pub(crate) const MIN_WINDOW_SIZE: [f32; 2] = [1058.0, 570.0];

/// Shared vertical content margin (in DIP) applied across shell panels.
pub(super) const CONTENT_PADDING: i8 = theme::SPACE_MD as i8;

/// Logical dimensions of a single palette template button tile.
pub(super) const PALETTE_BUTTON_SIZE: Vec2 = Vec2::new(46.0, 32.0);

/// Spacing between adjacent palette tiles and action buttons.
pub(super) const PALETTE_GAP: f32 = theme::SPACE_XS;

/// Fixed number of template rows displayed inside the top palette ribbon.
pub(super) const PALETTE_ROWS: usize = 3;

/// Logical DIP width of the left navigation sidebar panel.
pub(super) const SIDEBAR_WIDTH: f32 = 210.0;

/// Logical DIP width of the sidebar when category labels are hidden.
pub(super) const SIDEBAR_COLLAPSED_WIDTH: f32 = 68.0;

/// Logical DIP height of the status bar including its navigation controls.
pub(super) const STATUS_BAR_HEIGHT: f32 = 40.0;

/// Logical DIP height of each category tile button in the left sidebar.
pub(super) const SIDEBAR_BUTTON_HEIGHT: f32 = 34.0;

/// Logical DIP size for category button icons in the left sidebar.
pub(super) const SIDEBAR_CATEGORY_ICON_SIZE: f32 = 20.0;

/// Total vertical height of the top palette ribbon panel including padding.
pub(super) const PALETTE_HEIGHT: f32 = PALETTE_ROWS as f32 * PALETTE_BUTTON_SIZE.y
    + (PALETTE_ROWS - 1) as f32 * PALETTE_GAP
    + 2.0 * CONTENT_PADDING as f32;

impl App {
    /// Renders the window chrome (status bar, sidebar, palette ribbon, footer) and active tab content.
    pub(super) fn draw_shell(&mut self, ui: &mut egui::Ui) {
        self.sync_selection_pin_drag(ui);
        self.keyboard_handled = self.save_format_menu_open;
        self.sync_save_format_menu(ui);
        self.route_menu_navigation(ui);
        self.sync_icon_scale(ui.ctx());
        self.save_clicked = false;
        self.route_source_paste(ui);
        self.reset_mode_popup_if_inactive(ui);
        if self.tab == 0
            && !self.keyboard_handled
            && !self.draft_dirty
            && !self.busy
            && self.pending.is_none()
            && self.matrix_dialog.is_none()
            && self.shortcut_conflict.is_none()
            && self.batch_details.is_none()
            && ui.is_enabled()
            && ui.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas")))
            && !ui.input(|input| {
                input.pointer.any_pressed()
                    || input.pointer.any_released()
                    || input.pointer.any_down()
            })
        {
            self.handle_canvas_keyboard(ui);
            self.keyboard_handled = true;
        }
        self.prepare_canvas_zoom(ui);
        self.sync_render(ui.ctx());
        self.ensure_background_texture(ui.ctx());
        self.sync_accent_style(ui.ctx());
        self.paint_app_background(ui);
        let tokens = self.theme_tokens(ui);
        let status_rect =
            egui::Panel::bottom("app-status")
                .exact_size(STATUS_BAR_HEIGHT)
                .frame(egui::Frame::NONE.fill(tokens.panel_bg).inner_margin(
                    egui::Margin::symmetric(theme::SPACE_LG as i8, theme::SPACE_XS as i8),
                ))
                .show_separator_line(false)
                .show(ui, |ui| self.draw_status_bar(ui))
                .response
                .rect;
        let sidebar_rect = if self.tab == 0 {
            Some(
                egui::Panel::left("app-sidebar")
                    .exact_size(if self.persisted.sidebar_collapsed {
                        SIDEBAR_COLLAPSED_WIDTH
                    } else {
                        SIDEBAR_WIDTH
                    })
                    .resizable(false)
                    .frame(egui::Frame::NONE.fill(tokens.panel_bg).inner_margin(
                        egui::Margin::symmetric(theme::SPACE_LG as i8, CONTENT_PADDING),
                    ))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(
                            !self.busy
                                && self.pending.is_none()
                                && self.matrix_dialog.is_none()
                                && self.shortcut_conflict.is_none()
                                && self.batch_details.is_none(),
                            |ui| self.draw_sidebar(ui),
                        );
                    })
                    .response
                    .rect,
            )
        } else {
            None
        };
        let footer_rect = if matches!(self.tab, 0 | 1) {
            Some(
                egui::Panel::bottom("app-footer")
                    .exact_size(56.0)
                    .frame(egui::Frame::NONE.fill(tokens.panel_bg).inner_margin(
                        egui::Margin::symmetric(theme::SPACE_LG as i8, CONTENT_PADDING),
                    ))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        if self.tab == 1 {
                            self.draw_batch_footer(ui);
                        } else {
                            self.draw_editor_footer(ui);
                        }
                    })
                    .response
                    .rect,
            )
        } else {
            None
        };
        let palette_rect = if self.tab == 0 {
            Some(
                egui::Panel::top("templates-panel")
                    .exact_size(PALETTE_HEIGHT)
                    .frame(egui::Frame::NONE.fill(tokens.panel_bg).inner_margin(
                        egui::Margin::symmetric(theme::SPACE_LG as i8, CONTENT_PADDING),
                    ))
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(
                            !self.busy
                                && self.pending.is_none()
                                && self.matrix_dialog.is_none()
                                && self.shortcut_conflict.is_none()
                                && self.batch_details.is_none(),
                            |ui| self.draw_palette(ui),
                        );
                    })
                    .response
                    .rect,
            )
        } else {
            None
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(tokens.app_bg)
                    .inner_margin(egui::Margin::symmetric(
                        theme::SPACE_LG as i8,
                        if self.tab != 0 {
                            theme::SPACE_LG as i8
                        } else {
                            CONTENT_PADDING
                        },
                    )),
            )
            .show(ui, |ui| {
                ui.add_enabled_ui(
                    !self.busy
                        && self.pending.is_none()
                        && self.matrix_dialog.is_none()
                        && self.shortcut_conflict.is_none()
                        && self.batch_details.is_none(),
                    |ui| match self.tab {
                        0 => self.draw_editor(ui),
                        1 => self.draw_batch_tab(ui),
                        2 => self.draw_settings_tab(ui),
                        3 => self.draw_about_tab(ui),
                        _ => self.draw_editor(ui),
                    },
                );
            });
        self.finish_selection_pin_drag(ui);
        self.sync_save_format_menu(ui);
        self.reset_mode_popup_if_inactive(ui);
        let divider_stroke = Stroke::new(1.0, tokens.border);
        ui.painter().hline(
            status_rect.x_range(),
            status_rect.min.y + 0.5,
            divider_stroke,
        );
        if let Some(rect) = sidebar_rect {
            ui.painter()
                .vline(rect.max.x - 0.5, rect.y_range(), divider_stroke);
        }
        if let Some(rect) = palette_rect {
            ui.painter()
                .hline(rect.x_range(), rect.max.y - 0.5, divider_stroke);
        }
        if let Some(rect) = footer_rect {
            ui.painter()
                .hline(rect.x_range(), rect.min.y + 0.5, divider_stroke);
        }
    }
}
