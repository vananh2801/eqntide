use super::*;
use crate::app::completion::keys;

const CTRL: egui::Modifiers = egui::Modifiers {
    ctrl: true,
    command: true,
    ..egui::Modifiers::NONE
};
const VALID: &str = "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1); % đường\n\\end{tikzpicture}\n";
const INCOMPLETE: &str = "\\begin{tikzpicture}\n  \\fr";

#[test]
fn tikz_incomplete_source_tex_export_from_save_button_and_shortcut_is_exact() {
    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = standalone(INCOMPLETE);
    app.persisted.tikz_save_format = TikzSaveFormat::Tex;
    let expected = tikz::compose_tex_document(INCOMPLETE, &app.tikz.source.template);
    for (name, key) in [("shortcut", true), ("button", false)] {
        let path = output_dir.path().join(format!("{name}.tex"));
        app.tikz.export_path = Some(path.clone());
        open_suggestions(&mut app, &ctx, INCOMPLETE.len());
        save(&mut app, &ctx, key);
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
        assert_eq!(app.tikz.source.code, INCOMPLETE);
        assert!(app.tikz.job.is_none());
        assert!(!app.tikz.is_dirty());
        assert!(!app.tikz.completion.open);
    }
}

#[test]
fn tikz_standalone_tex_export_includes_only_the_requested_compatibility_definitions() {
    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    let compat_code = r"\tikz\node {$x \estimates \prescript{a}{b}{X}$}; % \underhat{x}";
    let definitions = concat!(
        "% EqnTide LaTeX compatibility definitions\n",
        "\\providecommand{\\estimates}{\\mathrel{\\widehat{=}}}\n",
        "\\providecommand{\\prescript}[3]{{}_{#2}^{#1}#3}\n",
    );

    for (name, code, preamble) in [("compat", compat_code, definitions), ("plain", VALID, "")] {
        let mut app = standalone(code);
        app.persisted.tikz_save_format = TikzSaveFormat::Tex;
        let path = output_dir.path().join(format!("{name}.tex"));
        app.tikz.export_path = Some(path.clone());
        save(&mut app, &ctx, false);

        let expected = tikz::DEFAULT_TIKZ_TEMPLATE
            .replace(
                r"\begin{document}",
                &format!("{preamble}\\begin{{document}}"),
            )
            .replace(tikz::TIKZ_CODE_PLACEHOLDER, code);
        assert_eq!(fs::read(path).unwrap(), expected.as_bytes());
        assert_eq!(app.tikz.source.code, code);
    }
}

#[test]
fn tikz_standalone_preview_and_raster_vector_exports_use_the_unmodified_source() {
    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = standalone(&VALID.replace(r"\draw", r"\dra"));
    let live_tex = tikz::detect_available_tex_engines().contains(&TikzEngine::Pdflatex);

    let caret = app.tikz.source.code.find(r"\dra").unwrap() + r"\dra".len();
    focus_at(&mut app, &ctx, caret);
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("w".into())]);
    assert!(app.tikz.completion.open);
    assert!(app.tikz.job.is_none());
    assert_eq!(app.tikz.source.code, VALID);
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.tikz.source.code, VALID);
    assert!(app.tikz.job.is_none());

    open_suggestions(&mut app, &ctx, caret);
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, CTRL);
    assert_eq!(app.tikz.source.code, VALID);
    assert!(!app.tikz.completion.open);
    assert!(matches!(
        app.tikz.job.as_ref().unwrap().purpose,
        CompilePurpose::Preview
    ));
    finish_worker(&mut app, &ctx);

    app.persisted.tikz_save_format = TikzSaveFormat::Png;
    let png_path = output_dir.path().join("standalone.png");
    app.tikz.export_path = Some(png_path.clone());
    open_suggestions(&mut app, &ctx, caret);
    save(&mut app, &ctx, false);
    assert!(!app.tikz.completion.open);
    if live_tex {
        assert!(app.tikz.job.is_none());
        let png = fs::read(png_path).expect("exported PNG");
        let preview = app.tikz.matching_preview().expect("matching preview");
        assert_eq!(png, preview.png.as_ref());
        assert_eq!(
            tikz::extract_tikz_metadata_from_png(&png)
                .unwrap()
                .unwrap()
                .code,
            VALID
        );
    } else {
        assert!(matches!(
            app.tikz.job.as_ref().unwrap().purpose,
            CompilePurpose::Png(_)
        ));
        finish_worker(&mut app, &ctx);
    }

    app.persisted.tikz_save_format = TikzSaveFormat::Svg;
    let svg_path = output_dir.path().join("standalone.svg");
    app.tikz.export_path = Some(svg_path.clone());
    open_suggestions(&mut app, &ctx, caret);
    save(&mut app, &ctx, true);
    assert!(
        matches!(&app.tikz.job.as_ref().unwrap().purpose, CompilePurpose::Svg(path) if path == &svg_path)
    );
    assert_eq!(app.tikz.source.code, VALID);
    assert!(!app.tikz.completion.open);
    finish_worker(&mut app, &ctx);
    let converter = ["dvisvgm", "pdftocairo"].iter().any(|command| {
        std::process::Command::new(command)
            .arg("-v")
            .output()
            .is_ok()
    });
    if live_tex && converter {
        assert!(fs::read_to_string(svg_path).unwrap().contains("<svg"));
    }
}

