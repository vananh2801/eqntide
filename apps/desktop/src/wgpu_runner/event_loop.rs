//! Native event delivery, generation-aware repaint scheduling, and idle waiting.
//!
//! Events -> background/viewport work -> repaint deadline -> redraw -> wait.

use super::{repaint, DesktopRunner, RunnerUserEvent};
use eframe::egui;
use std::{num::NonZeroU32, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents},
    window::WindowId,
};

impl ApplicationHandler<RunnerUserEvent> for DesktopRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.listen_device_events(DeviceEvents::Never);
        if self.running.is_none() && self.error.is_none() {
            if let Err(err) = self.init_running(event_loop) {
                self.error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {}

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let _ = event;
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: RunnerUserEvent) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        match event {
            RunnerUserEvent::BackgroundWake => {
                if !running.app.tx.has_native_wake() {
                    crate::idle_diagnostics::count("background-already-drained");
                    return;
                }
                running.service_background(event_loop, true);
                if event_loop.exiting() {
                    return;
                }
                crate::idle_diagnostics::count("native-background-wake");
                running.schedule_repaint_now();
            }
            RunnerUserEvent::RequestRepaint {
                when,
                pass_nr,
                immediate,
            } => {
                if crate::idle_diagnostics::enabled() {
                    let gap = running
                        .egui_ctx
                        .cumulative_pass_nr()
                        .saturating_sub(pass_nr)
                        .min(3);
                    crate::idle_diagnostics::count(&format!("repaint-pass-gap:{gap}"));
                }
                crate::idle_diagnostics::count("repaint-delivery");
                if repaint::is_current(running.egui_ctx.cumulative_pass_nr(), pass_nr) {
                    running
                        .schedule
                        .request(running.scroll_animation.wake(pass_nr, when, immediate));
                } else {
                    crate::idle_diagnostics::count("stale-repaint-discarded");
                }
            }
            RunnerUserEvent::AccessKit(ak_event) => match &ak_event.window_event {
                egui_winit::accesskit_winit::WindowEvent::InitialTreeRequested => {
                    running.egui_ctx.enable_accesskit();
                    running.force_paint = true;
                    running.schedule_repaint_now();
                }
                egui_winit::accesskit_winit::WindowEvent::ActionRequested(request) => {
                    running
                        .egui_winit
                        .on_accesskit_action_request(request.clone());
                    running.schedule_repaint_now();
                }
                egui_winit::accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                    running.egui_ctx.disable_accesskit();
                }
            },
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = self.running.as_mut() else {
            return;
        };

        crate::idle_diagnostics::count(match &event {
            WindowEvent::RedrawRequested => "native-redraw",
            WindowEvent::CursorMoved { .. } => "input-pointer",
            WindowEvent::MouseInput { .. } => "input-mouse",
            WindowEvent::MouseWheel { .. } => "input-wheel",
            WindowEvent::KeyboardInput { .. } => "input-keyboard",
            WindowEvent::Ime(winit::event::Ime::Preedit(text, _)) if text.is_empty() => {
                "ime-preedit-empty"
            }
            WindowEvent::Ime(winit::event::Ime::Preedit(_, _)) => "ime-preedit-text",
            WindowEvent::Ime(winit::event::Ime::Commit(_)) => "ime-commit",
            WindowEvent::Ime(_) => "ime-enabled-disabled",
            WindowEvent::Focused(_) => "native-focus",
            WindowEvent::Occluded(_) => "native-occlusion",
            WindowEvent::Resized(_) => "native-resize",
            _ => "native-other",
        });
        if crate::idle_diagnostics::enabled() {
            match &event {
                WindowEvent::MouseWheel { .. } => {
                    crate::idle_diagnostics::trace("input-wheel", 0, serde_json::json!({}));
                }
                WindowEvent::KeyboardInput {
                    event: key_event, ..
                } if key_event.state == winit::event::ElementState::Pressed => {
                    crate::idle_diagnostics::trace("input-keyboard", 0, serde_json::json!({}));
                }
                _ => {}
            }
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            running.render_frame(event_loop);
            return;
        }

        if matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Resized(_)
        ) {
            running.scroll_animation.invalidate_monitor();
        }

        // Moving the window across the desktop does not change client area pixels on Windows/X11/Wayland.
        #[cfg(not(target_os = "macos"))]
        if matches!(event, WindowEvent::Moved(_)) {
            return;
        }

        match &event {
            WindowEvent::CursorEntered { .. } => {
                running.cursor_in_window = true;
            }
            WindowEvent::CursorLeft { .. } => {
                running.cursor_in_window = false;
                running.last_cursor_phys = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Drop winit's synthetic WM_MOUSEMOVE(0, 0) posted on WM_NCLBUTTONDOWN title-bar clicks.
                let is_synthetic_origin = position.x == 0.0
                    && position.y == 0.0
                    && (!running.cursor_in_window
                        || running
                            .last_cursor_phys
                            .is_none_or(|[px, py]| px * px + py * py > 256.0));
                if is_synthetic_origin {
                    return;
                }
                running.cursor_in_window = true;

                if let Some([px, py]) = running.last_cursor_phys {
                    let dx = position.x - px;
                    let dy = position.y - py;
                    if dx * dx + dy * dy < 0.25 {
                        return;
                    }
                }
                running.last_cursor_phys = Some([position.x, position.y]);
            }
            _ => {}
        }

        let mut force_repaint = false;
        match &event {
            WindowEvent::Resized(_) => {
                running.viewport_dirty = true;
                let size = running.window.inner_size();
                if running.last_surface_dims != Some([size.width, size.height]) {
                    if let (Some(width), Some(height)) =
                        (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                    {
                        running.painter.on_window_resized(width, height);
                        running.force_paint = true;
                        force_repaint = true;
                    }
                }
            }
            WindowEvent::Occluded(is_occluded) => {
                running.viewport_dirty = true;
                running.viewport_info.occluded = Some(*is_occluded);
                if !*is_occluded {
                    #[cfg(not(target_os = "windows"))]
                    {
                        running.force_paint = true;
                    }
                    force_repaint = true;
                }
            }
            WindowEvent::Focused(focused) => {
                running.viewport_dirty = true;
                if *focused {
                    force_repaint = true;
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                running.viewport_dirty = true;
                running.force_paint = true;
                force_repaint = true;
            }
            WindowEvent::CloseRequested => {
                running
                    .viewport_info
                    .events
                    .push(egui::ViewportEvent::Close);
                force_repaint = true;
            }
            _ => {}
        }

        let response = running.egui_winit.on_window_event(&running.window, &event);
        if response.repaint || force_repaint {
            running.schedule_repaint_now();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        let now = Instant::now();

        if running.schedule.take_due(now) {
            crate::idle_diagnostics::count("deadline-wakeup");
            // Delayed logic runs at its deadline, not when its request is delivered.
            running.service_background(event_loop, false);
            if event_loop.exiting() {
                return;
            }
            // On Windows, invisible or minimized windows never receive `RedrawRequested` from
            // `window.request_redraw()`. Render directly so the initial frame calls `set_visible(true)`
            // and background events can un-minimize the window.
            let invisible_or_minimized = !running.shown
                || running.window.is_visible() == Some(false)
                || running.window.is_minimized() == Some(true);
            let queue = running.schedule.queue_redraw(running.viewport_dirty);
            if invisible_or_minimized {
                running.render_frame(event_loop);
                if event_loop.exiting() {
                    return;
                }
            } else if queue {
                running.window.request_redraw();
            } else {
                crate::idle_diagnostics::count("redraw-coalesced");
            }
        }

        event_loop.set_control_flow(match running.schedule.deadline() {
            Some(deadline) => ControlFlow::WaitUntil(deadline),
            None => ControlFlow::Wait,
        });
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(mut running) = self.running.take() {
            running.egui_ctx.on_exit();
            running.painter.destroy();
        }
    }
}
