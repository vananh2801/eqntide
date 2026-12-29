//! Route zoom before footer layout when the last canvas hit area is still valid.

use super::{ctrl_wheel_steps, step_snapped_value, App, Instant};
use eframe::egui;

/// The last completed canvas layout and any zoom already applied in this pass.
#[derive(Default)]
pub(in crate::app) struct CanvasWheel {
    region: Option<Region>,
    prepared: Option<f32>,
}

impl App {
    /// Applies raw steps once, retaining the original zoom for pointer anchoring.
    pub(in crate::app) fn prepare_canvas_zoom(&mut self, ui: &egui::Ui) {
        self.canvas_render.canvas_wheel.prepared = None;
        let Some(region) = self.canvas_render.canvas_wheel.region.take() else {
            return;
        };
        if !self.is_editor_interactive()
            || !ui.is_enabled()
            || !ui.input(|input| {
                input.focused
                    && !input.pointer.any_pressed()
                    && !input.pointer.any_released()
                    && input.raw.events.iter().any(|event| {
                        matches!(event,
                        egui::Event::MouseWheel { modifiers, delta, .. }
                        if delta.y != 0.0 && (modifiers.ctrl || modifiers.command
                            || input.modifiers.ctrl || input.modifiers.command))
                    })
            })
            || region.pass.saturating_add(1) != ui.ctx().cumulative_pass_nr()
            || region.screen != ui.input(|input| input.viewport_rect())
            || region.scale != ui.ctx().pixels_per_point()
            || region.collapsed != self.persisted.sidebar_collapsed
            || !ui.ctx().rect_contains_pointer(region.layer, region.rect)
        {
            return;
        }
        self.canvas_render.canvas_wheel.prepared =
            Some(self.apply_canvas_wheel(ui, region.scroll_id));
    }

    /// Falls back to current geometry on first layout, resize or a change of view.
    pub(super) fn canvas_zoom_anchor(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        scroll_id: egui::Id,
    ) -> Option<f32> {
        self.canvas_render.canvas_wheel.region = ui.is_enabled().then(|| Region {
            rect: ui.clip_rect().intersect(rect),
            layer: ui.layer_id(),
            scroll_id,
            pass: ui.ctx().cumulative_pass_nr(),
            screen: ui.input(|input| input.viewport_rect()),
            scale: ui.ctx().pixels_per_point(),
            collapsed: self.persisted.sidebar_collapsed,
        });
        if let Some(previous) = self.canvas_render.canvas_wheel.prepared.take() {
            return (previous != self.persisted.zoom).then_some(previous);
        }
        if !ui.is_enabled() || !ui.rect_contains_pointer(rect) {
            return None;
        }
        let previous = self.apply_canvas_wheel(ui, scroll_id);
        if previous == self.persisted.zoom {
            return None;
        }
        // Only a late zoom needs to correct a footer already laid out this pass.
        ui.ctx()
            .request_discard("synchronize canvas zoom and footer");
        if !ui.ctx().will_discard() {
            ui.ctx().request_repaint();
        }
        Some(previous)
    }

    /// Applies discrete zoom steps and schedules the resulting update.
    fn apply_canvas_wheel(&mut self, ui: &egui::Ui, scroll_id: egui::Id) -> f32 {
        let previous = self.persisted.zoom;
        let steps = ctrl_wheel_steps(ui, scroll_id.with("ctrl-wheel-accum"));
        if steps != 0 {
            self.persisted.zoom = step_snapped_value(
                previous,
                steps,
                crate::ui::scroll::ZOOM_STEPS_PER_UNIT,
                crate::settings::ZOOM_RANGE,
            );
            if previous != self.persisted.zoom {
                self.save_wheel_zoom();
                self.schedule_zoom_reraster(ui.ctx(), Instant::now());
            }
        }
        previous
    }
}

struct Region {
    rect: egui::Rect,
    layer: egui::LayerId,
    scroll_id: egui::Id,
    pass: u64,
    screen: egui::Rect,
    scale: f32,
    collapsed: bool,
}