#[test]
fn tikz_incomplete_source_preview_and_image_exports_leave_source_editable() {
    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(true);
    let mut app = standalone(INCOMPLETE);
    open_suggestions(&mut app, &ctx, INCOMPLETE.len());
    click_preview_button(&mut app, &ctx);
    assert!(matches!(
        app.tikz.job.as_ref().unwrap().purpose,
        CompilePurpose::Preview
    ));
    assert!(!app.tikz.completion.open);
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.preview.is_none());
    assert!(app.tikz.notice.is_some());

    for format in [TikzSaveFormat::Png, TikzSaveFormat::Svg] {
        app.persisted.tikz_save_format = format;
        let path = output_dir
            .path()
            .join(format!("incomplete.{}", format.extension()));
        app.tikz.export_path = Some(path.clone());
        open_suggestions(&mut app, &ctx, INCOMPLETE.len());
        save(&mut app, &ctx, true);
        assert!(app.is_tikz_saving());
        assert!(!app.tikz.completion.open);
        finish_worker(&mut app, &ctx);
        assert!(!path.exists());
        assert_eq!(app.tikz.source.code, INCOMPLETE);
    }
}

#[test]
fn tikz_office_insert_and_edit_keep_preview_policy_and_route_save_without_accepting() {
    let live_tex = tikz::detect_available_tex_engines().contains(&TikzEngine::Pdflatex);
    let valid = VALID.replacen(r"\draw", r"\draw[]", 1);
    for operation in ["insert", "edit"] {
        for (source, press_save) in [(valid.as_str(), true), (INCOMPLETE, false)] {
            let ctx = setup_tikz_zone_ctx(false);
            let mut app = new_app();
            app.office.bridge_ready = true;
            app.office.loading_session = Some("office-session".into());
            let snapshot = serde_json::json!({
                "state": "waiting", "kind": "tikz", "source_app": "word", "operation": operation,
                "tikz_code": source, "tikz_template": tikz::DEFAULT_TIKZ_TEMPLATE,
                "tikz_engine": "pdflatex", "width_pt": 140.0,
            });
            app.handle_session_event("office-session".into(), Ok(snapshot), &ctx);
            assert_eq!(app.tikz.source.code, source);
            assert_eq!(app.tikz.width_pt, Some(140.0));
            assert_eq!(app.tikz.job.is_some(), operation == "edit");
            if operation == "edit" {
                assert!(matches!(
                    app.tikz.job.as_ref().unwrap().purpose,
                    CompilePurpose::Preview
                ));
                finish_worker(&mut app, &ctx);
                if source == valid && live_tex {
                    let preview = app.tikz.matching_preview().expect("automatic Edit preview");
                    assert_eq!(preview.source.code, source);
                    assert_eq!(
                        tikz::extract_tikz_metadata_from_png(&preview.png)
                            .unwrap()
                            .unwrap()
                            .code,
                        source
                    );
                } else if source == INCOMPLETE {
                    assert!(app.tikz.preview.is_none());
                    assert!(app.tikz.notice.is_some());
                }
            }

            let (caret, typed, after_accept, reopen_at) = if source == valid {
                let caret = source.find(r"\draw[").unwrap() + r"\draw[".len();
                let after = source.replacen(r"\draw[]", r"\draw[dashed]", 1);
                (caret, "da", after, caret + "da".len())
            } else {
                let typed = "\n% editable source\n\\fr";
                let after = format!("{source}\n% editable source\n\\frac{{}}{{}}");
                let reopen_at = after.chars().count() - 4;
                (source.chars().count(), typed, after, reopen_at)
            };
            focus_at(&mut app, &ctx, caret);
            run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text(typed.into())]);
            assert!(app.tikz.completion.open);
            assert!(app.tikz.job.is_none());
            assert!(app.tikz.matching_preview().is_none());
            let byte = source
                .char_indices()
                .nth(caret)
                .map_or(source.len(), |(byte, _)| byte);
            assert_eq!(
                app.tikz.source.code,
                format!("{}{typed}{}", &source[..byte], &source[byte..])
            );
            press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
            assert_eq!(app.tikz.source.code, after_accept);
            assert!(app.tikz.job.is_none());
            let draft = app.tikz.source.code.clone();
            open_suggestions(&mut app, &ctx, reopen_at);
            save(&mut app, &ctx, press_save);
            assert!(matches!(
                app.tikz.job.as_ref().unwrap().purpose,
                CompilePurpose::Office
            ));
            assert_eq!(app.tikz.source.code, draft);
            assert!(!app.tikz.completion.open);
            // The test exercises desktop dispatch without posting to a running Office session.
            app.tikz.cancel_compile();
        }
    }
}

