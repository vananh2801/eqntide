//! Winit event loop runner supporting hardware wgpu rendering with automatic software fallback.
//!
//! Native input/work -> UI -> platform output -> changed paint -> wait/deadline.

mod background;
mod event_loop;

use crate::{
    app::App,
    instance::Instance,
    perf::{damage::FrameChange, ime, pacing},
    software_painter::{SoftwareBackgroundLayer, SoftwarePainter},
    Event, EventSender,
};
use eframe::{egui, egui_wgpu, App as _};
use egui_winit::ActionRequested;
use std::{
    num::{NonZeroU32, NonZeroUsize},
    sync::{mpsc::Receiver, Arc},
    time::Instant,
};
use winit::{
    event_loop::{ActiveEventLoop, DeviceEvents, EventLoop, EventLoopProxy},
    window::Window,
};

/// Startup state taken when the native event loop resumes.
type RunnerInit = (Instance, EventSender<Event>, Receiver<Event>, Vec<String>);

/// Graphics backend selection passed into [`run`].
pub(crate) enum RunnerBackend {
    /// Hardware rendering with optional fallback to software.
    Wgpu {
        /// Settings used to select and initialize the graphics adapter.
        config: Box<egui_wgpu::WgpuConfiguration>,
        /// Whether software fallback is disabled.
        force: bool,
    },
    /// CPU rendering through a software surface.
    Software,
}

/// Starts the native `winit` event loop with the chosen graphics or software backend.
pub(crate) fn run(
    viewport_builder: egui::ViewportBuilder,
    backend: RunnerBackend,
    instance: Instance,
    tx: EventSender<Event>,
    rx: Receiver<Event>,
    args: Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<RunnerUserEvent>::with_user_event().build()?;
    event_loop.listen_device_events(DeviceEvents::Never);
    let proxy = event_loop.create_proxy();
    let mut runner = DesktopRunner {
        viewport_builder,
        backend: Some(backend),
        proxy,
        init: Some((instance, tx, rx, args)),
        running: None,
        error: None,
    };
    event_loop.run_app(&mut runner)?;
    if let Some(err) = runner.error {
        return Err(err.into());
    }
    Ok(())
}

#[derive(Debug)]
enum RunnerUserEvent {
    BackgroundWake,
    RequestRepaint {
        when: Instant,
        pass_nr: u64,
        immediate: bool,
    },
    AccessKit(egui_winit::accesskit_winit::Event),
}

impl From<egui_winit::accesskit_winit::Event> for RunnerUserEvent {
    fn from(event: egui_winit::accesskit_winit::Event) -> Self {
        Self::AccessKit(event)
    }
}

enum RunnerPainter {
    Wgpu(Box<egui_wgpu::winit::Painter>),
    Software(Box<SoftwarePainter>),
}

impl RunnerPainter {
    fn max_texture_side(&self) -> Option<usize> {
        match self {
            Self::Wgpu(painter) => painter.max_texture_side(),
            Self::Software(painter) => Some(painter.max_texture_side()),
        }
    }

    fn set_background(&mut self, bg: Option<SoftwareBackgroundLayer>) {
        if let Self::Software(painter) = self {
            painter.set_background(bg);
        }
    }

    fn on_window_resized(&mut self, width: NonZeroU32, height: NonZeroU32) {
        match self {
            Self::Wgpu(painter) => painter.on_window_resized(egui::ViewportId::ROOT, width, height),
            Self::Software(painter) => painter.on_window_resized(width, height),
        }
    }

    fn paint_and_update_textures(
        &mut self,
        pixels_per_point: f32,
        clear_color: [f32; 4],
        clipped_primitives: &[egui::ClippedPrimitive],
        textures_delta: &mut egui::TexturesDelta,
        window: &Arc<Window>,
        change: FrameChange,
    ) {
        crate::perf::diagnostics::count("paint-present");
        let diagnostics_enabled = crate::perf::diagnostics::enabled();
        let upload_bytes = if diagnostics_enabled {
            textures_delta
                .set
                .values()
                .flat_map(|deltas| deltas.iter())
                .map(|delta| delta.image.size().iter().product::<usize>() * 4)
                .sum::<usize>()
        } else {
            0
        };
        let started = diagnostics_enabled.then(Instant::now);
        match self {
            Self::Wgpu(painter) => {
                painter.paint_and_update_textures(
                    egui::ViewportId::ROOT,
                    pixels_per_point,
                    clear_color,
                    clipped_primitives,
                    textures_delta,
                    Vec::new(),
                    window,
                );
            }
            Self::Software(painter) => {
                painter.paint_and_update_textures(
                    pixels_per_point,
                    clear_color,
                    clipped_primitives,
                    textures_delta,
                    window,
                    change,
                );
            }
        }
        if let Some(started) = started {
            crate::perf::diagnostics::trace(
                "paint-present",
                started.elapsed().as_micros() as u64,
                serde_json::json!({ "upload_bytes": upload_bytes }),
            );
        }
    }

