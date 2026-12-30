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