fn standalone(code: &str) -> App {
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();
    app.tikz.source.code = code.into();
    app.tikz.source.template = tikz::DEFAULT_TIKZ_TEMPLATE.into();
    app.tikz.source.engine = TikzEngine::Pdflatex;
    app.tikz.source.dpi = 150;
    app
}

fn finish_worker(app: &mut App, ctx: &egui::Context) {
    let Event::TikzCompiled(result) = app.rx.recv_timeout(Duration::from_secs(35)).unwrap() else {
        panic!("expected TikZ worker completion");
    };
    app.handle_tikz_compile(ctx, *result);
}

fn focus_at(app: &mut App, ctx: &egui::Context, character: usize) {
    stable_frame(app, ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    keys::set_text_cursor(ctx, id, character);
    stable_frame(app, ctx);
}

fn open_suggestions(app: &mut App, ctx: &egui::Context, character: usize) {
    focus_at(app, ctx, character);
    press_tikz_key(app, ctx, egui::Key::Space, CTRL);
    assert!(app.tikz.completion.open);
}

fn save(app: &mut App, ctx: &egui::Context, key: bool) {
    if key {
        press_tikz_key(app, ctx, egui::Key::S, CTRL);
    } else {
        let label = if app.office.is_tikz {
            TextKey::SessionSaveReturn
        } else {
            app.persisted.tikz_save_format.save_label()
        };
        click_footer_label(app, ctx, label);
    }
}

fn click_preview_button(app: &mut App, ctx: &egui::Context) {
    let output = stable_frame(app, ctx);
    let header_right = Rect::from_min_max(
        Pos2::new(MIN_WINDOW_SIZE[0] * 0.75, 0.0),
        Pos2::new(MIN_WINDOW_SIZE[0], 60.0),
    );
    click_rect_center(
        app,
        ctx,
        assert_label_fits(&output, header_right, app.tr(TextKey::TikzPreview)).center(),
    );
}

fn click_footer_label(app: &mut App, ctx: &egui::Context, label: TextKey) {
    let output = stable_frame(app, ctx);
    let footer = Rect::from_min_max(
        Pos2::new(0.0, MIN_WINDOW_SIZE[1] - 96.0),
        Pos2::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1] - 40.0),
    );
    click_rect_center(
        app,
        ctx,
        assert_label_fits(&output, footer, app.tr(label)).center(),
    );
}

fn click_rect_center(app: &mut App, ctx: &egui::Context, pos: Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: egui::Modifiers::NONE,
    };
    run_tikz_frame(app, ctx, vec![egui::Event::PointerMoved(pos), button(true)]);
    run_tikz_frame(app, ctx, vec![button(false)]);
}

fn rgba_png_with_alpha(width: u32, height: u32, source: Option<&TikzSourceMetadata>) -> Vec<u8> {
    let mut image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 100, 40, 128]));
    for y in 0..height.min(16) {
        for x in 0..width.min(16) {
            image.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
        }
    }
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let raw = bytes.into_inner();
    match source {
        Some(meta) => tikz::embed_tikz_metadata_in_png(&raw, meta).unwrap(),
        None => raw,
    }
}

fn set_max_texture_side(ctx: &egui::Context, max_texture_side: usize) {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            max_texture_side: Some(max_texture_side),
            ..Default::default()
        },
        |_| {},
    );
    output.textures_delta.clear();
}

