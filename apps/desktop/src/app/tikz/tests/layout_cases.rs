use super::*;
use crate::app::{completion::keys, tikz::highlight::TikzSyntaxPalette, zone_nav::ZoneKind};
use crate::settings::BackgroundMode;
use egui::{
    epaint::TextShape,
    text::{CCursor, CCursorRange},
};

mod render;

const CTRL: egui::Modifiers = egui::Modifiers {
    ctrl: true,
    command: true,
    ..egui::Modifiers::NONE
};

#[test]
fn tikz_line_numbers_follow_wrapped_rows_blank_lines_and_the_last_empty_line() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let source = format!(
        "{}\n\n\\node[above=2pt] {{50\\%}}; % note\n",
        "Tiếng Việt ".repeat(20)
    );
    app.tikz.source.code.clone_from(&source);
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    let range = CCursorRange::two(CCursor::new(90), CCursor::new(70));
    let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
    state.cursor.set_char_range(Some(range));
    state.store(&ctx, id);

    let output = stable_frame(&mut app, &ctx);
    let (code_index, code) = code_shape(&output, &source);
    let palette = syntax_palette(&app, false);
    let lines = number_shapes(&output, palette);
    assert_eq!(
        lines
            .iter()
            .map(|line| line.galley.text())
            .collect::<Vec<_>>(),
        ["1", "2", "3", "4"]
    );
    let rows = &code.galley.rows;
    let first_last = rows.iter().position(|row| row.ends_with_newline).unwrap();
    assert!(first_last > 1);
    let first_rows = [0, first_last + 1, first_last + 2, first_last + 3];
    for (line, row) in lines.iter().zip(first_rows) {
        let number_mid = line.pos.y + line.galley.rect.center().y;
        let row_mid = code.pos.y + rows[row].rect().center().y;
        assert!((number_mid - row_mid).abs() <= 1.0);
    }
    assert_eq!(lines[0].fallback_color, palette.gutter_active_text);
    assert!(lines[1..]
        .iter()
        .all(|line| line.fallback_color == palette.gutter_text));

    let (index, tint) = output
        .shapes
        .iter()
        .enumerate()
        .find_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == palette.current_line_bg => {
                Some((index, rect.rect))
            }
            _ => None,
        })
        .expect("caret tint");
    assert!(index < code_index);
    assert!((tint.top() - (code.pos.y + rows[0].rect().top())).abs() < 1.0);
    assert!((tint.bottom() - (code.pos.y + rows[first_last].rect().bottom())).abs() < 1.0);
    assert!(rows.iter().any(|row| row
        .visuals
        .mesh
        .vertices
        .iter()
        .any(|vertex| vertex.color == palette.selection_bg)));
    for (token, color) in [
        (r"\node", palette.command),
        ("above", palette.option_key),
        ("2pt", palette.number),
        ("% note", palette.comment),
    ] {
        assert!(
            code.galley.job.sections.iter().any(|section| {
                code.galley.text()
                    [usize::from(section.byte_range.start)..usize::from(section.byte_range.end)]
                    == *token
                    && section.format.color == color
            }),
            "{token}"
        );
    }
    assert!(code.galley.job.sections.iter().any(|section| {
        code.galley.text()
            [usize::from(section.byte_range.start)..usize::from(section.byte_range.end)]
            .contains(r"\%")
            && section.format.color == palette.plain
    }));
    assert_eq!(app.tikz.source.code, source);

    let output = run_tikz_frame(
        &mut app,
        &ctx,
        vec![zone_key_event(egui::Key::A, true, CTRL), egui::Event::Copy],
    );
    assert!(output.platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(copied) if copied == &source)
    }));

    keys::set_text_cursor(&ctx, id, source.chars().count());
    let output = stable_frame(&mut app, &ctx);
    assert!(number_shapes(&output, palette).iter().any(|number| {
        number.galley.text() == "4" && number.fallback_color == palette.gutter_active_text
    }));
}