    fn destroy(&mut self) {
        if let Self::Wgpu(painter) = self {
            painter.destroy();
        }
    }
}

struct RunningState {
    egui_ctx: egui::Context,
    window: Arc<Window>,
    egui_winit: egui_winit::State,
    painter: RunnerPainter,
    viewport_info: egui::ViewportInfo,
    actions_requested: Vec<ActionRequested>,
    app: App,
    beginning: Instant,
    last_cursor_phys: Option<[f64; 2]>,
    cursor_in_window: bool,
    schedule: pacing::Schedule,
    scroll_animation: pacing::ScrollAnimation,
    viewport_dirty: bool,
    pending_deltas: egui::TexturesDelta,
    last_shapes: Option<Vec<egui::epaint::ClippedShape>>,
    last_primitives: Option<Vec<egui::epaint::ClippedPrimitive>>,
    last_surface_dims: Option<[u32; 2]>,
    last_ppp: Option<f32>,
    last_clear_color: Option<[f32; 4]>,
    last_ime_state: Option<ime::ImeState>,
    force_paint: bool,
    shown: bool,
    should_close: bool,
}

impl Drop for RunningState {
    fn drop(&mut self) {
        self.pending_deltas.clear();
    }
}

impl RunningState {
    fn schedule_repaint_now(&mut self) {
        self.schedule.request(Instant::now());
    }

