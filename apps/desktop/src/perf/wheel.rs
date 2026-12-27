//! Wheel smoothing, popup ownership, and scroll-boundary guards across egui passes.

mod region;

use super::diagnostics;
use eframe::egui::{self, Event, Rect, Vec2};

use region::HorizontalWheelRegion;

/// Temporary flag consumed by the next wheel input pass.
const CONSUMED_WHEEL: &str = "consumed-wheel-motion";
/// Temporary key for the previous pass's scrolling menu.
const MENU_MOTION_ID: &str = "menu-motion";

/// Clears residual wheel motion and guards the active horizontal region before an egui pass.
pub(crate) fn prepare_input(
    ctx: &egui::Context,
    raw: &mut egui::RawInput,
    horizontal_guard: Option<&str>,
) {
    if diagnostics::enabled() {
        for event in &raw.events {
            if let Event::MouseWheel {
                delta,
                phase: egui::TouchPhase::Move,
                ..
            } = event
            {
                if *delta != Vec2::ZERO {
                    diagnostics::trace("wheel-step", 0, serde_json::json!([delta.x, delta.y]));
                }
            }
        }
    }
    let left_menu = left_scrolling_menu(ctx, raw);
    if take_consumed_wheel(ctx) || left_menu {
        raw.events.insert(0, cancel_wheel());
    }
    let Some(category) = horizontal_guard else {
        return;
    };
    let Some(region) = HorizontalWheelRegion::load(ctx) else {
        return;
    };
    if region.pass_nr.saturating_add(1) != ctx.cumulative_pass_nr()
        || category != region.category
        || !region.enabled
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
    let mut accepted_horizontal_motion = false;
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
                if !accepted_horizontal_motion && region.is_blocked(motion) {
                    *event = cancel_wheel();
                } else if motion != 0.0 {
                    // Later events in this batch can reverse the accepted inward motion.
                    accepted_horizontal_motion = true;
                }
            }
            _ => {}
        }
    }
}

/// Records the completed layout and outward motion that reached a boundary.
pub(crate) fn record_horizontal_wheel(
    ui: &egui::Ui,
    category: &str,
    viewport: Rect,
    offset: f32,
    max_offset: f32,
    wheel_delta: f32,
) {
    let region = HorizontalWheelRegion {
        viewport,
        offset,
        max_offset,
        category: category.to_owned(),
        screen: ui.input(|input| input.viewport_rect()),
        pixels_per_point: ui.ctx().pixels_per_point(),
        layer: ui.layer_id(),
        enabled: ui.is_enabled(),
        wheel_delta,
        pass_nr: ui.ctx().cumulative_pass_nr(),
    };
    region.store(ui.ctx());
}

/// Returns the previous completed layout for opt-in native measurements.
pub(crate) fn horizontal_wheel_diagnostics(ctx: &egui::Context) -> serde_json::Value {
    HorizontalWheelRegion::load(ctx).map_or(serde_json::Value::Null, |region| {
        serde_json::json!({
            "rect": [region.viewport.left(), region.viewport.top(),
                     region.viewport.right(), region.viewport.bottom()],
            "offset": region.offset,
            "max_offset": region.max_offset,
            "category": region.category,
        })
    })
}

/// Keeps a dropdown's residual scroll inside its popup, including the dismissal frame.
/// The popup's inner value reports whether the pointer is over its scroll area.
pub(crate) fn track_popup_scroll(
    ctx: &egui::Context,
    popup_id: egui::Id,
    popup: Option<&egui::InnerResponse<bool>>,
    delta: f32,
) {
    if let Some(list) = popup {
        record_menu_motion(&list.response, Some(popup_id), delta);
        if list.response.contains_pointer() {
            if !list.inner && delta != 0.0 {
                absorb_wheel_step(ctx);
            } else {
                suppress_scroll_delta_y(ctx);
            }
        }
    } else if delta != 0.0 && closed_scrolling_menu(ctx, popup_id) {
        absorb_wheel_step(ctx);
    }
}

/// Absorbs vertical wheel input over a popup without its own scrolling area.
pub(crate) fn absorb_popup_wheel(response: &egui::Response) {
    let ctx = &response.ctx;
    if response.contains_pointer() && ctx.input(|input| input.smooth_scroll_delta().y != 0.0) {
        absorb_wheel_step(ctx);
    }
}

