//! Entry-point placement for footer and caret-anchored formula pickers.

use super::App;
use crate::settings::StartupFocus;
use eframe::egui::{self, Align2, Pos2, Rect};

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
        crate::ui::popup::caret_popup_position(ui, caret, width, inner_height)
    }

    /// Pins the canvas context selection without reusing source focus or dismissing its opening click.
    pub(in crate::app) fn pin_canvas_context_selection(&mut self, context: &egui::Context) {
        self.navigation.active_editor_focus = StartupFocus::Canvas;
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
        self.pins.placement = if self.navigation.active_editor_focus == StartupFocus::Latex {
            Placement::Source
        } else {
            Placement::Canvas
        };
        self.pin_selection();
    }

    /// Records the source caret in window coordinates, reusing a shared calculation when focused.
    pub(in crate::app) fn sync_source_pin_caret(
        &mut self,
        output: &egui::text_edit::TextEditOutput,
        viewport: Rect,
        shared_caret: Option<Rect>,
    ) {
        if let Some(caret) = shared_caret {
            self.pins.source_caret = Some(caret);
            return;
        }
        let needs_fallback = self.pins.source_caret.is_none()
            || (self.pins.open
                && self.pins.placement == Placement::Source
                && self.pins.locked_placement.is_none());
        if needs_fallback {
            if let Some(cursor) = output.cursor_range.or(self.pins.source_cursor) {
                self.pins.source_caret = Some(crate::ui::popup::text_edit_caret_rect(
                    output,
                    cursor.primary,
                    viewport,
                ));
            }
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
    pub(super) fn pin_popup_position(
        &mut self,
        ui: &egui::Ui,
        width: f32,
        inner_height: f32,
    ) -> (Pos2, Align2) {
        if self.pins.placement == Placement::Footer {
            return (
                self.pins.anchor.unwrap_or(egui::pos2(width, 460.0)),
                Align2::RIGHT_BOTTOM,
            );
        }
        if let Some((anchor, pivot)) = self.pins.locked_placement {
            let bounds = crate::ui::popup::caret_popup_bounds(ui);
            let margin = egui::Frame::popup(ui.style()).total_margin().sum();
            let max_height = inner_height + margin.y;
            let ppp = ui.ctx().pixels_per_point();
            return (
                crate::ui::popup::clamp_locked_placement(
                    anchor, pivot, bounds, width, max_height, margin, ppp,
                ),
                pivot,
            );
        }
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
        let placement = match self.pins.placement {
            Placement::Canvas => {
                crate::ui::popup::caret_canvas_pin_position(ui, caret, width, inner_height)
            }
            Placement::Source => self.caret_popup_position(ui, caret, width, inner_height),
            Placement::Footer => unreachable!("footer placement returns early"),
        };
        self.pins.locked_placement = Some(placement);
        placement
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::popup::{
        caret_canvas_command_position, caret_canvas_pin_position, caret_mid_popup_position,
        caret_popup_aligned_top_left, caret_popup_position, caret_popup_top_left,
        clamp_locked_placement, clip_caret_to_viewport, CARET_GAP, TALL_CARET_HEIGHT_THRESHOLD,
        VIEWPORT_MARGIN,
    };
    use eframe::egui::{self, Align2, Pos2, Rect, Vec2};

    fn run_placement<Result>(
        screen: Rect,
        ppp: f32,
        mut measure: impl FnMut(&egui::Ui) -> (Result, Vec2),
    ) -> (Result, Vec2) {
        let context = egui::Context::default();
        context.set_pixels_per_point(ppp);
        let mut out = None;
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                out = Some(measure(ui));
            },
        );
        output.textures_delta.clear();
        out.expect("placement measurement should run")
    }

    #[test]
    fn above_and_below_selection_uses_max_height() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let max_inner_height = 240.0;

        // Space below fits max height -> chooses below.
        let caret_below = Rect::from_min_size(egui::pos2(120.0, 100.0), egui::vec2(2.0, 20.0));
        let ((pos, pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_popup_position(ui, caret_below, 260.0, max_inner_height),
                Vec2::ZERO,
            )
        });
        assert_eq!(pivot, Align2::LEFT_TOP);
        assert_eq!(pos, egui::pos2(120.0, caret_below.bottom() + CARET_GAP));

        // Space below is smaller than max height and smaller than above -> flips above.
        let caret_above = Rect::from_min_size(egui::pos2(120.0, 420.0), egui::vec2(2.0, 20.0));
        let ((pos, pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_popup_position(ui, caret_above, 260.0, max_inner_height),
                Vec2::ZERO,
            )
        });
        assert_eq!(pivot, Align2::LEFT_BOTTOM);
        assert_eq!(pos, egui::pos2(120.0, caret_above.top() - CARET_GAP));
    }

    #[test]
    fn caret_popup_aligned_top_left_centers_textbox_to_right_and_clamps_max_height() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let max_inner_height = 240.0;
        let center_offset = 20.0;

        // Unclamped: left = caret.right() + CARET_GAP, top = caret.center().y - center_offset.
        let caret_mid = Rect::from_min_size(egui::pos2(100.0, 120.0), egui::vec2(2.0, 40.0));
        let ((pos, pivot), margin) = run_placement(screen, 1.0, |ui| {
            let margin = egui::Frame::popup(ui.style()).total_margin().sum();
            (
                caret_popup_aligned_top_left(ui, caret_mid, 240.0, max_inner_height, center_offset),
                margin,
            )
        });
        assert_eq!(pivot, Align2::LEFT_TOP);
        assert_eq!(
            pos,
            egui::pos2(
                caret_mid.right() + CARET_GAP,
                caret_mid.center().y - center_offset,
            )
        );

        // Near bottom-right edge: horizontal clamps to bounds, vertical clamps so max_height fits.
        let caret_bottom = Rect::from_min_size(egui::pos2(740.0, 460.0), egui::vec2(2.0, 40.0));
        let ((pos, pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_popup_aligned_top_left(
                    ui,
                    caret_bottom,
                    240.0,
                    max_inner_height,
                    center_offset,
                ),
                Vec2::ZERO,
            )
        });
        let bounds = screen.shrink(VIEWPORT_MARGIN);
        let max_height = max_inner_height + margin.y;
        assert_eq!(pivot, Align2::LEFT_TOP);
        assert_eq!(
            pos,
            egui::pos2(
                bounds.right() - 240.0 - margin.x,
                bounds.bottom() - max_height,
            )
        );
    }

    #[test]
    fn caret_mid_popup_position_anchors_right_and_midpoint_with_side_selection() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let max_inner_height = 240.0;

        // Space below anchor_y fits max_height -> LEFT_TOP at (caret.right() + CARET_GAP, caret.center().y).
        let caret_top = Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(2.0, 40.0));
        let ((pos, pivot), margin) = run_placement(screen, 1.0, |ui| {
            let margin = egui::Frame::popup(ui.style()).total_margin().sum();
            (
                caret_mid_popup_position(ui, caret_top, 240.0, max_inner_height),
                margin,
            )
        });
        assert_eq!(pivot, Align2::LEFT_TOP);
        assert_eq!(
            pos,
            egui::pos2(caret_top.right() + CARET_GAP, caret_top.center().y)
        );

        // Space below anchor_y < max_height and < above -> LEFT_BOTTOM at caret.center().y.
        let caret_bottom = Rect::from_min_size(egui::pos2(740.0, 460.0), egui::vec2(2.0, 40.0));
        let ((pos, pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_mid_popup_position(ui, caret_bottom, 240.0, max_inner_height),
                Vec2::ZERO,
            )
        });
        let bounds = screen.shrink(VIEWPORT_MARGIN);
        assert_eq!(pivot, Align2::LEFT_BOTTOM);
        assert_eq!(
            pos,
            egui::pos2(bounds.right() - 240.0 - margin.x, caret_bottom.center().y,)
        );
    }

    #[test]
    fn clip_caret_to_viewport_intersects_or_clamps_to_edge() {
        let viewport = Rect::from_min_max(egui::pos2(20.0, 40.0), egui::pos2(300.0, 200.0));

        // Partially crossing top border -> exact intersection.
        let top_crossing = Rect::from_min_max(egui::pos2(80.0, 10.0), egui::pos2(82.0, 100.0));
        assert_eq!(
            clip_caret_to_viewport(top_crossing, viewport),
            Rect::from_min_max(egui::pos2(80.0, 40.0), egui::pos2(82.0, 100.0))
        );

        // Completely above -> clamped onto top edge.
        let above = Rect::from_min_max(egui::pos2(80.0, -20.0), egui::pos2(82.0, 10.0));
        assert_eq!(
            clip_caret_to_viewport(above, viewport),
            Rect::from_min_max(egui::pos2(80.0, 40.0), egui::pos2(82.0, 40.0))
        );

        // Completely below and right -> clamped onto bottom-right corner.
        let below_right = Rect::from_min_max(egui::pos2(350.0, 240.0), egui::pos2(352.0, 280.0));
        assert_eq!(
            clip_caret_to_viewport(below_right, viewport),
            Rect::from_min_max(egui::pos2(300.0, 200.0), egui::pos2(300.0, 200.0))
        );
    }

    #[test]
    fn caret_placement_rounds_to_device_pixels() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let caret = Rect::from_min_size(egui::pos2(101.37, 120.43), egui::vec2(1.0, 20.11));
        for scale in [1.25_f32, 1.5, 2.0] {
            let ((pos_edge, _), _) = run_placement(screen, scale, |ui| {
                (caret_popup_position(ui, caret, 240.0, 200.0), Vec2::ZERO)
            });
            let ((pos_aligned, _), _) = run_placement(screen, scale, |ui| {
                (
                    caret_popup_aligned_top_left(ui, caret, 240.0, 200.0, 18.0),
                    Vec2::ZERO,
                )
            });
            let ((pos_mid, _), _) = run_placement(screen, scale, |ui| {
                (
                    caret_mid_popup_position(ui, caret, 240.0, 200.0),
                    Vec2::ZERO,
                )
            });
            for pos in [pos_edge, pos_aligned, pos_mid] {
                let scaled = pos.to_vec2() * scale;
                assert!(
                    (scaled.x - scaled.x.round()).abs() < 0.001,
                    "unaligned x at {scale}: {pos:?}"
                );
                assert!(
                    (scaled.y - scaled.y.round()).abs() < 0.001,
                    "unaligned y at {scale}: {pos:?}"
                );
            }
        }
    }

    #[test]
    fn canvas_height_adaptive_threshold_switches_at_44_dip() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let width = 320.0;
        let max_inner_height = 170.0;
        let center_offset = 24.0;

        // At and below TALL_CARET_HEIGHT_THRESHOLD (44.0), both command and pin popups anchor below/above at caret.left().
        for height in [18.0_f32, TALL_CARET_HEIGHT_THRESHOLD] {
            let below_caret =
                Rect::from_min_size(egui::pos2(120.0, 100.0), egui::vec2(2.0, height));
            let ((cmd_pos, cmd_pivot), margin) = run_placement(screen, 1.0, |ui| {
                let margin = egui::Frame::popup(ui.style()).total_margin().sum();
                (
                    caret_canvas_command_position(
                        ui,
                        below_caret,
                        width,
                        max_inner_height,
                        center_offset,
                    ),
                    margin,
                )
            });
            assert_eq!(cmd_pivot, Align2::LEFT_TOP);
            assert_eq!(
                cmd_pos,
                egui::pos2(below_caret.left(), below_caret.bottom() + CARET_GAP)
            );

            let ((pin_pos, pin_pivot), _) = run_placement(screen, 1.0, |ui| {
                (
                    caret_canvas_pin_position(ui, below_caret, width, max_inner_height),
                    Vec2::ZERO,
                )
            });
            assert_eq!(pin_pivot, Align2::LEFT_TOP);
            assert_eq!(
                pin_pos,
                egui::pos2(below_caret.left(), below_caret.bottom() + CARET_GAP)
            );

            // Near bottom: command popup keeps LEFT_TOP at max-height top edge above caret; pin flips to LEFT_BOTTOM.
            let near_bottom =
                Rect::from_min_size(egui::pos2(120.0, 500.0), egui::vec2(2.0, height));
            let max_height = max_inner_height + margin.y;
            let ((cmd_above_pos, cmd_above_pivot), _) = run_placement(screen, 1.0, |ui| {
                (
                    caret_canvas_command_position(
                        ui,
                        near_bottom,
                        width,
                        max_inner_height,
                        center_offset,
                    ),
                    Vec2::ZERO,
                )
            });
            assert_eq!(cmd_above_pivot, Align2::LEFT_TOP);
            assert_eq!(
                cmd_above_pos,
                egui::pos2(
                    near_bottom.left(),
                    near_bottom.top() - CARET_GAP - max_height
                )
            );

            let ((pin_above_pos, pin_above_pivot), _) = run_placement(screen, 1.0, |ui| {
                (
                    caret_canvas_pin_position(ui, near_bottom, width, max_inner_height),
                    Vec2::ZERO,
                )
            });
            assert_eq!(pin_above_pivot, Align2::LEFT_BOTTOM);
            assert_eq!(
                pin_above_pos,
                egui::pos2(near_bottom.left(), near_bottom.top() - CARET_GAP)
            );
        }

        // Above TALL_CARET_HEIGHT_THRESHOLD (> 44.0), both switch to right-side midpoint anchoring.
        let boundary_tall = Rect::from_min_size(
            egui::pos2(120.0, 100.0),
            egui::vec2(2.0, TALL_CARET_HEIGHT_THRESHOLD + 0.5),
        );
        let ((boundary_cmd_pos, boundary_cmd_pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_canvas_command_position(
                    ui,
                    boundary_tall,
                    width,
                    max_inner_height,
                    center_offset,
                ),
                Vec2::ZERO,
            )
        });
        assert_eq!(boundary_cmd_pivot, Align2::LEFT_TOP);
        assert_eq!(boundary_cmd_pos.x, boundary_tall.right() + CARET_GAP);

        let tall_caret = Rect::from_min_size(
            egui::pos2(120.0, 100.0),
            egui::vec2(2.0, TALL_CARET_HEIGHT_THRESHOLD + 2.0),
        );
        let ((tall_cmd_pos, tall_cmd_pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_canvas_command_position(
                    ui,
                    tall_caret,
                    width,
                    max_inner_height,
                    center_offset,
                ),
                Vec2::ZERO,
            )
        });
        assert_eq!(tall_cmd_pivot, Align2::LEFT_TOP);
        assert_eq!(
            tall_cmd_pos,
            egui::pos2(
                tall_caret.right() + CARET_GAP,
                tall_caret.center().y - center_offset
            )
        );

        let ((tall_pin_pos, tall_pin_pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_canvas_pin_position(ui, tall_caret, width, max_inner_height),
                Vec2::ZERO,
            )
        });
        assert_eq!(tall_pin_pivot, Align2::LEFT_TOP);
        assert_eq!(
            tall_pin_pos,
            egui::pos2(tall_caret.right() + CARET_GAP, tall_caret.center().y)
        );

        // Direct caret_popup_top_left parity check.
        let small = Rect::from_min_size(egui::pos2(120.0, 100.0), egui::vec2(2.0, 20.0));
        let ((direct_pos, direct_pivot), _) = run_placement(screen, 1.0, |ui| {
            (
                caret_popup_top_left(ui, small, width, max_inner_height),
                Vec2::ZERO,
            )
        });
        assert_eq!(direct_pivot, Align2::LEFT_TOP);
        assert_eq!(
            direct_pos,
            egui::pos2(small.left(), small.bottom() + CARET_GAP)
        );
    }

    #[test]
    fn clamp_locked_placement_preserves_pivot_on_viewport_resize() {
        let bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 400.0)).shrink(8.0);
        let margin = egui::vec2(12.0, 8.0);
        let width = 300.0;
        let max_height = 240.0;

        // Shrinking width & height keeps LEFT_TOP locked without flipping.
        let clamped_below = clamp_locked_placement(
            egui::pos2(420.0, 310.0),
            Align2::LEFT_TOP,
            bounds,
            width,
            max_height,
            margin,
            1.5,
        );
        assert!(clamped_below.x <= bounds.right() - width - margin.x + 0.5);
        assert!(clamped_below.y <= bounds.bottom() - max_height + 0.5);
        assert!(clamped_below.x >= bounds.left() && clamped_below.y >= bounds.top());

        // Shrinking height keeps LEFT_BOTTOM locked without flipping.
        let clamped_above = clamp_locked_placement(
            egui::pos2(420.0, 520.0),
            Align2::LEFT_BOTTOM,
            bounds,
            width,
            max_height,
            margin,
            1.5,
        );
        assert!(clamped_above.x <= bounds.right() - width - margin.x + 0.5);
        assert!(clamped_above.y <= bounds.bottom());
        assert!(clamped_above.y >= bounds.top() + max_height - 0.5);

        // Very short viewport keeps anchor within bounds rather than inverting min/max.
        let tiny_bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 120.0)).shrink(8.0);
        let clamped_tiny_top = clamp_locked_placement(
            egui::pos2(180.0, 80.0),
            Align2::LEFT_TOP,
            tiny_bounds,
            width,
            max_height,
            margin,
            1.0,
        );
        assert_eq!(clamped_tiny_top, tiny_bounds.left_top());
        let clamped_tiny_bottom = clamp_locked_placement(
            egui::pos2(180.0, 200.0),
            Align2::LEFT_BOTTOM,
            tiny_bounds,
            width,
            max_height,
            margin,
            1.0,
        );
        assert_eq!(
            clamped_tiny_bottom,
            egui::pos2(tiny_bounds.left(), tiny_bounds.bottom())
        );
    }
}