    fn render_frame(&mut self, event_loop: &ActiveEventLoop) {
        crate::perf::diagnostics::count("redraw");
        let os_exposure = self.schedule.begin_redraw(Instant::now());

        let inner_size = self.window.inner_size();
        let surface_dims = [inner_size.width, inner_size.height];
        let ppp_now = egui_winit::pixels_per_point(&self.egui_ctx, &self.window);
        let clear_color_now = self.app.clear_color(&self.egui_ctx.global_style().visuals);

        let can_reuse_primitives = os_exposure
            && self.shown
            && !self.viewport_dirty
            && !self.force_paint
            && self.pending_deltas.is_empty()
            && self.egui_winit.egui_input().events.is_empty()
            && self.viewport_info.events.is_empty()
            && self.last_surface_dims == Some(surface_dims)
            && self.last_ppp == Some(ppp_now)
            && self.last_clear_color == Some(clear_color_now)
            && self.last_primitives.is_some();

        if can_reuse_primitives {
            crate::perf::diagnostics::count("cached-exposure");
            let is_minimized = self.window.is_minimized().unwrap_or(false)
                || inner_size.width == 0
                || inner_size.height == 0;
            let is_occluded = self.viewport_info.occluded == Some(true);
            if is_minimized || is_occluded {
                return;
            }
            // On Windows, DWM retains both DX12 swapchains and GDI surfaces across window moves
            // and WM_PAINT. Re-rasterizing unchanged primitives during dragging only burns CPU.
            #[cfg(target_os = "windows")]
            {
                return;
            }
            #[cfg(not(target_os = "windows"))]
            {
                if let Some(primitives) = self.last_primitives.as_ref() {
                    self.painter.set_background(
                        self.app
                            .software_background(&self.egui_ctx.global_style().visuals),
                    );
                    self.painter.paint_and_update_textures(
                        ppp_now,
                        clear_color_now,
                        primitives,
                        &mut self.pending_deltas,
                        &self.window,
                        FrameChange::Unchanged,
                    );
                }
                return;
            }
        }

        #[cfg(not(target_os = "windows"))]
        if os_exposure {
            self.force_paint = true;
        }

        if std::mem::take(&mut self.viewport_dirty) {
            egui_winit::update_viewport_info(
                &mut self.viewport_info,
                &self.egui_ctx,
                &self.window,
                false,
            );
        }

        let is_minimized = self.window.is_minimized().unwrap_or(false)
            || inner_size.width == 0
            || inner_size.height == 0;
        let is_occluded = self.viewport_info.occluded == Some(true);
        let skip_paint = self.shown && (is_minimized || is_occluded);

        let started = crate::perf::diagnostics::enabled().then(Instant::now);
        self.schedule.begin_ui();
        let mut raw_input = self.egui_winit.take_egui_input(&self.window);
        raw_input.time = Some(self.beginning.elapsed().as_secs_f64());
        if is_minimized || is_occluded {
            raw_input.focused = false;
        }
        raw_input.viewports =
            std::iter::once((egui::ViewportId::ROOT, self.viewport_info.clone())).collect();

        self.app.prepare_wheel_input(&self.egui_ctx, &mut raw_input);
        let close_requested = raw_input.viewport().close_requested();
        let pass = self.egui_ctx.cumulative_pass_nr();
        let start = Instant::now();
        let mut moving = false;
        let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
            moving = ui.input(pacing::scroll_only);
            self.app.draw_ui(ui)
        });
        self.scroll_animation
            .record(pass, start, moving && !skip_paint, || {
                let refresh = self
                    .window
                    .current_monitor()
                    .and_then(|monitor| monitor.refresh_rate_millihertz());
                crate::perf::diagnostics::scroll_sample("scroll-refresh-millihertz", || {
                    serde_json::json!(refresh)
                });
                refresh
            });
        if crate::perf::diagnostics::enabled() {
            for cause in self.egui_ctx.repaint_causes() {
                crate::perf::diagnostics::count(&format!("cause:{cause}"));
            }
        }

        self.viewport_info.events.clear();

        if close_requested {
            let canceled = full_output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|out| out.commands.contains(&egui::ViewportCommand::CancelClose));
            if !canceled {
                self.should_close = true;
            }
        }

        let egui::FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        } = full_output;

        self.pending_deltas.append(textures_delta);

        let ime_state = ime::ime_state(platform_output.ime.as_ref(), pixels_per_point);
        ime::prepare_platform_input(&self.egui_ctx, ime_state == self.last_ime_state);
        crate::perf::diagnostics::count(if self.last_ime_state == ime_state {
            "ime-output-unchanged"
        } else {
            "ime-output-changed"
        });
        self.last_ime_state = ime_state;

        self.egui_winit.handle_platform_output_with_event_loop(
            &self.window,
            event_loop,
            platform_output,
        );

        if let Some(root_out) = viewport_output.get(&egui::ViewportId::ROOT) {
            if !root_out.commands.is_empty() {
                egui_winit::process_viewport_commands(
                    &self.egui_ctx,
                    &mut self.viewport_info,
                    root_out.commands.clone(),
                    &self.window,
                    &mut self.actions_requested,
                );
            }
            if root_out.commands.contains(&egui::ViewportCommand::Close) {
                self.should_close = true;
            }
        }

        let actions = std::mem::take(&mut self.actions_requested);
        for action in actions {
            match action {
                ActionRequested::Screenshot { .. } | ActionRequested::PaintWhileHidden => {}
                ActionRequested::Cut => {
                    self.egui_winit
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Cut);
                    self.schedule_repaint_now();
                }
                ActionRequested::Copy => {
                    self.egui_winit
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Copy);
                    self.schedule_repaint_now();
                }
                ActionRequested::Paste => {
                    if let Some(contents) = self.egui_winit.clipboard_text() {
                        let contents = contents.replace("\r\n", "\n");
                        if !contents.is_empty() {
                            self.egui_winit
                                .egui_input_mut()
                                .events
                                .push(egui::Event::Paste(contents));
                            self.schedule_repaint_now();
                        }
                    } else if let Some(image) = self.egui_winit.clipboard_image() {
                        self.egui_winit
                            .egui_input_mut()
                            .events
                            .push(egui::Event::PasteImage(Arc::new(image)));
                        self.schedule_repaint_now();
                    }
                }
            }
        }

        if !skip_paint {
            let clear_color = self.app.clear_color(&self.egui_ctx.global_style().visuals);

            let stable_surface = self.shown
                && self.pending_deltas.is_empty()
                && self.last_surface_dims == Some(surface_dims)
                && self.last_ppp == Some(pixels_per_point)
                && self.last_clear_color == Some(clear_color);
            let unchanged = stable_surface && self.last_shapes.as_ref() == Some(&shapes);

            if !unchanged || self.force_paint {
                show_first_frame(
                    &mut self.shown,
                    || self.window.set_visible(true),
                    || {
                        #[cfg(windows)]
                        self.window.focus_window();
                    },
                );
                let mut change = FrameChange::Full;
                let primitives =
                    if let Some(cached) = self.last_primitives.as_ref().filter(|_| unchanged) {
                        crate::perf::diagnostics::count("geometry-reused");
                        change = FrameChange::Unchanged;
                        cached
                    } else {
                        crate::perf::diagnostics::count("tessellate");
                        let started = crate::perf::diagnostics::enabled().then(Instant::now);
                        self.last_shapes.get_or_insert_default().clone_from(&shapes);
                        if stable_surface && !self.force_paint && !os_exposure {
                            change = FrameChange::Incremental;
                        }
                        let primitives = self
                            .last_primitives
                            .insert(self.egui_ctx.tessellate(shapes, pixels_per_point));
                        if let Some(started) = started {
                            crate::perf::diagnostics::trace(
                                "geometry",
                                started.elapsed().as_micros() as u64,
                                serde_json::Value::Null,
                            );
                        }
                        primitives
                    };
                self.painter.set_background(
                    self.app
                        .software_background(&self.egui_ctx.global_style().visuals),
                );
                self.painter.paint_and_update_textures(
                    pixels_per_point,
                    clear_color,
                    primitives,
                    &mut self.pending_deltas,
                    &self.window,
                    change,
                );
                self.last_surface_dims = Some(surface_dims);
                self.last_ppp = Some(pixels_per_point);
                self.last_clear_color = Some(clear_color);
                self.force_paint = false;
            } else {
                crate::perf::diagnostics::count("unchanged-ui");
            }
        }

        if let Some(started) = started {
            crate::perf::diagnostics::trace(
                "frame-work",
                started.elapsed().as_micros() as u64,
                serde_json::Value::Null,
            );
        }
        if self.should_close {
            self.egui_ctx.on_exit();
            self.painter.destroy();
            event_loop.exit();
        }
    }
}

