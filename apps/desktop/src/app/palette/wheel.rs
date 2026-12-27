//! Stops consumed wheel motion and blocked palette smoothing before the next pass.

use crate::app::App;
use eframe::egui::{self, Event, Rect, Vec2};

const PALETTE_WHEEL_ID: &str = "palette-wheel-region";

impl App {
    /// Records the completed layout and outward motion that reached a boundary.
    pub(in crate::app) fn record_palette_wheel(
        &self,
        ui: &egui::Ui,
        viewport: Rect,
        offset: f32,
        max_offset: f32,
        wheel_delta: f32,
    ) {
        let region = PaletteWheelRegion {
            viewport,
            offset,
            max_offset,
            category: self.category.clone(),
            screen: ui.input(|input| input.viewport_rect()),
            pixels_per_point: ui.ctx().pixels_per_point(),
            layer: ui.layer_id(),
            enabled: ui.is_enabled(),
            wheel_delta,
            pass_nr: ui.ctx().cumulative_pass_nr(),
        };
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), region);
        });
    }

    /// Cancels consumed steps and blocked palette motion before fresh wheel input.
    pub(crate) fn prepare_wheel_input(&self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if crate::idle_diagnostics::enabled() {
            for event in &raw.events {
                if let Event::MouseWheel {
                    delta,
                    phase: egui::TouchPhase::Move,
                    ..
                } = event
                {
                    if *delta != Vec2::ZERO {
                        crate::idle_diagnostics::trace(
                            "wheel-step",
                            0,
                            serde_json::json!([delta.x, delta.y]),
                        );
                    }
                }
            }
        }
        let left_menu = crate::ui::scroll::left_scrolling_menu(ctx, raw);
        if crate::ui::scroll::take_consumed_wheel(ctx) || left_menu {
            raw.events.insert(0, cancel_wheel());
        }
        let Some(region) = ctx
            .data(|data| data.get_temp::<PaletteWheelRegion>(egui::Id::unique(PALETTE_WHEEL_ID)))
        else {
            return;
        };
        if region.pass_nr.saturating_add(1) != ctx.cumulative_pass_nr()
            || self.tab != 0
            || self.category != region.category
            || !region.enabled
            || self.busy
            || self.pending.is_some()
            || self.draft_dirty
            || self.matrix_dialog.is_some()
            || self.shortcut_conflict.is_some()
            || self.batch_details.is_some()
            || !raw.focused
            || raw
                .screen_rect
                .is_some_and(|screen| screen != region.screen)
            || ctx.pixels_per_point() != region.pixels_per_point
        {
            return;
        }
        let mut pointer = ctx.input(|input| input.pointer.hover_pos());
        // End the previous outward smoothing before processing a possible reversal.
        if region.is_blocked(region.wheel_delta) {
            raw.events.insert(0, cancel_wheel());
        }
        let mut current_modifiers = ctx.input(|input| input.modifiers);
        let mut accepted_palette_motion = false;
        for event in &mut raw.events {
            match event {
                Event::PointerMoved(position) => pointer = Some(*position),
                Event::PointerGone => pointer = None,
                Event::ModifiersChanged(modifiers) => current_modifiers = *modifiers,
                Event::MouseWheel {
                    delta,
                    modifiers,
                    phase,
                    ..
                } if *phase == egui::TouchPhase::Move
                    && !modifiers.ctrl
                    && !modifiers.command
                    && !current_modifiers.ctrl
                    && !current_modifiers.command
                    && pointer.is_some_and(|position| {
                        region.viewport.contains(position)
                            && ctx.layer_id_at(position) == Some(region.layer)
                    }) =>
                {
                    let motion = delta.x + delta.y;
                    if !accepted_palette_motion && region.is_blocked(motion) {
                        *event = cancel_wheel();
                    } else if motion != 0.0 {
                        // Later events in this batch can reverse the accepted inward motion.
                        accepted_palette_motion = true;
                    }
                }
                _ => {}
            }
        }
    }

    /// Returns the previous completed layout for opt-in native measurements.
    pub(in crate::app) fn palette_wheel_diagnostics(
        &self,
        ctx: &egui::Context,
    ) -> serde_json::Value {
        let region = ctx
            .data(|data| data.get_temp::<PaletteWheelRegion>(egui::Id::unique(PALETTE_WHEEL_ID)));
        region.map_or(serde_json::Value::Null, |region| {
            serde_json::json!({
                "rect": [region.viewport.left(), region.viewport.top(),
                         region.viewport.right(), region.viewport.bottom()],
                "offset": region.offset,
                "max_offset": region.max_offset,
                "category": region.category,
            })
        })
    }
}

#[derive(Clone)]
struct PaletteWheelRegion {
    viewport: Rect,
    offset: f32,
    max_offset: f32,
    category: String,
    screen: Rect,
    pixels_per_point: f32,
    layer: egui::LayerId,
    enabled: bool,
    wheel_delta: f32,
    pass_nr: u64,
}

impl PaletteWheelRegion {
    fn is_blocked(&self, delta: f32) -> bool {
        (delta > 0.0 && self.offset <= 0.0) || (delta < 0.0 && self.offset >= self.max_offset)
    }
}

fn cancel_wheel() -> Event {
    Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::ZERO,
        phase: egui::TouchPhase::Cancel,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    }
}

#[cfg(test)]
mod tests;
