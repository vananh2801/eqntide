use super::*;
use crate::app::tikz::{catalog, metrics, scanner, source::Raster};
use crate::perf::diagnostics;

#[test]
fn tikz_diagnostics_are_opt_in_and_numeric() {
    const CHILD: &str = "EQNTIDE_TEST_TIKZ_SAMPLE";
    if let Some(mode) = std::env::var_os(CHILD) {
        let mut app = new_app();
        app.tikz.source.code = "private-figure".into();
        app.tikz.source.template = "/private/drawing.tex".into();
        app.sample_tikz();
        let stage = metrics::Stage::start("tikz-scan");
        assert_eq!(stage.is_some(), mode == "on");
        drop(stage);
        diagnostics::finish();
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("private-report.json");
    for mode in ["off", "on"] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .arg("tikz_diagnostics_are_opt_in_and_numeric")
            .env(CHILD, mode)
            .env_remove("EQNTIDE_IDLE_REPORT");
        if mode == "on" {
            child.env("EQNTIDE_IDLE_REPORT", &path);
        }
        assert!(child.status().unwrap().success());
        if mode == "off" {
            assert!(!path.exists());
        }
    }
    let report = fs::read_to_string(path).unwrap();
    assert!(report.contains("tikz-frame") && report.contains("tikz-scan"));
    assert!(!report.contains("private"));
}

#[test]
fn tikz_workload_fixtures_preserve_text_candidates_and_original_image() {
    for lines in [100, 1000, 5000] {
        let text = metrics::fixture(lines);
        assert_eq!(text.lines().count(), lines);
        assert!(text.starts_with("\\begin{tikzpicture}\n\n\\draw"));
        assert!(text.contains("Tiếng Việt"));
        let scan = scanner::scan(&text);
        assert_eq!(scan.line_starts.len(), lines);
        let context =
            catalog::resolve_scanned_completion(&text, &scan, text.find(r"\draw").unwrap() + 3)
                .unwrap();
        assert_eq!(context.candidates[0].match_text, r"\draw");
    }
    let directory = tempfile::tempdir().unwrap();
    let mut vocab = crate::app::tikz::vocab::TikzVocab::default();
    vocab.set_cwl_dir(directory.path().to_owned());
    vocab.sync("", "", 1);
    assert!(vocab.extra().commands.is_empty());
    let commands = (0..1000)
        .map(|index| {
            format!(
                "\\fixture{}{}{}\n",
                (b'a' + (index / 100) as u8) as char,
                (b'a' + ((index / 10) % 10) as u8) as char,
                (b'a' + (index % 10) as u8) as char
            )
        })
        .collect::<String>();
    fs::write(directory.path().join("fixture.cwl"), commands).unwrap();
    vocab.refresh_cwl_files();
    assert_eq!(vocab.extra().commands.len(), 1000);
    for dpi in [300, 600] {
        let source = TikzSourceMetadata { dpi, ..metadata() };
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(dpi * 2, dpi, image::Rgba([255, 0, 0, 128]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let png = tikz::embed_tikz_metadata_in_png(&bytes.into_inner(), &source).unwrap();
        let ctx = egui::Context::default();
        let mut frame = ctx.run_ui(
            egui::RawInput {
                max_texture_side: Some(1024),
                ..Default::default()
            },
            |_| {},
        );
        frame.textures_delta.clear();
        let preview = Raster::decode(png.clone(), source.clone())
            .unwrap()
            .upload(&ctx);
        assert_eq!(preview.size_pt, Vec2::new(144.0, 72.0));
        assert_eq!(preview.texture.size()[0], (dpi as usize * 2).min(1024));
        assert_eq!(&*preview.png, png.as_slice());
        assert_eq!(
            tikz::extract_tikz_metadata_from_png(&preview.png).unwrap(),
            Some(source)
        );
    }
}

#[test]
fn long_viewport_navigation_reuses_source_and_layout() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = metrics::fixture(5000);
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|memory| memory.request_focus(id));
    stable_frame(&mut app, &ctx);
    let scans = app.tikz.layout.scan_count;
    let layouts = app.tikz.layout.layout_count;
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    let events = vec![
        egui::Event::PointerMoved(viewport().center() * 0.5),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::Y,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    run_tikz_frame(&mut app, &ctx, events);
    assert_eq!(
        (app.tikz.layout.scan_count, app.tikz.layout.layout_count),
        (scans, layouts)
    );
    assert!(app.tikz.job.is_none());
}

#[test]
fn local_edits_match_fresh_styling_and_row_positions() {
    use crate::app::tikz::layout::TikzLayout;
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let mut cached = TikzLayout::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let tokens = app.theme_tokens(ui);
        let colors = cached.palette(tokens, app.active_canvas_palette(tokens.dark_mode));
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        for middle in [
            "",
            r"\draw[",
            r"\draw[thick,",
            r"\draw[thick]",
            "  % Tiếng Việt",
            "  a long wrapped line ".repeat(10).as_str(),
            "x\ny",
            "\n",
            "",
        ] {
            let text = format!(
                "{}\\begin{{tikzpicture}}\n{middle}\nabove=1pt] (1,2);\n\\end{{tikzpicture}}\n",
                "Tiếng Việt\n".repeat(126)
            );
            let mut fresh = TikzLayout::default();
            let actual = cached.galley(ui, &text, 140., &font, colors);
            let expected = fresh.galley(ui, &text, 140., &font, colors);
            assert_eq!(actual.job, expected.job);
            assert_eq!(actual.rows, expected.rows);
            assert_eq!(actual.rect, expected.rect);
            assert_eq!(actual.mesh_bounds, expected.mesh_bounds);
            assert_eq!(cached.analysis(&text).spans, fresh.analysis(&text).spans);
        }
    });
    output.textures_delta.clear();
}

