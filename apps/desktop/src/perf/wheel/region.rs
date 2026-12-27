//! Previous-frame horizontal scroll geometry and boundary state.

use eframe::egui::{self, Rect};

/// Temporary context key for the recorded region.
const HORIZONTAL_WHEEL_ID: &str = "palette-wheel-region";

/// Snapshot of the horizontal scroll area used during the next input pass.
#[derive(Clone)]
pub(crate) struct HorizontalWheelRegion {
    /// Visible scrollable rectangle in logical points.
    pub(crate) viewport: Rect,
    /// Current clamped horizontal offset.
    pub(crate) offset: f32,
    /// Upper limit of the horizontal offset.
    pub(crate) max_offset: f32,
    /// Category that produced this layout.
    pub(super) category: String,
    /// Viewport rectangle used when the region was drawn.
    pub(super) screen: Rect,
    /// Pixel scale used when the region was drawn.
    pub(super) pixels_per_point: f32,
    /// Layer that owned scrolling in the region.
    pub(super) layer: egui::LayerId,
    /// Whether the scroll area accepted input.
    pub(crate) enabled: bool,
    /// Wheel motion seen over the region before widgets consumed it.
    pub(crate) wheel_delta: f32,
    /// Egui pass that recorded this region.
    pub(crate) pass_nr: u64,
}

impl HorizontalWheelRegion {
    /// Reads the last recorded horizontal region.
    pub(crate) fn load(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|data| data.get_temp(egui::Id::unique(HORIZONTAL_WHEEL_ID)))
    }

    /// Records the region for input preparation on the following pass.
    pub(crate) fn store(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(HORIZONTAL_WHEEL_ID), self));
    }

    /// Returns whether the delta points outward at a scroll boundary.
    pub(super) fn is_blocked(&self, delta: f32) -> bool {
        (delta > 0.0 && self.offset <= 0.0) || (delta < 0.0 && self.offset >= self.max_offset)
    }
}