#[test]
fn preview_preparation_runs_in_worker_preserves_alpha_clamps_limit_and_reprepares_without_tex() {
    use crate::app::tikz::{
        compile::{TestGate, WorkerHooks},
        source::PreparedPreview,
    };
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let source = TikzSourceMetadata {
        dpi: 600,
        ..metadata()
    };
    let tagged_png = rgba_png_with_alpha(1600, 800, Some(&source));
    let cancel = AtomicBool::new(false);

    let below_limit =
        PreparedPreview::prepare(Arc::from(tagged_png.clone()), source.clone(), 2048, &cancel)
            .ok()
            .expect("prepare below texture limit");
    assert_eq!(below_limit.image().size, [1600, 800]);
    assert_eq!(below_limit.size_pt(), Vec2::new(192.0, 96.0));
    assert_eq!(below_limit.image().pixels[0], egui::Color32::TRANSPARENT);
    assert_eq!(
        below_limit.image().pixels[1600 * 16 + 16],
        egui::Color32::from_rgba_unmultiplied(200, 100, 40, 128)
    );
    assert_eq!(&**below_limit.png(), tagged_png.as_slice());

    let above_limit =
        PreparedPreview::prepare(Arc::from(tagged_png.clone()), source.clone(), 1024, &cancel)
            .ok()
            .expect("prepare above texture limit");
    assert_eq!(above_limit.image().size, [1024, 512]);
    assert_eq!(above_limit.size_pt(), Vec2::new(192.0, 96.0));
    assert_eq!(above_limit.image().pixels[0], egui::Color32::TRANSPARENT);
    let corner_alpha = above_limit.image().pixels[1024 * 256 + 512].a();
    assert_eq!(corner_alpha, 128);
    assert_eq!(&**above_limit.png(), tagged_png.as_slice());

    // Full worker execution + renderer limit shrinking before upload.
    let ctx = setup_tikz_zone_ctx(false);
    set_max_texture_side(&ctx, 2048);
    let mut app = standalone(&source.code);
    app.tikz.source = source.clone();
    let tex_calls = Arc::new(AtomicUsize::new(0));
    let png_for_worker = tagged_png.clone();
    let (gate, entered_rx) = TestGate::new();
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(move |request, _| {
            Ok(tikz::TikzCompileOutput {
                png: png_for_worker.clone(),
                width_px: 1600,
                height_px: 800,
                width_pt: 192.0,
                height_pt: 96.0,
                metadata: TikzSourceMetadata {
                    v: tikz::TIKZ_METADATA_VERSION,
                    code: request.code.clone(),
                    template: request.template.clone().unwrap_or_default(),
                    engine: request.engine,
                    dpi: request.dpi,
                    background: request.background,
                },
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: Some(Arc::clone(&gate)),
    });

    run_tikz_frame(
        &mut app,
        &ctx,
        vec![zone_key_event(egui::Key::Enter, true, CTRL)],
    );
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    // Clear the gate before re-prepare will be needed, then release first compile.
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = None;
    gate.release();

    let Event::TikzCompiled(first_completion) =
        app.rx.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected worker completion");
    };
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);

    // Shrink the renderer texture limit before the UI uploads the prepared image.
    set_max_texture_side(&ctx, 1024);
    app.handle_tikz_compile(&ctx, *first_completion);
    assert!(app.tikz.preview.is_none());
    assert!(app.tikz.job.is_some());
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);

    finish_worker(&mut app, &ctx);
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);
    assert!(app.tikz.job.is_none());
    let preview = app.tikz.matching_preview().expect("reprepared preview");
    assert_eq!(preview.texture.size(), [1024, 512]);
    assert_eq!(preview.size_pt, Vec2::new(192.0, 96.0));
    assert_eq!(&*preview.png, tagged_png.as_slice());
}