#[test]
fn tikz_wrapped_continuation_rows_indent_one_tab_past_line_start_and_preserve_hit_testing() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let source = concat!(
        "\\begin{tikzpicture}\n",
        "  \\fill[pattern=north west lines] (0,0) -- (1,2) -- (3,-1) -- (4,5) -- (6,7) -- cycle;\n",
        "\\draw[thick, dashed] (0,0) -- (1,1) -- (2,2) -- (3,3) -- (4,4) -- (5,5) -- (6,6);\n",
        "\\end{tikzpicture}",
    );
    app.tikz.source.code = source.into();
    let output = stable_frame(&mut app, &ctx);
    let (_, code) = code_shape(&output, source);
    let rows = &code.galley.rows;

    // Line 1 does not wrap.
    assert!(rows[0].ends_with_newline);
    assert_eq!(rows[0].pos.x, 0.0);

    // Line 2 starts with 2 spaces ("  "), so its wrapped continuation rows indent 1 extra tab (4 spaces).
    let line2_first = &rows[1];
    assert!(!line2_first.ends_with_newline);
    assert_eq!(line2_first.pos.x, 0.0);
    let line2_leading_x = line2_first.x_offset(egui::text::CharIndex(2));
    assert!(line2_leading_x > 0.0);
    let line2_cont = &rows[2];
    assert!(
        (line2_cont.pos.x - line2_leading_x * 2.0).abs() <= 1.0,
        "expected continuation indent ~{}, got {}",
        line2_leading_x * 2.0,
        line2_cont.pos.x
    );
    assert!(
        line2_cont.rect().right() <= code.galley.job.wrap.max_width + 1.0,
        "wrapped continuation row should stay within wrap width"
    );

    // Line 3 starts at column 0, so its wrapped continuation row indents 1 tab (2 spaces).
    let line3_start = rows
        .iter()
        .enumerate()
        .skip(2)
        .find_map(|(idx, row)| row.ends_with_newline.then_some(idx + 1))
        .expect("line 3 start");
    assert_eq!(rows[line3_start].pos.x, 0.0);
    assert!(!rows[line3_start].ends_with_newline);
    let line3_cont = &rows[line3_start + 1];
    assert!(
        (line3_cont.pos.x - line2_leading_x).abs() <= 1.0,
        "expected unindented line continuation indent ~{}, got {}",
        line2_leading_x,
        line3_cont.pos.x
    );

    // Caret positioning and pointer hit-testing round-trip on the indented continuation row.
    let cont_char = rows[0].glyphs.len() + 1 + line2_first.glyphs.len() + 1;
    let caret_rect = code.galley.pos_from_cursor(CCursor::new(cont_char));
    assert!(caret_rect.left() > line2_cont.pos.x);
    let hit = code
        .galley
        .cursor_from_pos(egui::vec2(caret_rect.left(), caret_rect.center().y));
    assert_eq!(usize::from(hit.index), cont_char);
    assert_eq!(app.tikz.source.code, source);
}

#[test]
fn tikz_scrolled_gutter_draws_only_visible_numbers_and_grows_at_digit_boundaries() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();

    let mut widths = Vec::new();
    for count in [9, 10, 100, 1000] {
        app.tikz.source.code = "line\n".repeat(count - 1) + "last";
        let output = stable_frame(&mut app, &ctx);
        let palette = syntax_palette(&app, false);
        let gutter = gutter_rect(&output, palette);
        widths.push(gutter.width());
        let numbers = number_shapes(&output, palette);
        assert!(numbers.len() < 40);
        if count == 10 {
            let one = numbers
                .iter()
                .find(|shape| shape.galley.text() == "1")
                .expect("line 1");
            let ten = numbers
                .iter()
                .find(|shape| shape.galley.text() == "10")
                .expect("line 10");
            assert!(
                (one.visual_bounding_rect().right() - ten.visual_bounding_rect().right()).abs()
                    <= 1.5,
                "line numbers should share a right-aligned edge"
            );
            assert!(one.pos.x > ten.pos.x);
        }
    }
    assert!(widths.windows(2).all(|width| width[1] > width[0] + 4.0));
    app.tikz.source.code = "line\n".repeat(8) + "last";
    let shrunk = stable_frame(&mut app, &ctx);
    let shrunk_width = gutter_rect(&shrunk, syntax_palette(&app, false)).width();
    assert!((shrunk_width - widths[0]).abs() <= 0.5);
    app.tikz.source.code = "line\n".repeat(999) + "last";
    let _ = stable_frame(&mut app, &ctx);

    let zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .unwrap()
        .rect;
    let initial = stable_frame(&mut app, &ctx);
    let palette = syntax_palette(&app, false);
    let old_y = code_shape(&initial, &app.tikz.source.code).1.pos.y;
    assert!(zone.contains_rect(gutter_rect(&initial, palette)));

    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(zone.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -453.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let output = stable_frame(&mut app, &ctx);
    let (_, code) = code_shape(&output, &app.tikz.source.code);
    assert!(code.pos.y < old_y);
    let gutter = gutter_rect(&output, palette);
    let lines = number_shapes(&output, palette);
    let first_visible = lines
        .first()
        .unwrap()
        .galley
        .text()
        .parse::<usize>()
        .unwrap();
    assert!(first_visible > 1);
    assert!(zone.contains_rect(gutter));
    for (shape, expected) in lines.iter().zip(first_visible..) {
        assert_eq!(shape.galley.text().parse::<usize>().unwrap(), expected);
        let row = &code.galley.rows[expected - 1];
        let row_rect = row.rect().translate(code.pos.to_vec2());
        assert!(row_rect.top() < gutter.bottom() && row_rect.bottom() > gutter.top());
        assert!((row_rect.center().y - (shape.pos.y + shape.galley.rect.center().y)).abs() <= 1.0);
    }
}

