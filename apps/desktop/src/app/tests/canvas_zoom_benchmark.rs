//! Opt-in release benchmark comparing Equation Canvas zoom rasterization cost across CPU, GPU memory, and RAM.

use super::super::*;
use crate::theme::ThemeTokens;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{path::Path, time::Instant};

const EQUATIONS: &[(&str, &str)] = &[
    ("small", "x^2 + y^2 = r^2"),
    (
        "medium",
        r"\int_0^\infty \frac{e^{-x^2}}{\sqrt{\pi}}\,dx = \frac{1}{2}",
    ),
    (
        "large",
        r"\begin{pmatrix}\frac{a_{11}}{b_{11}} & \sqrt{x_1+1} & \frac{\partial f}{\partial x} & \sum_{i=1}^n x_i \\ \frac{a_{21}}{b_{21}} & \sqrt{x_2+2} & \frac{\partial^2 f}{\partial y^2} & \prod_{j=1}^m y_j \\ \int_0^1 t^2 dt & \frac{c_3}{d_3} & \sqrt[3]{z_3} & \alpha+\beta \\ \lim_{n\to\infty} a_n & \frac{1}{1+x^2} & \overline{AB} & \hat{\theta}\end{pmatrix}",
    ),
];

fn read_proc_memory_kb() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut vm_rss = 0;
    let mut vm_hwm = 0;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            vm_rss = rest
                .split_whitespace()
                .next()
                .and_then(|val| val.parse::<u64>().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            vm_hwm = rest
                .split_whitespace()
                .next()
                .and_then(|val| val.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    (vm_rss, vm_hwm)
}

fn load_equation(app: &mut App, latex: &str) {
    let math = eqntide::latex::parse_latex_to_mathml(latex).expect("benchmark equation parses");
    app.document.editor.replace(&math);
    app.source.latex = latex.to_owned();
    app.source.draft_dirty = false;
    app.canvas_render.render_key += 1;
}

fn make_input(dpi: f32, time_sec: f64, events: Vec<egui::Event>) -> egui::RawInput {
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::from(MIN_WINDOW_SIZE),
        )),
        time: Some(time_sec),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(dpi);
    input
}