#[test]
fn supplied_non_edit_png_prepares_off_thread_handles_metadata_errors_and_figure_replacement() {
    use crate::app::tikz::compile::{TestGate, WorkerHooks};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let ctx = setup_tikz_zone_ctx(false);
    set_max_texture_side(&ctx, 1024);
    let tex_calls = Arc::new(AtomicUsize::new(0));
    let mut app = new_app();
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(|_, _| {
            unreachable!("non-Edit paths must not invoke TeX")
        })),
        prepare_gate: None,
    });

    // 1. Missing embedded metadata in supplied non-Edit PNG gets tagged off-thread.
    let mut source_one = metadata();
    source_one.code = "\\begin{tikzpicture}\\draw (0,0) -- (1,1);\\end{tikzpicture}".into();
    source_one.dpi = 300;
    let untagged_png = rgba_png_with_alpha(600, 300, None);
    app.load_tikz_source(
        &ctx,
        &serde_json::json!({
            "operation": "insert",
            "tikz_code": source_one.code,
            "tikz_template": source_one.template,
            "tikz_engine": source_one.engine,
            "tikz_dpi": source_one.dpi,
            "tikz_background": source_one.background,
            "tikz_preview_png_base64": eqntide::base64_encode(&untagged_png),
        }),
    );
    assert!(app.tikz.preview.is_none());
    assert!(app.tikz.job.is_some());
    assert_eq!(tex_calls.load(Ordering::Relaxed), 0);
    finish_worker(&mut app, &ctx);
    let preview = app
        .tikz
        .matching_preview()
        .expect("tagged supplied preview");
    assert_eq!(preview.size_pt, Vec2::new(144.0, 72.0));
    assert_eq!(
        tikz::extract_tikz_metadata_from_png(&preview.png).unwrap(),
        Some(app.tikz.source.clone())
    );

    // 2. Invalid Base64 and non-PNG payloads surface notices without error_log or panic.
    for invalid_payload in ["not-valid-base64!!!", &eqntide::base64_encode(b"not a png")] {
        app.load_tikz_source(
            &ctx,
            &serde_json::json!({
                "operation": "insert",
                "tikz_code": source_one.code,
                "tikz_preview_png_base64": invalid_payload,
            }),
        );
        finish_worker(&mut app, &ctx);
        assert!(app.tikz.preview.is_none());
        assert!(app.tikz.error_log.is_none());
        assert!(app.tikz.notice.is_some());
        assert!(app.tikz.job.is_none());
    }

    // 3. Figure replacement retires an in-flight supplied PNG without blocking or overwriting.
    let (gate, entered_rx) = TestGate::new();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = Some(Arc::clone(&gate));
    let tagged_one = rgba_png_with_alpha(600, 300, Some(&source_one));
    app.load_tikz_source(
        &ctx,
        &serde_json::json!({
            "operation": "insert",
            "tikz_code": source_one.code,
            "tikz_template": source_one.template,
            "tikz_engine": source_one.engine,
            "tikz_dpi": source_one.dpi,
            "tikz_background": source_one.background,
            "tikz_preview_png_base64": eqntide::base64_encode(&tagged_one),
        }),
    );
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = None;
    let mut source_two = source_one.clone();
    source_two.code = "\\begin{tikzpicture}\\draw (0,0) circle (1);\\end{tikzpicture}".into();
    let tagged_two = rgba_png_with_alpha(400, 400, Some(&source_two));
    app.load_tikz_source(
        &ctx,
        &serde_json::json!({
            "operation": "insert",
            "tikz_code": source_two.code,
            "tikz_template": source_two.template,
            "tikz_engine": source_two.engine,
            "tikz_dpi": source_two.dpi,
            "tikz_background": source_two.background,
            "tikz_preview_png_base64": eqntide::base64_encode(&tagged_two),
        }),
    );
    assert_eq!(app.tikz.retiring_jobs.len(), 1);
    finish_worker(&mut app, &ctx);
    assert_eq!(
        app.tikz.matching_preview().unwrap().size_pt,
        Vec2::new(96.0, 96.0)
    );

    gate.release();
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.retiring_jobs.is_empty());
    assert_eq!(
        app.tikz.matching_preview().unwrap().size_pt,
        Vec2::new(96.0, 96.0)
    );
    assert_eq!(tex_calls.load(Ordering::Relaxed), 0);

    // 4. Office Edit with nonblank source starts exactly one fresh TeX compilation;
    //    Insert and typing start none.
    let edit_calls = Arc::new(AtomicUsize::new(0));
    let edit_png = tagged_two.clone();
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&edit_calls),
        tex_override: Some(Arc::new(move |request, _| {
            Ok(tikz::TikzCompileOutput {
                png: edit_png.clone(),
                width_px: 400,
                height_px: 400,
                width_pt: 96.0,
                height_pt: 96.0,
                metadata: TikzSourceMetadata {
                    v: tikz::TIKZ_METADATA_VERSION,
                    code: request.code.clone(),
                    template: request.template.clone().unwrap_or_default(),
                    engine: request.engine,
                    dpi: request.dpi,
                    background: request.background,
                },
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: None,
    });
    app.load_tikz_source(
        &ctx,
        &serde_json::json!({
            "operation": "edit",
            "tikz_code": source_two.code,
            "tikz_template": source_two.template,
            "tikz_engine": source_two.engine,
            "tikz_dpi": source_two.dpi,
            "tikz_background": source_two.background,
            "tikz_preview_png_base64": eqntide::base64_encode(&tagged_two),
        }),
    );
    finish_worker(&mut app, &ctx);
    assert_eq!(edit_calls.load(Ordering::Relaxed), 1);

    app.load_tikz_source(
        &ctx,
        &serde_json::json!({
            "operation": "insert",
            "tikz_code": source_two.code,
            "tikz_template": source_two.template,
        }),
    );
    assert!(app.tikz.job.is_none());
    focus_at(&mut app, &ctx, 0);
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("% typed".into())]);
    assert!(app.tikz.job.is_none());
    assert_eq!(edit_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn paused_worker_cancellation_discards_late_results_allows_retries_bounds_jobs_and_cleans_up_on_shutdown(
) {
    use crate::app::tikz::compile::{TestGate, WorkerHooks};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    set_max_texture_side(&ctx, 1024);

    let tex_calls = Arc::new(AtomicUsize::new(0));
    let (gate, entered_rx) = TestGate::new();
    let mut app = standalone(VALID);
    let sample_png = rgba_png_with_alpha(600, 300, Some(&app.tikz.source));
    let png_for_worker = sample_png.clone();
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(move |request, _| {
            Ok(tikz::TikzCompileOutput {
                png: png_for_worker.clone(),
                width_px: 600,
                height_px: 300,
                width_pt: 144.0,
                height_pt: 72.0,
                metadata: TikzSourceMetadata {
                    v: tikz::TIKZ_METADATA_VERSION,
                    code: request.code.clone(),
                    template: request.template.clone().unwrap_or_default(),
                    engine: request.engine,
                    dpi: request.dpi,
                    background: request.background,
                },
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: Some(Arc::clone(&gate)),
    });

    // 1. Paused Preview: typing and Stop remain responsive; cancelled result cannot upload.
    focus_at(&mut app, &ctx, 0);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![zone_key_event(egui::Key::Enter, true, CTRL)],
    );
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    run_tikz_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("% responsive\n".into())],
    );
    assert!(app.tikz.source.code.starts_with("% responsive\n"));

    let compiling_frame = stable_frame(&mut app, &ctx);
    let header_right = Rect::from_min_max(
        Pos2::new(MIN_WINDOW_SIZE[0] * 0.75, 0.0),
        Pos2::new(MIN_WINDOW_SIZE[0], 60.0),
    );
    let stop_rect = assert_label_fits(&compiling_frame, header_right, app.tr(TextKey::TikzStop));
    click_rect_center(&mut app, &ctx, stop_rect.center());
    assert!(app.is_tikz_stopping());

    gate.release();
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.preview.is_none());
    assert_eq!(app.tikz.notice, Some(TextKey::TikzCancelled.into()));
    assert!(app.tikz.job.is_none());

    // 2. Cancelled PNG save job cannot upload or write the export file.
    let (save_gate, save_entered_rx) = TestGate::new();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = Some(Arc::clone(&save_gate));
    let cancelled_png_path = output_dir.path().join("cancelled.png");
    app.tikz.export_path = Some(cancelled_png_path.clone());
    app.persisted.tikz_save_format = TikzSaveFormat::Png;
    save(&mut app, &ctx, true);
    save_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    app.tikz.cancel_compile();
    assert!(app.is_tikz_stopping());
    save_gate.release();
    finish_worker(&mut app, &ctx);
    assert!(!cancelled_png_path.exists());
    assert!(app.tikz.preview.is_none());

    // 3. Retry while an earlier cancelled worker is STILL paused succeeds without late overwrite.
    let (late_gate, late_entered_rx) = TestGate::new();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = Some(Arc::clone(&late_gate));
    app.start_tikz_preview();
    late_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    app.tikz.cancel_compile();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = None;
    app.start_tikz_preview();
    assert_eq!(app.tikz.retiring_jobs.len(), 1);
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.matching_preview().is_some());

    late_gate.release();
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.retiring_jobs.is_empty());
    assert!(app.tikz.matching_preview().is_some());

    // 4. Rapid figure switches bound retiring worker threads and process the latest queued figure.
    let mut gates = Vec::new();
    for switch_idx in 0..8 {
        let (switch_gate, switch_rx) = TestGate::new();
        app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = Some(Arc::clone(&switch_gate));
        gates.push(switch_gate);
        let mut next_source = app.tikz.source.clone();
        next_source.code = format!(
            "\\begin{{tikzpicture}}\\draw (0,0) -- ({},1);\\end{{tikzpicture}}",
            switch_idx + 1
        );
        let png = rgba_png_with_alpha(400, 200, Some(&next_source));
        app.load_tikz_source(
            &ctx,
            &serde_json::json!({
                "operation": "insert",
                "tikz_code": next_source.code,
                "tikz_template": next_source.template,
                "tikz_engine": next_source.engine,
                "tikz_dpi": next_source.dpi,
                "tikz_background": next_source.background,
                "tikz_preview_png_base64": eqntide::base64_encode(&png),
            }),
        );
        if switch_idx < 4 {
            switch_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert!(app.tikz.retiring_jobs.len() <= 4);
    }
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = None;
    for switch_gate in gates {
        switch_gate.release();
    }
    while app.tikz.job.is_some() || !app.tikz.retiring_jobs.is_empty() {
        finish_worker(&mut app, &ctx);
    }
    assert!(app
        .tikz
        .matching_preview()
        .is_some_and(|preview| preview.source.code.contains("(8,1)")));

    // 5. Shutdown drops TikzState, cancels active workers, and joins them cleanly.
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let worker_exited = Arc::new(AtomicBool::new(false));
    let exited_flag = Arc::clone(&worker_exited);
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::new(AtomicUsize::new(0)),
        tex_override: Some(Arc::new(move |_, cancel| {
            let _ = started_tx.send(());
            while !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(2));
            }
            exited_flag.store(true, Ordering::SeqCst);
            Err(tikz::TikzCompileError {
                cancelled: true,
                ..Default::default()
            })
        })),
        prepare_gate: None,
    });
    app.start_tikz_preview();
    started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(app);
    assert!(worker_exited.load(Ordering::SeqCst));
}

