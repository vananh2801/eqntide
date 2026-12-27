//! Native popup lifecycle: create -> input/UI/platform output -> software paint -> wait.

use super::{
    resolve::{resolve, ResolvedDialogNotice},
    ui::{self, DialogUi},
};
use crate::{
    i18n::Language,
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

/// Returns whether a frame must render directly from `about_to_wait` rather than waiting for `WM_PAINT`.
pub(super) fn should_render_directly_in_about_to_wait(
    shown: bool,
    window_visible: Option<bool>,
) -> bool {
    !shown || window_visible == Some(false)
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
        center_window_on_monitor(&window, event_loop);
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

impl RunningDialog {
    fn render_frame(
        &mut self,
        notice: &ResolvedDialogNotice,
        language: Language,
        event_loop: &ActiveEventLoop,
    ) {
        let input = self.input.take_egui_input(&self.window);
        let output = self.ctx.run_ui(input, |ui| {
            self.ui.draw(ui, notice, language, self.tokens);
        });
        self.input.handle_platform_output_with_event_loop(
            &self.window,
            event_loop,
            output.platform_output,
        );
        self.repaint_at = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .and_then(|viewport| Instant::now().checked_add(viewport.repaint_delay));
        self.pending_deltas.append(output.textures_delta);
        if !self.sized_to_content {
            self.sized_to_content = true;
            if let Some(desired_height) = self.ui.desired_height {
                let current_height =
                    self.window.inner_size().height as f32 / output.pixels_per_point;
                if (desired_height - current_height).abs() > 1.5 {
                    let target = winit::dpi::LogicalSize::new(
                        f64::from(self.logical_width),
                        f64::from(desired_height),
                    );
                    // Update fixed min/max bounds so non-resizable Wayland/X11 windows accept the resize.
                    self.window.set_min_inner_size(Some(target));
                    self.window.set_max_inner_size(Some(target));
                    let _ = self.window.request_inner_size(target);
                    center_window_on_monitor(&self.window, event_loop);
                    self.repaint_at = Some(Instant::now());
                    if self.shown {
                        self.window.request_redraw();
                    }
                    return;
                }
            }
        }
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.painter.paint_and_update_textures(
            output.pixels_per_point,
            self.tokens.app_bg.to_normalized_gamma_f32(),
            &primitives,
            &mut self.pending_deltas,
            &self.window,
            crate::software_painter::FrameChange::Full,
        );
        if !self.shown {
            self.shown = true;
            self.window.set_visible(true);
            self.window.focus_window();
            // Request one visible repaint so Windows DWM presents the software surface reliably.
            self.window.request_redraw();
        }
        if self.ui.closed {
            event_loop.exit();
        }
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
                    // On Windows, hidden windows never receive `WM_PAINT` from `request_redraw()`.
                    // Render directly so the initial pass resizes, paints, and calls `set_visible(true)`.
                    if should_render_directly_in_about_to_wait(
                        running.shown,
                        running.window.is_visible(),
                    ) {
                        running.render_frame(&self.notice, self.settings.language, event_loop);
                        if event_loop.exiting() {
                            return;
                        }
                    } else {
                        running.window.request_redraw();
                    }
                }
            }
            if let Some(deadline) = running.repaint_at {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                return;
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
                if running.shown {
                    running.window.request_redraw();
                } else {
                    running.repaint_at = Some(Instant::now());
                }
                return;
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if running.shown {
                    running.window.request_redraw();
                } else {
                    running.repaint_at = Some(Instant::now());
                }
                return;
            }
            WindowEvent::RedrawRequested => {
                running.render_frame(&self.notice, self.settings.language, event_loop);
                return;
            }
            _ => {}
        }
        if response.repaint {
            if running.shown {
                running.window.request_redraw();
            } else {
                running.repaint_at = Some(Instant::now());
            }
        }
    }
}

fn center_window_on_monitor(window: &Window, event_loop: &ActiveEventLoop) {
    let Some(monitor) = window
        .current_monitor()
        .or_else(|| event_loop.primary_monitor())
    else {
        return;
    };
    let monitor_pos = monitor.position();
    let monitor_size = monitor.size();
    let window_size = window.outer_size();
    let x = monitor_pos.x + (monitor_size.width as i32 - window_size.width as i32) / 2;
    let y = monitor_pos.y + (monitor_size.height as i32 - window_size.height as i32) / 2;
    window.set_outer_position(winit::dpi::PhysicalPosition::new(
        x.max(monitor_pos.x),
        y.max(monitor_pos.y),
    ));
}