struct DesktopRunner {
    viewport_builder: egui::ViewportBuilder,
    backend: Option<RunnerBackend>,
    proxy: EventLoopProxy<RunnerUserEvent>,
    init: Option<RunnerInit>,
    running: Option<Box<RunningState>>,
    error: Option<String>,
}

impl DesktopRunner {
    fn init_running(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let Some((instance, tx, rx, args)) = self.init.take() else {
            return Ok(());
        };
        let backend = self.backend.take().unwrap_or(RunnerBackend::Software);

        let egui_ctx = egui::Context::default();
        egui_ctx.set_embed_viewports(false);
        egui_ctx.options_mut(|options| {
            if let Some(passes) = NonZeroUsize::new(2) {
                options.max_passes = passes;
            }
        });

        let builder = self.viewport_builder.clone().with_visible(false);
        let window = egui_winit::create_window(&egui_ctx, event_loop, &builder)
            .map_err(|err| format!("Failed to create window: {err}"))?;
        let window = Arc::new(window);

        let mut viewport_info = egui::ViewportInfo::default();
        egui_winit::update_viewport_info(&mut viewport_info, &egui_ctx, &window, true);
        let ppp = egui_winit::pixels_per_point(&egui_ctx, &window);
        egui_ctx.input_mut(|input| {
            input
                .raw
                .viewports
                .insert(egui::ViewportId::ROOT, viewport_info.clone());
            input.pixels_per_point = ppp;
        });

        let (painter, render_state, is_software) = match backend {
            RunnerBackend::Wgpu { config, force } => {
                let mut config = *config;
                if let egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = config.wgpu_setup {
                    if create_new.display_handle.is_none() {
                        create_new.display_handle =
                            Some(Box::new(event_loop.owned_display_handle()));
                    }
                }
                let mut wgpu_painter = pollster::block_on(egui_wgpu::winit::Painter::new(
                    egui_ctx.clone(),
                    config,
                    false,
                    egui_wgpu::RendererOptions {
                        msaa_samples: 0,
                        depth_stencil_format: None,
                        dithering: false,
                        ..Default::default()
                    },
                ));
                let surface_res = pollster::block_on(
                    wgpu_painter.set_window(egui::ViewportId::ROOT, Some(Arc::clone(&window))),
                );
                let state = wgpu_painter.render_state();
                let resolved_cpu = state.as_ref().is_some_and(|render_state| {
                    let info = render_state.adapter.get_info();
                    info.device_type == egui_wgpu::wgpu::DeviceType::Cpu
                        || crate::app::is_software_adapter_name(&info.name)
                });
                if surface_res.is_ok() && state.is_some() && (force || !resolved_cpu) {
                    (RunnerPainter::Wgpu(Box::new(wgpu_painter)), state, false)
                } else if !force {
                    wgpu_painter.destroy();
                    let sw_painter = SoftwarePainter::new(Arc::clone(&window))?;
                    (RunnerPainter::Software(Box::new(sw_painter)), None, true)
                } else if let Err(err) = surface_res {
                    return Err(format!("Failed to initialize wgpu surface: {err}"));
                } else {
                    return Err("No compatible graphics adapter found for wgpu".into());
                }
            }
            RunnerBackend::Software => {
                let sw_painter = SoftwarePainter::new(Arc::clone(&window))?;
                (RunnerPainter::Software(Box::new(sw_painter)), None, true)
            }
        };

        let mut egui_winit = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            event_loop.system_theme(),
            painter.max_texture_side(),
        );
        egui_winit.init_accesskit(event_loop, &window, self.proxy.clone());

