//! Opt-in release benchmark and software-rendered visual artifacts for desktop icons.

use super::super::*;
use crate::palette;
use crate::theme::ThemeTokens;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{path::Path, time::Instant};

#[test]
#[ignore = "Run explicitly in release mode with EQNTIDE_ICON_BENCH_DIR pointing to a temporary directory"]
fn icon_rendering_benchmark() {
    let directory = std::env::var("EQNTIDE_ICON_BENCH_DIR").expect("benchmark output directory");
    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut records = Vec::new();
    for dpi in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            let mut app = crate::app::tests::helpers::app();
            app.office.bridge_ready = true;
            let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
            let width = (MIN_WINDOW_SIZE[0] * dpi).round() as usize;
            let height = (MIN_WINDOW_SIZE[1] * dpi).round() as usize;
            let mut pixels = vec![[0_u8; 4]; width * height];
            for category in palette::UI_GROUPS
                .iter()
                .map(|group| group.id)
                .chain(["About"])
            {
                app.navigation.tab = if category == "About" {
                    AppTab::About
                } else {
                    AppTab::Editor
                };
                if category != "About" {
                    app.persisted.category = category.into();
                }
                let mut cold_us = 0;
                let mut warm_us = Vec::new();
                let mut software_us = Vec::new();
                let mut warm_upload_bytes = 0;
                let mut draw_calls = 0;
                for frame in 0..12 {
                    let mut input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::from(MIN_WINDOW_SIZE),
                        )),
                        time: Some(frame as f64 + 1.0),
                        ..Default::default()
                    };
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    let started = Instant::now();
                    let mut output = ctx.run_ui(input, |ui| app.draw_ui(ui));
                    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                    let elapsed = started.elapsed().as_micros() as u64;
                    if frame == 0 {
                        cold_us = elapsed;
                    }
                    if frame >= 4 {
                        warm_us.push(elapsed);
                        warm_upload_bytes += output
                            .textures_delta
                            .set
                            .values()
                            .flat_map(|deltas| deltas.iter())
                            .map(|delta| delta.image.size().iter().product::<usize>() * 4)
                            .sum::<usize>();
                    }
                    draw_calls = primitives.len();
                    let started = Instant::now();
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                    if frame >= 4 {
                        software_us.push(started.elapsed().as_micros() as u64);
                    }
                }
                let textures = ctx.tex_manager();
                let textures = textures.read();
                let icon_bytes: usize = textures
                    .allocated()
                    .filter(|(_, meta)| {
                        meta.name.starts_with("palette-")
                            || meta.name.starts_with("tabler-icon-")
                            || meta.name.starts_with("sidebar-math-icon-")
                            || meta.name == "eqntide-logo"
                    })
                    .map(|(_, meta)| meta.size[0] * meta.size[1] * 4)
                    .sum();
                let texture_bytes: usize = textures
                    .allocated()
                    .map(|(_, meta)| meta.size[0] * meta.size[1] * 4)
                    .sum();
                let rss = std::fs::read_to_string("/proc/self/status")
                    .unwrap_or_default()
                    .lines()
                    .find(|line| line.starts_with("VmRSS:"))
                    .unwrap_or_default()
                    .to_owned();
                records.push(serde_json::json!({"dpi":dpi,"dark":dark,"category":category,"cold_ui_us":cold_us,"warm_ui_us":warm_us,"warm_software_us":software_us,"warm_upload_bytes":warm_upload_bytes,"draw_calls":draw_calls,"icon_texture_bytes":icon_bytes,"total_texture_bytes":texture_bytes,"textures":textures.num_allocated(),"rss":rss}));
                if ["Fractions", "Integrals", "Functions", "Greek", "About"].contains(&category) {
                    let filename = format!(
                        "{}-{}-{}.png",
                        if dark { "dark" } else { "light" },
                        (dpi * 100.0) as u32,
                        category
                    );
                    image::save_buffer(
                        directory.join(filename),
                        bytemuck::cast_slice(&pixels),
                        width as u32,
                        height as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
            }
        }
    }
    std::fs::write(
        directory.join("measurements.json"),
        serde_json::to_vec_pretty(&records).unwrap(),
    )
    .unwrap();
    println!(
        "Saved {} benchmark records to {}",
        records.len(),
        directory.display()
    );
}
