//! Opt-in native wgpu/glow screenshot verification using the real desktop UI.

use super::super::*;
use crate::app::AppTab;
use std::{path::PathBuf, sync::mpsc, time::Duration};

#[test]
#[ignore = "Requires a desktop session and EQNTIDE_ICON_CAPTURE_DIR; select backend with EQNTIDE_ICON_CAPTURE_BACKEND"]
fn native_icon_capture() {
    let directory = PathBuf::from(std::env::var("EQNTIDE_ICON_CAPTURE_DIR").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let backend = std::env::var("EQNTIDE_ICON_CAPTURE_BACKEND").unwrap_or_else(|_| "wgpu".into());
    let options = eframe::NativeOptions {
        renderer: if backend == "glow" {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(MIN_WINDOW_SIZE)
            .with_clamp_size_to_monitor_size(false),
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(target_os = "linux")]
            {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11().with_any_thread(true);
            }
            #[cfg(not(target_os = "linux"))]
            let _ = builder;
        })),
        ..Default::default()
    };
    let (sender, receiver) = mpsc::channel();
    let cases = [1.0_f32, 1.25, 1.5, 2.0, 3.0]
        .into_iter()
        .flat_map(|scale| {
            [false, true].into_iter().flat_map(move |dark| {
                ["Fractions", "Functions", "Integrals", "Greek", "About"]
                    .into_iter()
                    .map(move |category| (scale, dark, category))
            })
        })
        .collect();
    eframe::run_native(
        "EqnTide icon verification",
        options,
        Box::new(move |creation| {
            ThemeTokens::apply_style(&creation.egui_ctx);
            if let Some(state) = &creation.wgpu_render_state {
                println!("Adapter: {:?}", state.adapter.get_info());
            }
            let mut app = crate::app::tests::helpers::app();
            app.office.bridge_ready = true;
            Ok(Box::new(CaptureApp {
                app,
                directory,
                cases,
                index: 0,
                frames: 0,
                requested: false,
                sender,
                receiver,
                records: Vec::new(),
            }))
        }),
    )
    .unwrap();
}

struct CaptureApp {
    app: App,
    directory: PathBuf,
    cases: Vec<(f32, bool, &'static str)>,
    index: usize,
    frames: usize,
    requested: bool,
    sender: mpsc::Sender<serde_json::Value>,
    receiver: mpsc::Receiver<serde_json::Value>,
    records: Vec<serde_json::Value>,
}

impl eframe::App for CaptureApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Ok(record) = self.receiver.try_recv() {
            self.records.push(record);
            self.index += 1;
            self.frames = 0;
            self.requested = false;
        }
        let Some(&(scale, dark, category)) = self.cases.get(self.index) else {
            std::fs::write(
                self.directory.join("captures.json"),
                serde_json::to_vec_pretty(&self.records).unwrap(),
            )
            .unwrap();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        if self.frames == 0 {
            ctx.set_zoom_factor(scale / ctx.native_pixels_per_point().unwrap_or(1.0));
            ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            self.app.navigation.tab = if category == "About" {
                AppTab::About
            } else {
                AppTab::Editor
            };
            if category != "About" {
                self.app.persisted.category = category.into();
            }
        }
        if self.frames == 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::from(
                MIN_WINDOW_SIZE,
            )));
        }
        // Capture the same shell without OS minimum-size enforcement during simulated DPI changes.
        self.app.draw_shell(ui);
        self.frames += 1;
        if self.frames >= 5 && !self.requested {
            self.requested = true;
            println!(
                "Capturing scale {scale}, ppp {}, viewport {:?}",
                ctx.pixels_per_point(),
                ctx.input(|input| input.viewport_rect().size())
            );
            let path = self.directory.join(format!(
                "{}-{}-{category}.png",
                if dark { "dark" } else { "light" },
                (scale * 100.0) as u32
            ));
            let sender = self.sender.clone();
            let repaint = ctx.clone();
            ctx.request_screenshot(move |image| {
                let expected_size = MIN_WINDOW_SIZE.map(|dimension| (dimension * scale).round() as usize);
                let full_window = image.width().abs_diff(expected_size[0]) <= 2
                    && image.height().abs_diff(expected_size[1]) <= 2;
                if !full_window {
                    println!("Compositor clamped native viewport at scale {scale}: {:?}; full-window comparison unavailable", image.size);
                }
                let bytes = image
                    .pixels
                    .iter()
                    .flat_map(|pixel| pixel.to_array())
                    .collect::<Vec<_>>();
                image::save_buffer(
                    path,
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                sender.send(serde_json::json!({"scale":scale,"dark":dark,"category":category,"size":image.size,"expected_size":expected_size,"full_window":full_window})).unwrap();
                repaint.request_repaint();
            });
        }
        ctx.request_repaint_after(Duration::from_millis(20));
    }
}