        let proxy = self.proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            crate::perf::diagnostics::repaint(info.current_cumulative_pass_nr, info.delay);
            crate::perf::diagnostics::count(if info.delay.is_zero() {
                "request-immediate"
            } else {
                "request-delayed"
            });
            let when = Instant::now() + info.delay;
            let _ = proxy.send_event(RunnerUserEvent::RequestRepaint {
                when,
                pass_nr: info.current_cumulative_pass_nr,
                immediate: info.delay.is_zero(),
            });
        });

        let background_proxy = self.proxy.clone();
        tx.attach_native(move || {
            let _ = background_proxy.send_event(RunnerUserEvent::BackgroundWake);
        });

        let app = App::new_with_state(
            &egui_ctx,
            render_state.as_ref(),
            is_software,
            instance,
            tx,
            rx,
            args,
        );

        let now = Instant::now();
        let mut schedule = pacing::Schedule::default();
        schedule.request(now);
        self.running = Some(Box::new(RunningState {
            egui_ctx,
            window,
            egui_winit,
            painter,
            viewport_info,
            actions_requested: Vec::new(),
            app,
            beginning: now,
            last_cursor_phys: None,
            cursor_in_window: false,
            schedule,
            scroll_animation: Default::default(),
            viewport_dirty: true,
            pending_deltas: egui::TexturesDelta::default(),
            last_shapes: None,
            last_primitives: None,
            last_surface_dims: None,
            last_ppp: None,
            last_clear_color: None,
            last_ime_state: None,
            force_paint: true,
            shown: false,
            should_close: false,
        }));
        Ok(())
    }
}

fn show_first_frame(shown: &mut bool, show: impl FnOnce(), activate: impl FnOnce()) {
    if !*shown {
        show();
        // Windows ignores activation while the native window is hidden.
        activate();
        *shown = true;
    }
}

#[cfg(test)]
mod tests {
    use super::show_first_frame;
    use eframe::egui;
    use std::num::NonZeroUsize;

    #[test]
    fn first_show_runs_once_across_repaints() {
        let mut shown = false;
        let events = std::cell::RefCell::new(Vec::new());
        for _ in 0..3 {
            show_first_frame(
                &mut shown,
                || events.borrow_mut().push("show"),
                || events.borrow_mut().push("activate"),
            );
        }
        assert!(shown);
        assert_eq!(events.into_inner(), ["show", "activate"]);
    }

    #[test]
    fn set_theme_command_survives_multipass_layout_without_idle_redundancy() {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        ctx.options_mut(|options| {
            if let Some(passes) = NonZeroUsize::new(2) {
                options.max_passes = passes;
            }
            options.sync_window_theme = false;
        });

        for system_theme in [
            egui::SystemTheme::SystemDefault,
            egui::SystemTheme::Light,
            egui::SystemTheme::Dark,
        ] {
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(system_theme));
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                if ui.ctx().current_pass_index() == 0 {
                    ui.ctx()
                        .request_discard("verify multipass SetTheme preservation");
                }
            });
            output.textures_delta.clear();
            let set_themes: Vec<_> = output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .into_iter()
                .flat_map(|viewport| viewport.commands.iter())
                .filter_map(|command| match command {
                    egui::ViewportCommand::SetTheme(theme) => Some(*theme),
                    _ => None,
                })
                .collect();
            assert_eq!(set_themes, vec![system_theme]);

            let mut idle_output = ctx.run_ui(egui::RawInput::default(), |_| {});
            idle_output.textures_delta.clear();
            let idle_themes: Vec<_> = idle_output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .into_iter()
                .flat_map(|viewport| viewport.commands.iter())
                .filter_map(|command| match command {
                    egui::ViewportCommand::SetTheme(theme) => Some(*theme),
                    _ => None,
                })
                .collect();
            assert!(idle_themes.is_empty());
        }
    }
}
