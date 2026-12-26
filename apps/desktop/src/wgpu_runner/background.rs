//! Nonvisual background delivery for inactive windows that may never receive redraws.

use super::RunningState;
use eframe::egui;
use winit::event_loop::ActiveEventLoop;

impl RunningState {
    /// Services work and viewport commands without depending on compositor redraws.
    pub(super) fn service_background(&mut self, event_loop: &ActiveEventLoop, force: bool) {
        let focused = self.window.has_focus();
        if focused && !force {
            return;
        }
        // Logic observes focus and viewport state only. Keep queued input for run_ui.
        let input = egui::RawInput {
            focused: self.egui_winit.egui_input().focused,
            viewports: std::iter::once((egui::ViewportId::ROOT, self.viewport_info.clone()))
                .collect(),
            ..Default::default()
        };
        let ctx = self.egui_ctx.clone();
        let output = ctx.run_logic(&input, |ctx| self.app.process_background(ctx));
        // No UI ran, so preserve the existing cursor and IME output. Forward any
        // nonvisual output commands when the next real UI frame is delivered.
        self.egui_ctx.output_mut(|pending| {
            pending.commands.extend(output.platform_output.commands);
        });
        if focused {
            // A logic-only pass does not fulfill the requested UI settling pass.
            self.egui_ctx.request_repaint();
        }
        if let Some(commands) = output.viewport_commands.get(&egui::ViewportId::ROOT) {
            egui_winit::process_viewport_commands(
                &self.egui_ctx,
                &mut self.viewport_info,
                commands.clone(),
                &self.window,
                &mut self.actions_requested,
            );
            if commands.contains(&egui::ViewportCommand::Close) {
                self.should_close = true;
                event_loop.exit();
            }
        }
    }
}
