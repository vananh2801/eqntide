//! Native popup lifecycle: create -> input/UI/platform output -> software paint -> wait.

use super::{
    resolve::{resolve, ResolvedDialogNotice},
    ui::{self, DialogUi},
};
use crate::{
    settings::{Settings, ThemeMode},
    software_painter::SoftwarePainter,
    theme::ThemeTokens,
};
use eframe::egui;
use eqntide_bridge::DialogNotifyRequest;
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Theme as WinitTheme, Window, WindowId},
};

/// Runs an isolated software window without starting the editor or bridge.
pub(super) fn run(
    request: DialogNotifyRequest,
    settings: Settings,
    accent_seed: Option<[u8; 3]>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut runner = DialogRunner {
        notice: resolve(request, settings.language),
        settings,
        accent_seed,
        running: None,
        error: None,
    };
    event_loop.run_app(&mut runner)?;
    if let Some(error) = runner.error {
        return Err(error.into());
    }
    Ok(())
}

/// Resolves effective dark mode for the dialog against the persisted theme and OS preference.
pub(super) fn resolve_dark_mode(theme: ThemeMode, system_theme: Option<WinitTheme>) -> bool {
    match theme {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_theme != Some(WinitTheme::Light),
    }
}

struct DialogRunner {
    notice: ResolvedDialogNotice,
    settings: Settings,
    accent_seed: Option<[u8; 3]>,
    running: Option<RunningDialog>,
    error: Option<String>,
}

struct RunningDialog {
    window: Arc<Window>,
    ctx: egui::Context,
    input: egui_winit::State,
    painter: SoftwarePainter,
    ui: DialogUi,
    tokens: ThemeTokens,
    logical_width: f32,
    sized_to_content: bool,
    pending_deltas: egui::TexturesDelta,
    repaint_at: Option<Instant>,
    shown: bool,
}

impl DialogRunner {
    fn create_window(&self, event_loop: &ActiveEventLoop) -> Result<RunningDialog, String> {
        let size = ui::preferred_window_size(&self.notice);
        let dark_mode = resolve_dark_mode(self.settings.theme, event_loop.system_theme());
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        ctx.options_mut(|options| options.sync_window_theme = false);
        ctx.set_theme(if dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        crate::app::register_fonts(&ctx);
        ThemeTokens::apply_style_with_accent(&ctx, self.accent_seed);
        let tokens = ThemeTokens::for_mode_with_accent(dark_mode, self.accent_seed);

        let mut builder = egui::ViewportBuilder::default()
            .with_app_id("eqntide")
            .with_title("EqnTide")
            .with_inner_size(size)
            .with_resizable(false)
            .with_minimize_button(false)
            .with_maximize_button(false)
            .with_always_on_top()
            .with_visible(false);
        if let Ok(icon) =
            eframe::icon_data::from_png_bytes(include_bytes!("../../../../assets/brand/icon.png"))
        {
            builder = builder.with_icon(icon);
        }

        let window = egui_winit::create_window(&ctx, event_loop, &builder)
            .map_err(|error| error.to_string())?;
        let window_theme = if tokens.dark_mode {
            WinitTheme::Dark
        } else {
            WinitTheme::Light
        };
        window.set_theme(Some(window_theme));
        let window = Arc::new(window);

        let painter = SoftwarePainter::new(window.clone())?;
        let input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            Some(window_theme),
            Some(painter.max_texture_side()),
        );
        window.request_redraw();
        Ok(RunningDialog {
            window,
            ctx,
            input,
            painter,
            tokens,
            logical_width: size[0],
            sized_to_content: false,
            pending_deltas: egui::TexturesDelta::default(),
            repaint_at: Some(Instant::now()),
            ui: DialogUi::default(),
            shown: false,
        })
    }
}

impl ApplicationHandler for DialogRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.create_window(event_loop) {
            Ok(running) => self.running = Some(running),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(running) = &mut self.running {
            if let Some(deadline) = running.repaint_at {
                if deadline <= Instant::now() {
                    running.repaint_at = None;
                    running.window.request_redraw();
                } else {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                    return;
                }
            }
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = &mut self.running else {
            return;
        };
        if running.window.id() != window_id {
            return;
        }
        let response = running.input.on_window_event(&running.window, &event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(width), Some(height)) = (
                    std::num::NonZeroU32::new(size.width),
                    std::num::NonZeroU32::new(size.height),
                ) {
                    running.painter.on_window_resized(width, height);
                }
                running.window.request_redraw();
                return;
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                running.window.request_redraw();
                return;
            }
            WindowEvent::RedrawRequested => {
                let input = running.input.take_egui_input(&running.window);
                let output = running.ctx.run_ui(input, |ui| {
                    running
                        .ui
                        .draw(ui, &self.notice, self.settings.language, running.tokens);
                });
                running.input.handle_platform_output_with_event_loop(
                    &running.window,
                    event_loop,
                    output.platform_output,
                );
                running.repaint_at = output
                    .viewport_output
                    .get(&egui::ViewportId::ROOT)
                    .and_then(|viewport| Instant::now().checked_add(viewport.repaint_delay));
                running.pending_deltas.append(output.textures_delta);
                if !running.sized_to_content {
                    running.sized_to_content = true;
                    if let Some(desired_height) = running.ui.desired_height {
                        let current_height =
                            running.window.inner_size().height as f32 / output.pixels_per_point;
                        if (desired_height - current_height).abs() > 1.5 {
                            let target = winit::dpi::LogicalSize::new(
                                f64::from(running.logical_width),
                                f64::from(desired_height),
                            );
                            // Update fixed min/max bounds so non-resizable Wayland/X11 windows accept the resize.
                            running.window.set_min_inner_size(Some(target));
                            running.window.set_max_inner_size(Some(target));
                            let _ = running.window.request_inner_size(target);
                            running.repaint_at = Some(Instant::now());
                            running.window.request_redraw();
                            return;
                        }
                    }
                }
                let primitives = running
                    .ctx
                    .tessellate(output.shapes, output.pixels_per_point);
                running.painter.paint_and_update_textures(
                    output.pixels_per_point,
                    running.tokens.app_bg.to_normalized_gamma_f32(),
                    &primitives,
                    &mut running.pending_deltas,
                    &running.window,
                );
                if !running.shown {
                    running.shown = true;
                    running.window.set_visible(true);
                    running.window.focus_window();
                }
                if running.ui.closed {
                    event_loop.exit();
                }
            }
            _ => {}
        }
        if response.repaint {
            running.window.request_redraw();
        }
    }
}