#[test]
fn both_buffers_keep_ime_text_and_block_history() {
    for template in [false, true] {
        let ctx = setup_tikz_zone_ctx(false);
        let mut app = new_app();
        app.activate_tikz_tab();
        stable_frame(&mut app, &ctx);
        if template {
            app.open_tikz_template_editor(&ctx);
        }
        app.tikz.active_text_mut().clear();
        stable_frame(&mut app, &ctx);
        let id = app.tikz_code_input_id().unwrap();
        ctx.memory_mut(|memory| memory.request_focus(id));
        let text = "Tiếng Việt\nHình";
        run_tikz_frame(
            &mut app,
            &ctx,
            vec![egui::Event::Ime(egui::ImeEvent::Commit(text.into()))],
        );
        assert_eq!(app.tikz.active_text(), text);
        let ctrl = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        for key in [egui::Key::A, egui::Key::T] {
            press_tikz_key(&mut app, &ctx, key, ctrl);
        }
        assert_eq!(app.tikz.active_text(), "%Tiếng Việt\n%Hình");
        press_tikz_key(&mut app, &ctx, egui::Key::Z, ctrl);
        assert_eq!(app.tikz.active_text(), text);
        press_tikz_key(&mut app, &ctx, egui::Key::Y, ctrl);
        assert_eq!(app.tikz.active_text(), "%Tiếng Việt\n%Hình");
    }
}

#[test]
fn layout_blocks_invalidate_on_width_scale_font_theme_crlf_and_atlas_rebuild() {
    use crate::app::tikz::layout::TikzLayout;

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let mut cached = TikzLayout::default();

    let assert_matches_fresh = |cached: &mut TikzLayout,
                                ui: &egui::Ui,
                                text: &str,
                                wrap_width: f32,
                                font: &egui::FontId,
                                dark_mode: bool| {
        let tokens = app.theme_tokens_for_mode(dark_mode);
        let colors = cached.palette(tokens, app.active_canvas_palette(dark_mode));
        let mut fresh = TikzLayout::default();
        let fresh_colors = fresh.palette(tokens, app.active_canvas_palette(dark_mode));
        let actual = cached.galley(ui, text, wrap_width, font, colors);
        let expected = fresh.galley(ui, text, wrap_width, font, fresh_colors);
        assert_eq!(actual.job, expected.job);
        assert_eq!(actual.rows, expected.rows);
        assert_eq!(actual.rect, expected.rect);
        assert_eq!(actual.mesh_bounds, expected.mesh_bounds);
        assert!(actual
            .job
            .sections
            .iter()
            .all(|section| section.byte_range.start < section.byte_range.end));
    };

    // 1. Crossing BLOCK_LINES (64) and CRLF endings across > 64 lines.
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        for line_count in [63usize, 64, 65, 66, 128, 129] {
            let body = (0..line_count)
                .map(|index| {
                    format!("  \\draw[thick, dashed] ({index},0) -- (1,1) -- (2,2); % wrap {index}")
                })
                .collect::<Vec<_>>()
                .join("\n");
            assert_matches_fresh(&mut cached, ui, &body, 140.0, &font, false);
        }
        let crlf = (0..70)
            .map(|index| format!("  \\draw[thick] ({index},0) -- (1,1); % crlf"))
            .collect::<Vec<_>>()
            .join("\r\n");
        assert_matches_fresh(&mut cached, ui, &crlf, 140.0, &font, false);

        // 2. Width changes (including sub-pixel < 0.5px), font sizes, and theme colors.
        for (wrap_width, size, dark_mode) in [
            (140.1, 13.0, false),
            (140.4, 13.0, false),
            (140.8, 13.0, false),
            (220.0, 13.0, false),
            (220.0, 16.0, false),
            (220.0, 16.0, true),
        ] {
            let font_variant = egui::FontId::new(size, egui::FontFamily::Monospace);
            assert_matches_fresh(&mut cached, ui, &crlf, wrap_width, &font_variant, dark_mode);
        }
    });
    output.textures_delta.clear();

    // 3. Scale (`pixels_per_point`) change and font-atlas rebuild without calling `gutter_width()`.
    let long_doc = metrics::fixture(140);
    for (scale, rebuild_fonts) in [(1.0, false), (1.25, false), (1.5, true)] {
        if rebuild_fonts {
            register_fonts(&ctx);
        }
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                ..Default::default()
            },
            |ui| {
                ui.ctx().set_pixels_per_point(scale);
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                assert_matches_fresh(&mut cached, ui, &long_doc, 180.0, &font, false);
            },
        );
        frame.textures_delta.clear();
    }
}