/// Clears the vertical delta and schedules cancellation of residual smoothing for a consumed step.
pub(crate) fn absorb_wheel_step(ctx: &egui::Context) {
    mark_wheel_consumed(ctx);
    suppress_scroll_delta_y(ctx);
}

/// Clears both scroll axes after a consumed zoom step.
pub(crate) fn absorb_zoom_wheel(ctx: &egui::Context) {
    mark_wheel_consumed(ctx);
    ctx.input_mut(|input| {
        input.smooth_scroll_delta = Vec2::ZERO;
    });
}

/// Clears `smooth_scroll_delta.y` so inner controls or scroll boxes do not chain to outer scroll areas.
pub(crate) fn suppress_scroll_delta_y(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        input.smooth_scroll_delta.y = 0.0;
    });
}

/// An unconsumed vertical delta at a list limit would keep smoothing for no visible work.
pub(crate) fn stop_blocked_wheel<Out>(
    ui: &egui::Ui,
    output: &egui::scroll_area::ScrollAreaOutput<Out>,
) {
    let delta = ui.input(|input| input.smooth_scroll_delta().y);
    if delta == 0.0 || !ui.is_enabled() || !ui.rect_contains_pointer(output.inner_rect) {
        return;
    }
    let offset = output.state.clamped_offset().y;
    let limit = (output.content_size.y - output.inner_rect.height()).max(0.0);
    if (delta > 0.0 && offset <= 0.0) || (delta < 0.0 && offset >= limit) {
        absorb_wheel_step(ui.ctx());
    }
}

/// Keeps wheel smoothing from following the pointer out of a menu or surviving its dismissal.
pub(crate) fn record_menu_motion(
    response: &egui::Response,
    popup_id: Option<egui::Id>,
    delta: f32,
) {
    if delta != 0.0 && response.contains_pointer() {
        let ctx = &response.ctx;
        let owner = MenuMotion {
            rect: response.rect,
            layer: response.layer_id,
            pass: ctx.cumulative_pass_nr(),
            popup_id,
        };
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(MENU_MOTION_ID), owner));
    }
}

#[derive(Clone, Copy)]
struct MenuMotion {
    rect: Rect,
    layer: egui::LayerId,
    pass: u64,
    popup_id: Option<egui::Id>,
}

/// Discards only the previous menu's remainder before fresh wheel events.
fn left_scrolling_menu(ctx: &egui::Context, raw: &egui::RawInput) -> bool {
    let Some(motion) =
        ctx.data(|data| data.get_temp::<MenuMotion>(egui::Id::unique(MENU_MOTION_ID)))
    else {
        return false;
    };
    if motion.pass.saturating_add(1) != ctx.cumulative_pass_nr() || !raw.focused {
        return false;
    }
    if motion
        .popup_id
        .is_some_and(|popup_id| !egui::Popup::is_id_open(ctx, popup_id))
    {
        return true;
    }
    let mut pointer = ctx.input(|input| input.pointer.hover_pos());
    for event in &raw.events {
        match event {
            egui::Event::PointerMoved(position) => pointer = Some(*position),
            egui::Event::PointerGone => return true,
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            }
            | egui::Event::PointerButton { .. } => return true,
            _ => {}
        }
    }
    !pointer.is_some_and(|position| {
        motion.rect.contains(position) && ctx.layer_id_at(position) == Some(motion.layer)
    })
}

/// Returns `true` when `popup_id` was scrolling on the previous pass and closed before showing.
fn closed_scrolling_menu(ctx: &egui::Context, popup_id: egui::Id) -> bool {
    let Some(motion) =
        ctx.data(|data| data.get_temp::<MenuMotion>(egui::Id::unique(MENU_MOTION_ID)))
    else {
        return false;
    };
    motion.pass.saturating_add(1) == ctx.cumulative_pass_nr()
        && motion.popup_id == Some(popup_id)
        && !egui::Popup::is_id_open(ctx, popup_id)
}

/// Discrete controls already applied raw wheel input, including steps at their limits.
fn mark_wheel_consumed(ctx: &egui::Context) {
    if ctx.input(|input| input.is_scrolling()) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(CONSUMED_WHEEL), true));
    }
}

/// Ends residual smoothing once, before processing any new input in this batch.
fn take_consumed_wheel(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| data.remove_temp::<bool>(egui::Id::unique(CONSUMED_WHEEL)))
        .unwrap_or(false)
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

/// Access to the stored horizontal region for integration tests.
#[cfg(test)]
pub(crate) mod test_support {
    pub(crate) use super::region::HorizontalWheelRegion;
}
