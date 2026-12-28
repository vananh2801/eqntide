//! Native sizing and egui options.

use super::MIN_WINDOW_SIZE;
use crate::app::App;
use eframe::egui::{self, Vec2};

impl App {
    /// Enforces [`MIN_WINDOW_SIZE`] when viewport size or maximize/fullscreen state changes.
    pub(in crate::app) fn enforce_window_minimum_if_needed(&mut self, ctx: &egui::Context) {
        let state = ctx.input(|input| {
            let viewport = input.viewport();
            let size = viewport.inner_rect.unwrap_or(input.viewport_rect()).size();
            let fullscreen_or_max =
                viewport.maximized == Some(true) || viewport.fullscreen == Some(true);
            (size, fullscreen_or_max)
        });
        if self
            .navigation
            .last_enforced_viewport
            .is_some_and(|(prev_size, prev_flag)| {
                prev_flag == state.1
                    && (prev_size.x - state.0.x).abs() < 0.5
                    && (prev_size.y - state.0.y).abs() < 0.5
            })
        {
            return;
        }
        self.navigation.last_enforced_viewport = Some(state);
        Self::enforce_window_minimum(ctx);
    }

    /// Disables built-in global `egui` UI zoom, quit shortcuts, and automatic window-theme sync across all backends.
    pub(in crate::app) fn configure_egui_options(ctx: &egui::Context) {
        ctx.options_mut(|options| {
            options.zoom_with_keyboard = false;
            options.quit_shortcuts.clear();
            options.sync_window_theme = false;
        });
    }

    /// Applies [`MIN_WINDOW_SIZE`] viewport commands on non-maximized windows.
    pub(in crate::app) fn enforce_window_minimum(ctx: &egui::Context) {
        let request = ctx.input(|input| {
            let viewport = input.viewport();
            if viewport.maximized == Some(true) || viewport.fullscreen == Some(true) {
                return None;
            }
            // Wayland does not provide native inner_rect; the UI viewport still has its size.
            let size = viewport.inner_rect.unwrap_or(input.viewport_rect()).size();
            // Respect a physically smaller display, avoiding resize loops with the compositor.
            let minimum =
                Vec2::from(MIN_WINDOW_SIZE).min(viewport.monitor_size.unwrap_or(Vec2::INFINITY));
            let required = size.max(minimum);
            (required.x > size.x + 0.5 || required.y > size.y + 0.5).then_some((minimum, required))
        });
        if let Some((minimum, required)) = request {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(minimum));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(required));
        }
    }
}