#[test]
#[ignore = "Run explicitly in release mode with EQNTIDE_ZOOM_BENCH_DIR pointing to an output directory"]
fn canvas_zoom_benchmark() {
    let directory = std::env::var("EQNTIDE_ZOOM_BENCH_DIR").expect("benchmark output directory");
    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();

    let mut matrix_records = Vec::new();
    let mut sweep_records = Vec::new();

    for (eq_name, latex) in EQUATIONS {
        for (profile_name, profile) in [
            ("native", GpuProfile::Native),
            ("software", GpuProfile::Software),
        ] {
            for dpi in [1.0_f32, 1.5, 2.0] {
                let width = (MIN_WINDOW_SIZE[0] * dpi).round() as usize;
                let height = (MIN_WINDOW_SIZE[1] * dpi).round() as usize;
                let mut pixels = vec![[0_u8; 4]; width * height];

                for zoom in [1.5_f32, 2.0, 3.0, 4.0] {
                    let ctx = egui::Context::default();
                    ThemeTokens::apply_style(&ctx);
                    let mut app = crate::app::tests::helpers::app();
                    app.office.bridge_ready = true;
                    app.gpu_profile = profile;
                    load_equation(&mut app, latex);

                    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);

                    // Warm up initial UI and font/palette textures before measuring target zoom.
                    let warmup_input = make_input(dpi, 1.0, Vec::new());
                    let mut warmup_out = ctx.run_ui(warmup_input, |ui| app.draw_ui(ui));
                    let warmup_prims =
                        ctx.tessellate(warmup_out.shapes, warmup_out.pixels_per_point);
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &warmup_prims,
                        &warmup_out.textures_delta,
                        warmup_out.pixels_per_point,
                    );
                    warmup_out.textures_delta.clear();

                    app.persisted.zoom = zoom;
                    app.canvas_render.render_key += 1;

                    let render_started = Instant::now();
                    app.sync_render(&ctx);
                    let render_us = render_started.elapsed().as_micros() as u64;

                    let ui_started = Instant::now();
                    let frame_input = make_input(dpi, 2.0, Vec::new());
                    let mut output = ctx.run_ui(frame_input, |ui| app.draw_ui(ui));
                    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                    let ui_pass_us = ui_started.elapsed().as_micros() as u64;

                    let upload_bytes: usize = output
                        .textures_delta
                        .set
                        .values()
                        .flat_map(|deltas| deltas.iter())
                        .map(|delta| delta.image.size().iter().product::<usize>() * 4)
                        .sum();

                    let paint_started = Instant::now();
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                    let software_paint_us = paint_started.elapsed().as_micros() as u64;

                    let (eq_tex_size, eq_tex_bytes, total_tex_bytes) = {
                        let textures = ctx.tex_manager();
                        let textures = textures.read();
                        let mut eq_size = [0_usize, 0_usize];
                        let mut eq_bytes = 0_usize;
                        let mut total_bytes = 0_usize;
                        for (_, meta) in textures.allocated() {
                            let bytes = meta.size[0] * meta.size[1] * 4;
                            total_bytes += bytes;
                            if meta.name == "equation" {
                                eq_size = meta.size;
                                eq_bytes = bytes;
                            }
                        }
                        (eq_size, eq_bytes, total_bytes)
                    };

                    let (vm_rss_kb, vm_hwm_kb) = read_proc_memory_kb();
                    matrix_records.push(serde_json::json!({
                        "equation": eq_name,
                        "profile": profile_name,
                        "dpi": dpi,
                        "zoom": zoom,
                        "render_us": render_us,
                        "ui_pass_us": ui_pass_us,
                        "software_paint_us": software_paint_us,
                        "upload_bytes": upload_bytes,
                        "equation_texture_size": eq_tex_size,
                        "equation_texture_bytes": eq_tex_bytes,
                        "total_texture_bytes": total_tex_bytes,
                        "vm_rss_kb": vm_rss_kb,
                        "vm_hwm_kb": vm_hwm_kb,
                    }));
                }

                // 10-step rapid zoom sweep (1.5 -> 4.0) with pointer over the canvas.
                let ctx = egui::Context::default();
                ThemeTokens::apply_style(&ctx);
                let mut app = crate::app::tests::helpers::app();
                app.office.bridge_ready = true;
                app.gpu_profile = profile;
                app.persisted.zoom = 1.5;
                load_equation(&mut app, latex);
                let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);

                let init_input = make_input(dpi, 1.0, Vec::new());
                let mut init_out = ctx.run_ui(init_input, |ui| app.draw_ui(ui));
                let init_prims = ctx.tessellate(init_out.shapes, init_out.pixels_per_point);
                renderer.render(
                    &mut BufferMutRef::new(&mut pixels, width, height),
                    &init_prims,
                    &init_out.textures_delta,
                    init_out.pixels_per_point,
                );
                init_out.textures_delta.clear();

                let mut sweep_ui_us = 0_u64;
                let mut sweep_software_us = 0_u64;
                let mut sweep_upload_bytes = 0_usize;
                let mut sweep_equation_uploads = 0_usize;
                let canvas_pos = egui::Pos2::new(400.0, 220.0);

                for step in 0..10 {
                    let events = vec![
                        egui::Event::PointerMoved(canvas_pos),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Line,
                            delta: Vec2::new(0.0, 2.5),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                            modifiers: egui::Modifiers {
                                ctrl: true,
                                command: true,
                                ..Default::default()
                            },
                        },
                    ];
                    let frame_input = make_input(dpi, 1.016 + step as f64 * 0.016, events);
                    let ui_started = Instant::now();
                    let mut output = ctx.run_ui(frame_input, |ui| app.draw_ui(ui));
                    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                    sweep_ui_us += ui_started.elapsed().as_micros() as u64;

                    let eq_id = app.canvas_render.texture.as_ref().map(|tex| tex.id());
                    for (tex_id, deltas) in &output.textures_delta.set {
                        for delta in deltas {
                            let bytes = delta.image.size().iter().product::<usize>() * 4;
                            sweep_upload_bytes += bytes;
                            if Some(*tex_id) == eq_id {
                                sweep_equation_uploads += 1;
                            }
                        }
                    }

                    let paint_started = Instant::now();
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                    sweep_software_us += paint_started.elapsed().as_micros() as u64;
                }

                // Settle window after rapid zoom stops.
                std::thread::sleep(std::time::Duration::from_millis(120));
                let settle_input = make_input(dpi, 1.35, Vec::new());
                let ui_started = Instant::now();
                let mut settle_out = ctx.run_ui(settle_input, |ui| app.draw_ui(ui));
                let settle_prims = ctx.tessellate(settle_out.shapes, settle_out.pixels_per_point);
                sweep_ui_us += ui_started.elapsed().as_micros() as u64;

                let eq_id = app.canvas_render.texture.as_ref().map(|tex| tex.id());
                for (tex_id, deltas) in &settle_out.textures_delta.set {
                    for delta in deltas {
                        let bytes = delta.image.size().iter().product::<usize>() * 4;
                        sweep_upload_bytes += bytes;
                        if Some(*tex_id) == eq_id {
                            sweep_equation_uploads += 1;
                        }
                    }
                }
                let paint_started = Instant::now();
                renderer.render(
                    &mut BufferMutRef::new(&mut pixels, width, height),
                    &settle_prims,
                    &settle_out.textures_delta,
                    settle_out.pixels_per_point,
                );
                settle_out.textures_delta.clear();
                sweep_software_us += paint_started.elapsed().as_micros() as u64;

                let final_eq_size = app
                    .canvas_render
                    .texture
                    .as_ref()
                    .map_or([0, 0], |tex| tex.size());
                sweep_records.push(serde_json::json!({
                    "equation": eq_name,
                    "profile": profile_name,
                    "dpi": dpi,
                    "final_zoom": app.persisted.zoom,
                    "final_equation_texture_size": final_eq_size,
                    "sweep_ui_us": sweep_ui_us,
                    "sweep_software_us": sweep_software_us,
                    "sweep_upload_bytes": sweep_upload_bytes,
                    "sweep_equation_uploads": sweep_equation_uploads,
                }));
            }
        }
    }

    let report = serde_json::json!({
        "matrix": matrix_records,
        "sweep": sweep_records,
    });
    std::fs::write(
        directory.join("zoom-micro-bench.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    println!(
        "Saved {} matrix records and {} sweep records to {}",
        matrix_records.len(),
        sweep_records.len(),
        directory.display()
    );
}