#[test]
fn tikz_layout_cache_reuses_analysis_and_invalidates_on_edits_width_scale_font_and_color() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let original = r"\node[above=2pt] {50\%}; % note";
    app.tikz.source.code = original.into();
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    keys::set_text_cursor(&ctx, id, original.chars().count());
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text(" edited".into())]);
    let edited = app.tikz.source.code.clone();
    let first = stable_frame(&mut app, &ctx);
    let first_galley = &code_shape(&first, &edited).1.galley;
    let scans = app.tikz.layout.scan_count;
    let layouts = app.tikz.layout.layout_count;
    let idle = stable_frame(&mut app, &ctx);
    assert!(Arc::ptr_eq(
        first_galley,
        &code_shape(&idle, &edited).1.galley
    ));
    assert_eq!(app.tikz.layout.scan_count, scans);
    assert_eq!(app.tikz.layout.layout_count, layouts);

    let mut expected_layouts = layouts;
    let mut before = Arc::clone(first_galley);
    for change in ["resize", "scale", "font", "dark", "image", "accent"] {
        if change == "scale" {
            ctx.set_pixels_per_point(1.25);
        } else if change == "font" {
            ctx.all_styles_mut(|style| {
                style
                    .text_styles
                    .get_mut(&egui::TextStyle::Monospace)
                    .unwrap()
                    .size += 2.0
            });
        } else if change == "dark" {
            ctx.set_theme(egui::Theme::Dark);
        } else if change == "image" {
            set_image_background(&mut app, &ctx);
        } else if change == "accent" {
            app.persisted.background_accent_enabled = false;
        }
        let width = MIN_WINDOW_SIZE[0] + 300.0;
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, MIN_WINDOW_SIZE[1]));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
        let galley = &code_shape(&output, &edited).1.galley;
        assert!(app.tikz.layout.layout_count > expected_layouts, "{change}");
        assert!(!Arc::ptr_eq(&before, galley));
        if change == "resize" {
            assert!(galley.job.wrap.max_width > before.job.wrap.max_width);
        }
        expected_layouts = app.tikz.layout.layout_count;
        before = Arc::clone(galley);
        assert_eq!(app.tikz.layout.scan_count, scans, "{change}");
        assert_eq!(app.tikz.source.code, edited);
    }

    let selection = CCursorRange::two(CCursor::new(4), CCursor::new(1));
    let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
    state.cursor.set_char_range(Some(selection));
    state.store(&ctx, id);
    ctx.set_theme(egui::Theme::Light);
    stable_frame(&mut app, &ctx);
    assert_eq!(
        egui::TextEdit::load_state(&ctx, id)
            .unwrap()
            .cursor
            .char_range(),
        Some(selection)
    );
    assert_eq!(app.tikz.layout.scan_count, scans);

    press_tikz_key(&mut app, &ctx, egui::Key::Z, CTRL);
    assert_eq!(app.tikz.source.code, original);
    assert!(app.tikz.layout.scan_count > scans);
}

fn code_shape<'frame>(
    output: &'frame egui::FullOutput,
    source: &str,
) -> (usize, &'frame TextShape) {
    output
        .shapes
        .iter()
        .enumerate()
        .find_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == source => Some((index, shape)),
            _ => None,
        })
        .expect("code text shape")
}

fn syntax_palette(app: &App, dark: bool) -> TikzSyntaxPalette {
    TikzSyntaxPalette::from_theme(
        app.theme_tokens_for_mode(dark),
        app.active_canvas_palette(dark),
    )
}

fn number_shapes(output: &egui::FullOutput, palette: TikzSyntaxPalette) -> Vec<&TextShape> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.fallback_color == palette.gutter_text
                    || text.fallback_color == palette.gutter_active_text =>
            {
                Some(text)
            }
            _ => None,
        })
        .collect()
}

fn gutter_rect(output: &egui::FullOutput, palette: TikzSyntaxPalette) -> Rect {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == palette.gutter_bg && shape.rect.width() < 100.0 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("gutter background")
}

fn set_image_background(app: &mut App, ctx: &egui::Context) {
    app.persisted.background_mode = BackgroundMode::Image;
    app.persisted.canvas_opacity = 0.7;
    app.persisted.background_accent_enabled = true;
    app.persisted.background_accent = Some([71, 155, 221]);
    app.background.background_texture = Some(ctx.load_texture(
        "test-tikz-wallpaper",
        egui::ColorImage::filled([2, 2], egui::Color32::from_rgb(58, 97, 160)),
        egui::TextureOptions::LINEAR,
    ));
}