#[test]
fn oversized_matching_png_export_preserves_bytes_metadata_office_width_stale_and_recovery() {
    use crate::app::tikz::compile::WorkerHooks;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let output_dir = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    set_max_texture_side(&ctx, 1024);

    let mut app = standalone(VALID);
    app.tikz.source.dpi = 600;
    app.office.is_tikz = true;
    app.tikz.width_pt = Some(144.0);
    stable_frame(&mut app, &ctx);
    let original_png = rgba_png_with_alpha(1600, 800, Some(&app.tikz.source));
    let worker_png = original_png.clone();
    let tex_calls = Arc::new(AtomicUsize::new(0));
    let should_fail = Arc::new(AtomicBool::new(false));
    let fail_flag = Arc::clone(&should_fail);

    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(move |request, _| {
            if fail_flag.load(Ordering::Relaxed) {
                return Err(tikz::TikzCompileError {
                    summary: "Undefined control sequence".into(),
                    log: "! Undefined control sequence.\nl.2 \\badcmd".into(),
                    ..Default::default()
                });
            }
            let meta = TikzSourceMetadata {
                v: tikz::TIKZ_METADATA_VERSION,
                code: request.code.clone(),
                template: request.template.clone().unwrap_or_default(),
                engine: request.engine,
                dpi: request.dpi,
                background: request.background,
            };
            let png = if meta.code == VALID {
                worker_png.clone()
            } else {
                rgba_png_with_alpha(1600, 800, Some(&meta))
            };
            Ok(tikz::TikzCompileOutput {
                png,
                width_px: 1600,
                height_px: 800,
                width_pt: 192.0,
                height_pt: 96.0,
                metadata: meta,
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: None,
    });

    app.start_tikz_preview();
    finish_worker(&mut app, &ctx);
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);

    let preview = app.tikz.matching_preview().expect("clamped preview");
    let natural = preview.size_pt;
    assert_eq!(preview.texture.size(), [1024, 512]);
    assert_eq!(natural, Vec2::new(192.0, 96.0));
    assert_eq!(app.tikz.office_size(natural), Vec2::new(144.0, 72.0));
    app.tikz.width_pt = Some(200.0);
    assert_eq!(app.tikz.office_size(natural), Vec2::new(200.0, 100.0));

    // Matching PNG export reuses original full-resolution tagged bytes without recompiling.
    let exported_path = output_dir.path().join("matching.png");
    app.export_tikz_to(exported_path.clone(), TikzSaveFormat::Png);
    assert!(app.tikz.job.is_none());
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);
    let exported = fs::read(&exported_path).unwrap();
    assert_eq!(exported, original_png);
    assert_eq!(
        tikz::extract_tikz_metadata_from_png(&exported).unwrap(),
        Some(app.tikz.source.clone())
    );

    // Editing makes preview stale and PNG export recompiles the updated source.
    app.tikz.source.code.push_str("\n% stale edit");
    assert!(app.tikz.preview.is_some());
    assert!(app.tikz.matching_preview().is_none());
    let stale_frame = stable_frame(&mut app, &ctx);
    assert!(!stale_frame.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(shape) if shape.galley.text() == app.tr(TextKey::TikzPreviewStale)
    )));
    let preview_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(crate::app::zone_nav::ZoneKind::TikzPreview)
        .unwrap()
        .control_ids[1];
    let button = ctx.read_response(preview_id).unwrap().rect;
    assert!(stale_frame.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(shape) if shape.galley.text() == app.tr(TextKey::TikzPreview)
            && button.y_range().contains(shape.visual_bounding_rect().center().y)
            && shape.visual_bounding_rect().right() < button.left()
    )));
    let tokens = app.theme_tokens_for_mode(false);
    assert_stale_dot(&stale_frame, button, tokens);
    let mut compact_frame = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.add_space(crate::theme::SPACE_LG);
        ui.set_width(140.0);
        app.draw_tikz_preview_header(ui, tokens);
    });
    compact_frame.textures_delta.clear();
    let compact_button = compact_frame
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.size() == Vec2::splat(crate::theme::BUTTON_HEIGHT) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("square icon-only Preview button");
    assert_stale_dot(&compact_frame, compact_button, tokens);

    let recompiled_path = output_dir.path().join("recompiled.png");
    app.export_tikz_to(recompiled_path.clone(), TikzSaveFormat::Png);
    finish_worker(&mut app, &ctx);
    assert_eq!(tex_calls.load(Ordering::Relaxed), 2);
    assert_eq!(
        tikz::extract_tikz_metadata_from_png(&fs::read(&recompiled_path).unwrap())
            .unwrap()
            .unwrap()
            .code,
        app.tikz.source.code
    );

    // Error recovery clears the error log on subsequent success.
    should_fail.store(true, Ordering::Relaxed);
    app.start_tikz_preview();
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.notice.is_some());
    assert!(app.tikz.error_log.is_some());

    should_fail.store(false, Ordering::Relaxed);
    app.start_tikz_preview();
    finish_worker(&mut app, &ctx);
    assert!(app.tikz.notice.is_none());
    assert!(app.tikz.error_log.is_none());
    assert!(app.tikz.matching_preview().is_some());
}

