//! Entry-point placement for footer and caret-anchored formula pickers.

use super::{popup::PICKER_LIST_HEIGHT, App};
use crate::settings::StartupFocus;
use eframe::egui::{self, emath::GuiRounding as _, Align2, Pos2, Rect};

const CARET_GAP: f32 = 6.0;

/// Surface that determines where a picker opens.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Placement {
    /// Preserve the footer pin button's existing upward alignment.
    #[default]
    Footer,
    /// Open beside the visual equation caret.
    Canvas,
    /// Open beside the source TextEdit caret.
    Source,
}

impl App {
    /// Positions a caret-anchored popup above or below `caret`, clamped within the viewport.
    pub(in crate::app) fn caret_popup_position(
        &self,
        ui: &egui::Ui,
        caret: Rect,
        width: f32,
        inner_height: f32,
    ) -> (Pos2, Align2) {
        let bounds = ui.input(|input| input.viewport_rect()).shrink(8.0);
        let margin = egui::Frame::popup(ui.style()).total_margin().sum();
        let height = inner_height + margin.y;
        let left = caret.left().clamp(
            bounds.left(),
            (bounds.right() - width - margin.x).max(bounds.left()),
        );
        let below = bounds.bottom() - caret.bottom() - CARET_GAP;
        let above = caret.top() - bounds.top() - CARET_GAP;
        let (position, pivot) = if below >= height || below >= above {
            (
                egui::pos2(left, caret.bottom() + CARET_GAP),
                Align2::LEFT_TOP,
            )
        } else {
            (
                egui::pos2(left, caret.top() - CARET_GAP),
                Align2::LEFT_BOTTOM,
            )
        };
        (position.round_to_pixels(ui.ctx().pixels_per_point()), pivot)
    }
    /// Pins the canvas context selection without reusing source focus or dismissing its opening click.
    pub(in crate::app) fn pin_canvas_context_selection(&mut self, context: &egui::Context) {
        self.active_editor_focus = StartupFocus::Canvas;
        self.pin_selection_at_caret();
        context.memory_mut(|memory| {
            memory.request_focus(Self::editor_focus_id(StartupFocus::Canvas));
        });
        if self.pins.open {
            self.pins.opening_frame = Some(context.cumulative_frame_nr());
        }
    }

    /// Pins or opens navigation beside the active editor's caret.
    pub(in crate::app) fn pin_selection_at_caret(&mut self) {
        self.pins.placement = if self.active_editor_focus == StartupFocus::Latex {
            Placement::Source
        } else {
            Placement::Canvas
        };
        self.pin_selection();
    }

    /// Records the source caret in window coordinates, including text scrolling and wrapping.
    pub(in crate::app) fn sync_source_pin_caret(
        &mut self,
        output: &egui::text_edit::TextEditOutput,
    ) {
        if let Some(cursor) = output.cursor_range.or(self.pins.source_cursor) {
            self.pins.source_caret = Some(
                output
                    .galley
                    .pos_from_cursor(cursor.primary)
                    .translate(output.galley_pos.to_vec2()),
            );
        }
    }

    /// Draws a keyboard-opened picker after its editor has resolved the current caret position.
    pub(in crate::app) fn draw_editor_pin_popup(&mut self, ui: &mut egui::Ui, source: bool) {
        let placement = if source {
            Placement::Source
        } else {
            Placement::Canvas
        };
        if self.pins.open
            && self.pins.placement == placement
            && !self.has_pin_removal_confirmation()
        {
            if self.pins.picker_caret.is_none() {
                self.pins.picker_caret = if source {
                    self.pins.source_caret
                } else {
                    self.pins.canvas_caret
                };
            }
            self.draw_pin_popup(ui);
        }
    }

    /// Updates visual caret geometry even while pin navigation hides its blinking bar.
    pub(in crate::app) fn sync_canvas_pin_caret(&mut self, caret: Rect) {
        self.pins.canvas_caret = Some(caret);
    }

    /// Selects a nearby side of the caret while keeping the popup within the app window.
    pub(super) fn pin_popup_position(&self, ui: &egui::Ui, width: f32) -> (Pos2, Align2) {
        let caret = match self.pins.placement {
            Placement::Footer => None,
            Placement::Canvas => self.pins.picker_caret.or(self.pins.canvas_caret),
            Placement::Source => self.pins.picker_caret.or(self.pins.source_caret),
        };
        let Some(caret) = caret else {
            return (
                self.pins.anchor.unwrap_or(egui::pos2(width, 460.0)),
                Align2::RIGHT_BOTTOM,
            );
        };
        let line_height =
            ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
        let inner_height = PICKER_LIST_HEIGHT
            + line_height
                * if self.pins.pending.is_some() {
                    2.0
                } else {
                    1.0
                };
        self.caret_popup_position(ui, caret, width, inner_height)
    }
}
