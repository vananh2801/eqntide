//! Canvas-fragment drag ownership, footer feedback, and one-shot snapshot saving.
//!
//! Selected press --> pending --> drag threshold --> snapshot --> footer drop

use super::{normalize, placement::Placement, previews::Preview, App};
use crate::app::AppTab;
use crate::{settings::StartupFocus, theme};
use eframe::egui::{self, emath::GuiRounding as _, Pos2, Rect, Vec2};
use eqntide::MathNode;

/// A selected canvas fragment retained independently of pointer movement and focus.
pub(super) struct SelectionDrag {
    math: MathNode,
    revision: u64,
    active: bool,
    preview: Option<(f32, eqntide::SymbolNotation, Preview)>,
}

impl SelectionDrag {
    /// Drops the cached drag-ghost preview so it re-renders with updated settings.
    pub(super) fn clear_preview(&mut self) {
        self.preview = None;
    }
}

impl App {
    /// Reports whether a canvas fragment is actively being dragged to the footer.
    pub(in crate::app) fn is_selection_pin_dragging(&self) -> bool {
        self.pins
            .selection_drag
            .as_ref()
            .is_some_and(|drag| drag.active)
    }

    /// Cancels invalid gestures before keyboard and canvas input can observe them.
    pub(in crate::app) fn sync_selection_pin_drag(&mut self, ui: &egui::Ui) {
        if ui.input(|input| {
            input.pointer.primary_pressed()
                || (!input.pointer.primary_down() && !input.pointer.primary_released())
        }) {
            self.pins.selection_drag_cancelled = false;
        }
        let Some(drag) = &self.pins.selection_drag else {
            return;
        };
        let invalid = !ui.is_enabled()
            || self.navigation.tab != AppTab::Editor
            || self.office.busy
            || self.source.draft_dirty
            || self.office.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_ui.shortcut_conflict.is_some()
            || self.batch.batch_details.is_some()
            || self.has_pin_removal_confirmation()
            || self.is_pin_picker_open()
            || self.document.editor.revision() != drag.revision
            || ui.input(|input| {
                !input.focused
                    || input.pointer.hover_pos().is_none()
                    || input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::PointerGone))
            });
        let cancelled =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if invalid || cancelled {
            self.pins.selection_drag = None;
            self.pins.selection_drag_cancelled = true;
            ui.ctx().request_repaint();
        }
    }

    /// Claims drags starting on a selection before ordinary caret and selection updates.
    pub(in crate::app) fn handle_selection_pin_drag(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        scale: f32,
    ) -> bool {
        if self.pins.selection_drag_cancelled {
            return true;
        }
        let press = ui.input(|input| input.pointer.primary_pressed()
            && input.events.iter().any(|event| matches!(event, egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, modifiers, .. } if modifiers.is_none())));
        if press && ui.is_enabled() && !self.is_pin_picker_open() {
            if let Some(position) = ui.input(|input| input.pointer.press_origin()) {
                if response.rect.intersect(ui.clip_rect()).contains(position)
                    && self.is_position_on_selection(position, origin, scale)
                {
                    if let Some(math) = self.document.editor.selected_math() {
                        self.pins.selection_drag = Some(SelectionDrag {
                            math: normalize(math),
                            revision: self.document.editor.revision(),
                            active: false,
                            preview: None,
                        });
                    }
                }
            }
        }
        let Some(drag) = &mut self.pins.selection_drag else {
            return false;
        };
        if response.drag_started_by(egui::PointerButton::Primary) {
            drag.active = true;
            ui.ctx().request_repaint();
        }
        let active = drag.active;
        if !active && ui.input(|input| input.pointer.primary_released()) {
            self.pins.selection_drag = None;
        }
        active
    }

    /// Paints guidance after current footer geometry exists and commits valid releases once.
    pub(in crate::app) fn finish_selection_pin_drag(&mut self, ui: &mut egui::Ui) {
        self.sync_selection_pin_drag(ui);
        if !self.is_selection_pin_dragging() {
            return;
        }
        let frame = ui.ctx().cumulative_frame_nr();
        let target = self
            .pins
            .drop_target
            .filter(|(_, target_frame)| *target_frame == frame)
            .map(|(rect, _)| rect);
        let position = ui.input(|input| input.pointer.hover_pos());
        let ready = target
            .zip(position)
            .is_some_and(|(rect, position)| rect.contains(position));
        if let Some(rect) = target {
            self.paint_selection_pin_target(ui, rect, ready);
        }
        self.paint_selection_pin_preview(ui);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if ui.input(|input| input.pointer.primary_released()) {
            let snapshot = self.pins.selection_drag.take().unwrap().math;
            if ready {
                self.pins.placement = Placement::Footer;
                self.navigation.pending_focus_restore = Some(StartupFocus::Canvas);
                self.save_pin_snapshot(snapshot);
            } else {
                self.navigation.pending_focus_restore = Some(StartupFocus::Canvas);
            }
            self.pins.selection_drag_cancelled = true;
            ui.ctx().request_repaint();
        }
    }

    fn paint_selection_pin_target(&mut self, ui: &mut egui::Ui, rect: Rect, ready: bool) {
        let tokens = self.theme_tokens(ui);
        let base = if tokens.dark_mode {
            tokens.card_bg.to_opaque()
        } else {
            egui::Color32::WHITE
        };
        let fill = base.lerp_to_gamma(tokens.accent, if ready { 0.14 } else { 0.06 });
        let outline = base.lerp_to_gamma(tokens.accent, if ready { 0.85 } else { 0.45 });
        let layer = egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("selection-pin-target"),
        );
        let viewport = ui.input(|input| input.viewport_rect());
        let mut overlay = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(viewport));
        overlay.set_clip_rect(viewport);
        let painter = overlay.painter();
        painter.rect_filled(rect, theme::CONTROL_CORNER_RADIUS, fill);
        let stroke = egui::Stroke::new(1.0, outline);
        if ready {
            painter.rect_stroke(
                rect,
                theme::CONTROL_CORNER_RADIUS,
                stroke,
                egui::StrokeKind::Inside,
            );
        } else {
            painter.extend(egui::Shape::dashed_line(
                &crate::ui::layout::rounded_outline(
                    rect.round_to_pixels(ui.pixels_per_point()).shrink(0.5),
                    f32::from(theme::RADIUS_CONTROL) - 0.5,
                ),
                stroke,
                6.0,
                4.0,
            ));
        }
        let pinned = self.pins.selection_drag.as_ref().is_some_and(|drag| {
            self.pins
                .store
                .slots
                .iter()
                .flatten()
                .any(|math| math == &drag.math)
        });
        let icon = if pinned { "pin-pinned" } else { "pin" };
        self.palette
            .ui_icons
            .image(ui.ctx(), icon, 16.0, tokens.accent)
            .paint_at(
                &overlay,
                Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
            );
    }

    fn paint_selection_pin_preview(&mut self, ui: &egui::Ui) {
        let scale = ui.pixels_per_point();
        let notation = self.persisted.symbol_notation;
        let Some(drag) = &mut self.pins.selection_drag else {
            return;
        };
        if !drag
            .preview
            .as_ref()
            .is_some_and(|(cached_scale, cached_notation, _)| {
                *cached_scale == scale && *cached_notation == notation
            })
        {
            drag.preview = Preview::render(ui.ctx(), &drag.math, 300.0, scale, notation)
                .map(|preview| (scale, notation, preview));
        }
        let preview = drag.preview.as_ref().map(|(_, _, preview)| preview.clone());
        if let (Some(preview), Some(position)) =
            (preview, ui.input(|input| input.pointer.hover_pos()))
        {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("selection-pin-preview"),
            ));
            preview.paint(
                &painter,
                Rect::from_min_size(
                    (position + Vec2::splat(12.0)).round_to_pixels(scale),
                    preview.texture.size_vec2() / scale,
                ),
                self.theme_tokens(ui).text_primary.gamma_multiply(0.7),
                self.active_canvas_palette(ui.visuals().dark_mode),
            );
        }
    }
}