#[test]
fn localized_tikz_headers_fit_narrow_panes() {
    for &language in Language::ALL {
        let ctx = setup_tikz_zone_ctx(false);
        let mut app = standalone(VALID);
        app.persisted.language = language;
        let width = 176.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(width);
            let tokens = app.theme_tokens(ui);
            app.draw_tikz_code_header(ui, tokens);
            app.draw_tikz_preview_header(ui, tokens);
            app.tikz.template_draft = Some(tikz::DEFAULT_TIKZ_TEMPLATE.into());
            app.draw_tikz_code_header(ui, tokens);
            app.tikz.template_draft = None;
            let job = CompileJob::pending_preview();
            job.cancel();
            app.tikz.job = Some(job);
            app.draw_tikz_preview_header(ui, tokens);
            app.tikz.job = None;
            assert!(
                ui.min_rect().width() <= width,
                "{language:?}: {:?}",
                ui.min_rect()
            );
        });
        output.textures_delta.clear();
        let region = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 200.0));
        let mut right = 0.0;
        for key in [
            TextKey::TikzTemplateResetButton,
            TextKey::CommonCancel,
            TextKey::TikzTemplateSaveButton,
        ] {
            let label = assert_label_fits(&output, region, app.tr(key));
            assert!(label.left() > right);
            right = label.right();
        }
        assert_label_fits(&output, region, app.tr(TextKey::TikzStopping));
        for key in [
            TextKey::TikzCode,
            TextKey::TikzTemplate,
            TextKey::TikzAddCwl,
        ] {
            assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::Shape::Text(shape) if shape.galley.text() == app.tr(key))));
        }
    }
}

fn assert_stale_dot(frame: &egui::FullOutput, button: Rect, tokens: ThemeTokens) {
    let center = button.right_top() + egui::vec2(-2.0, 2.0);
    for (radius, fill) in [(5.0, tokens.card_bg.to_opaque()), (3.5, tokens.accent)] {
        assert!(
            frame.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Circle(circle) if circle.center == center
                    && circle.radius == radius && circle.fill == fill
                    && clipped.clip_rect.contains_rect(circle.visual_bounding_rect())
            )),
            "missing stale indicator circle with radius {radius}"
        );
    }
}
