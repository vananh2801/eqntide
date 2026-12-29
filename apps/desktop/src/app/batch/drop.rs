//! Batch workspace geometry and transient native file drop guidance.

use crate::app::{zone_nav::ZoneKind, App, AppTab};
use crate::i18n::TextKey;
use crate::theme;
use eframe::egui::{self, emath::GuiRounding as _, Color32, Pos2, Rect, Stroke, Vec2};

const UPLOAD_ICON_SIZE: f32 = 20.0;

impl App {
    /// Draw Back separately from one stable toolbar-and-queue drop destination.
    pub(in crate::app) fn draw_batch_tab(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let back_resp = self.draw_back_to_editor_button(ui);
        self.register_zone_rect(ZoneKind::BatchToolbar, back_resp.rect);
        self.register_zone_response(ZoneKind::BatchToolbar, &back_resp);
        let workspace = ui.available_rect_before_wrap();
        self.batch.file_drag.target = Some(workspace);
        let enabled = ui.is_enabled()
            && self.navigation.tab == AppTab::Batch
            && !self.batch.batch_run.running;
        let paths = self.batch.file_drag.take_paths(Some(workspace), enabled);
        if !paths.is_empty() {
            self.add_files(paths);
        }
        if enabled && self.batch.file_drag.active {
            if self.batch.file_drag.covered_focus.is_none() {
                self.batch.file_drag.covered_focus = ui.memory(|memory| memory.focused());
            }
            self.draw_batch_drop_overlay(ui, workspace);
            ui.allocate_rect(workspace, egui::Sense::hover());
        } else {
            if let Some(focus) = self.batch.file_drag.covered_focus.take() {
                ui.memory_mut(|memory| memory.request_focus(focus));
            }
            self.draw_batch_contents(ui);
        }
    }

    /// Paint guidance within the destination without covering navigation or footer panels.
    fn draw_batch_drop_overlay(&mut self, ui: &egui::Ui, workspace: Rect) {
        let tokens = self.theme_tokens(ui);
        let ready = self
            .batch
            .file_drag
            .position
            .is_some_and(|position| workspace.contains(position));
        let (base, accent_weight) = if tokens.dark_mode {
            (tokens.card_bg.to_opaque(), if ready { 0.14 } else { 0.05 })
        } else {
            (Color32::WHITE, if ready { 0.12 } else { 0.06 })
        };
        let fill = base.lerp_to_gamma(tokens.accent, accent_weight);
        let outline = base.lerp_to_gamma(tokens.accent, if ready { 0.85 } else { 0.45 });
        let painter = ui.painter().with_clip_rect(workspace);
        if ready {
            painter.rect(
                workspace,
                theme::SURFACE_CORNER_RADIUS,
                fill,
                Stroke::new(1.0, outline),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(workspace, theme::SURFACE_CORNER_RADIUS, fill);
            painter.extend(egui::Shape::dashed_line(
                &crate::ui::layout::rounded_outline(
                    workspace.round_to_pixels(ui.pixels_per_point()).shrink(0.5),
                    f32::from(theme::RADIUS_SURFACE) - 0.5,
                ),
                Stroke::new(1.0, outline),
                6.0,
                4.0,
            ));
        }
        let instruction = if ready {
            self.tr(TextKey::BatchDropRelease)
        } else {
            self.tr(TextKey::BatchDropHint)
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        let galley = painter.layout_no_wrap(instruction.into(), font, tokens.text_primary);
        let size = Vec2::new(
            UPLOAD_ICON_SIZE + theme::SPACE_MD + galley.size().x,
            UPLOAD_ICON_SIZE.max(galley.size().y),
        );
        let content = workspace.shrink(theme::SPACE_LG);
        let origin = content.center() - size * 0.5;
        let icon = Rect::from_min_size(
            Pos2::new(origin.x, content.center().y - UPLOAD_ICON_SIZE * 0.5),
            Vec2::splat(UPLOAD_ICON_SIZE),
        );
        self.palette
            .ui_icons
            .image(ui.ctx(), "file-upload", UPLOAD_ICON_SIZE, tokens.accent)
            .paint_at(ui, icon);
        painter.galley(
            Pos2::new(
                icon.right() + theme::SPACE_MD,
                content.center().y - galley.size().y * 0.5,
            ),
            galley,
            tokens.text_primary,
        );
    }
}
