//! Frame-level checks for the TikZ footer split and responsive cards.

use super::*;
use crate::{
    app::{completion::keys, tikz::state::Preview, zone_nav::ZoneKind},
    theme,
    ui::controls::NUMERIC_CONTROL_WIDTH,
};
use egui::{Event as Input, FullOutput, Key, Modifiers, Shape};

struct Workspace {
    app: App,
    ctx: egui::Context,
    path: PathBuf,
    _directory: tempfile::TempDir,
}

impl Workspace {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let mut app = new_app().with_settings_path(path.clone(), None);
        let ctx = setup_tikz_zone_ctx(false);
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        app.office.bridge_ready = true;
        app.activate_tikz_tab();
        app.tikz.source.code = "\\begin{tikzpicture}\n  \\fr".into();
        app.tikz.vocab.set_cwl_dir(directory.path().to_owned());
        stable_frame(&mut app, &ctx);
        Self {
            app,
            ctx,
            path,
            _directory: directory,
        }
    }

    fn frame(&mut self, events: Vec<Input>) -> FullOutput {
        run_tikz_frame(&mut self.app, &self.ctx, events)
    }

    fn id(&self, zone: ZoneKind, index: usize) -> egui::Id {
        self.app
            .navigation
            .zone_nav
            .snapshot
            .zone(zone)
            .unwrap()
            .control_ids[index]
    }

    fn control(&self, zone: ZoneKind, index: usize) -> Rect {
        self.ctx.read_response(self.id(zone, index)).unwrap().rect
    }

    fn scale(&self) -> Pos2 {
        self.control(ZoneKind::Footer, 2).center()
    }

    fn focus_scale(&mut self) {
        let id = self.id(ZoneKind::Footer, 2);
        self.app.mark_keyboard_focus_visible(&self.ctx);
        self.ctx.memory_mut(|memory| memory.request_focus(id));
        self.frame(vec![]);
        assert_eq!(self.ctx.memory(|memory| memory.focused()), Some(id));
    }

    fn suggestions(&mut self) -> egui::Id {
        let id = self.app.tikz.code_editor_id.unwrap();
        self.ctx.memory_mut(|memory| memory.request_focus(id));
        keys::set_text_cursor(&self.ctx, id, self.app.tikz.source.code.chars().count());
        self.frame(vec![]);
        press_tikz_key(&mut self.app, &self.ctx, Key::Space, Modifiers::CTRL);
        assert!(self.app.tikz.completion.open);
        assert_eq!(self.ctx.memory(|memory| memory.focused()), Some(id));
        id
    }

    fn press(&mut self) -> Pos2 {
        let pos = self.scale();
        self.frame(vec![Input::PointerMoved(pos), button(pos, true)]);
        pos
    }

    fn no_save(&mut self) {
        self.app.finish_zoom_saves();
        assert!(!self.app.preferences.settings_dirty);
        assert!(
            !self.path.exists(),
            "unexpected settings write with split ratio {}",
            Settings::load_from_path(&self.path).tikz_split_ratio
        );
        assert_eq!(self.app.persisted.tikz_split_ratio, 0.5);
    }

    fn saved(&mut self, ratio: f32) {
        assert_eq!(self.app.persisted.tikz_split_ratio, ratio);
        self.app.finish_zoom_saves();
        assert!(self.path.is_file());
        assert_eq!(Settings::load_from_path(&self.path).tikz_split_ratio, ratio);
    }

    fn preview(&mut self) -> egui::TextureId {
        let texture = self.ctx.load_texture(
            "split-preview",
            egui::ColorImage::filled([8, 4], egui::Color32::WHITE),
            Default::default(),
        );
        let id = texture.id();
        self.app.tikz.preview = Some(Preview {
            source: self.app.tikz.source.clone(),
            texture,
            png: png_with_metadata(&self.app.tikz.source).into(),
            size_pt: Vec2::new(200.0, 100.0),
        });
        id
    }
}

fn button(pos: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn wheel(pos: Pos2, steps: f32, modifiers: Modifiers) -> Vec<Input> {
    vec![
        Input::PointerMoved(pos),
        Input::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, steps),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers,
        },
    ]
}

fn panes(output: &FullOutput, fill: egui::Color32, ratio: f32) -> [Rect; 2] {
    let rects: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(shape)
                if shape.fill == fill && shape.rect.height() > viewport().height() / 2.0 =>
            {
                assert!(clipped.clip_rect.expand(1.0).contains_rect(shape.rect));
                assert_eq!(shape.corner_radius, theme::SURFACE_CORNER_RADIUS);
                Some(shape.rect)
            }
            _ => None,
        })
        .collect();
    let [left, right]: [Rect; 2] = rects.try_into().expect("two pane backgrounds");
    let available = left.width() + right.width();
    assert!(
        (left.width() - available * ratio).abs() < 1.0,
        "{ratio}: {left:?} {right:?}"
    );
    assert!((right.left() - left.right() - theme::SPACE_MD).abs() < 1.0);
    assert!((right.height() - left.height()).abs() < 1.0);
    [left, right]
}

fn cards(output: &FullOutput, ratio: f32) -> [Rect; 2] {
    panes(output, ThemeTokens::for_mode(false).card_bg, ratio)
}

fn assert_drag(work: &mut Workspace, output: &FullOutput, title: TextKey, percent: u32) {
    let drag = work.app.tikz.split_drag.as_ref().expect("active drag");
    assert_eq!(drag.start_ratio, 0.5);
    let ratio = percent as f32 / 100.0;
    assert_eq!(drag.preview_ratio, ratio);
    assert!(!work.app.tikz.completion.open);
    let tokens = work.app.theme_tokens_for_mode(false);
    let fill = egui::Color32::WHITE.lerp_to_gamma(tokens.accent, 0.08);
    let outline = egui::Color32::WHITE.lerp_to_gamma(tokens.accent, 0.45);
    let [left, right] = panes(output, fill, ratio);
    for (rect, key, value) in [
        (left, title, percent),
        (right, TextKey::TikzPreview, 100 - percent),
    ] {
        let label = format!("{}\n{value}%", work.app.tr(key));
        let bounds = assert_label_fits(output, rect, &label);
        assert!(
            bounds.center().distance(rect.center()) < 3.0,
            "{bounds:?} in {rect:?}"
        );
        let mut edges = [0; 4];
        for clipped in &output.shapes {
            if let Shape::LineSegment { points, stroke } = &clipped.shape {
                let [start, end] = *points;
                if stroke.color == outline && rect.contains(start) && start.distance(end) <= 6.1 {
                    for (count, distance) in edges.iter_mut().zip([
                        start.x - rect.left(),
                        rect.right() - start.x,
                        start.y - rect.top(),
                        rect.bottom() - start.y,
                    ]) {
                        if distance < 1.5 {
                            *count += 1;
                        }
                    }
                }
            }
        }
        assert!(
            edges.iter().all(|count| *count > 5),
            "missing dashes {edges:?}"
        );
    }
    assert_label_fits(output, viewport(), &format!("{percent}/{}", 100 - percent));
    work.no_save();
}

#[test]
fn default_and_extreme_splits_have_an_empty_gap_and_footer_separator() {
    let mut work = Workspace::new();
    assert_eq!(work.app.persisted.tikz_split_ratio, 0.5);
    for ratio in [0.5, 0.2, 0.8] {
        work.app.persisted.tikz_split_ratio = ratio;
        let output = work.frame(vec![]);
        let [left, right] = cards(&output, ratio);
        let gap = Rect::from_min_max(left.right_top(), right.left_bottom()).shrink(1.0);
        assert!(!output.shapes.iter().any(|shape| gap
            .contains(shape.shape.visual_bounding_rect().center())
            && shape.shape.visual_bounding_rect().width() < 40.0));
        let pos = gap.center();
        let hover = work.frame(vec![Input::PointerMoved(pos)]);
        assert_ne!(
            hover.platform_output.cursor_icon,
            egui::CursorIcon::ResizeHorizontal
        );
        work.frame(vec![button(pos, true)]);
        work.frame(vec![Input::PointerMoved(pos + Vec2::new(40.0, 0.0))]);
        assert!(work.ctx.dragged_id().is_none());
        work.frame(vec![button(pos, false)]);
        assert_eq!(work.app.persisted.tikz_split_ratio, ratio);
        let dpi = work.control(ZoneKind::Footer, 1);
        let label = assert_label_fits(&output, viewport(), work.app.tr(TextKey::TikzColumnScale));
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, Shape::LineSegment { points: [start, end], .. }
                if start.x == end.x && start.x > dpi.right() && start.x < label.left()
                    && start.y < dpi.center().y && end.y > dpi.center().y
        )));
    }
}

#[test]
fn primary_drag_skips_layout_and_preview_until_one_release_commit() {
    let mut work = Workspace::new();
    let texture = work.preview();
    let editor = work.suggestions();
    let origin = work.press();
    let counts = |app: &App| (app.tikz.layout.layout_count, app.tikz.layout.scan_count);
    let before = counts(&work.app);
    for (offset, percent) in [(12.0, 55), (31.0, 65), (60.0, 80), (-60.0, 20), (20.0, 60)] {
        let output = work.frame(vec![Input::PointerMoved(origin + Vec2::new(offset, 0.0))]);
        assert_eq!(counts(&work.app), before);
        assert_eq!(
            work.app.tikz.split_drag.as_ref().unwrap().covered_focus,
            Some(editor)
        );
        assert_drag(&mut work, &output, TextKey::TikzCode, percent);
        assert!(!output
            .shapes
            .iter()
            .any(|shape| shape.shape.texture_id() == texture));
    }
    let output = work.frame(vec![button(origin + Vec2::new(20.0, 0.0), false)]);
    assert!(work.app.tikz.split_drag.is_none());
    assert_eq!(work.ctx.memory(|memory| memory.focused()), Some(editor));
    cards(&output, 0.6);
    work.saved(0.6);
    // A second atomic save would replace this timestamp.
    fs::File::options()
        .write(true)
        .open(&work.path)
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    stable_frame(&mut work.app, &work.ctx);
    work.saved(0.6);
    assert_eq!(
        work.path.metadata().unwrap().modified().unwrap(),
        std::time::SystemTime::UNIX_EPOCH
    );
}

#[test]
fn inline_drag_titles_and_release_at_start_without_saving() {
    for title in [TextKey::TikzTemplate, TextKey::TikzAddCwl] {
        let mut work = Workspace::new();
        if title == TextKey::TikzTemplate {
            work.app.open_tikz_template_editor(&work.ctx);
        } else {
            work.app.open_tikz_cwl_manager(&work.ctx);
        }
        stable_frame(&mut work.app, &work.ctx);
        let origin = work.press();
        for (offset, percent) in [(20.0, 60), (0.0, 50)] {
            let output = work.frame(vec![Input::PointerMoved(origin + Vec2::new(offset, 0.0))]);
            assert_drag(&mut work, &output, title, percent);
        }
        let output = work.frame(vec![button(origin, false)]);
        assert!(work.app.tikz.split_drag.is_none());
        cards(&output, 0.5);
        work.no_save();
    }
}

fn dragging() -> (Workspace, Pos2, egui::Id) {
    let mut work = Workspace::new();
    let editor = work.suggestions();
    let pos = work.press() + Vec2::new(30.0, 0.0);
    work.frame(vec![Input::PointerMoved(pos)]);
    assert_ne!(
        work.app.tikz.split_drag.as_ref().unwrap().preview_ratio,
        0.5
    );
    (work, pos, editor)
}

#[test]
fn escape_restores_editor_immediately_and_held_pointer_cannot_restart_drag() {
    let (mut work, pos, editor) = dragging();
    for events in [
        vec![zone_key_event(Key::Escape, true, Modifiers::NONE)],
        vec![Input::PointerMoved(pos + Vec2::new(10.0, 0.0))],
        vec![button(pos, false)],
    ] {
        let output = work.frame(events);
        assert!(work.app.tikz.split_drag.is_none());
        assert_eq!(work.ctx.memory(|memory| memory.focused()), Some(editor));
        cards(&output, 0.5);
        work.no_save();
    }
}

#[test]
fn window_focus_loss_cancels_drag() {
    let (mut work, pos, _) = dragging();
    let mut output = work.ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            focused: false,
            ..Default::default()
        },
        |ui| work.app.draw_ui(ui),
    );
    output.textures_delta.clear();
    assert!(work.app.tikz.split_drag.is_none());
    cards(&output, 0.5);
    work.frame(vec![button(pos, false)]);
    work.no_save();
}

#[test]
fn blocking_modal_and_tab_leave_cancel_drag() {
    for modal in [true, false] {
        let (mut work, pos, _) = dragging();
        if modal {
            work.app.tikz.template_missing_placeholder_warning = true;
        } else {
            work.app.navigation.tab = AppTab::Editor;
        }
        work.frame(vec![]);
        assert!(work.app.tikz.split_drag.is_none());
        work.no_save();
        work.frame(vec![button(pos, false)]);
        work.no_save();
    }
}

#[test]
fn missing_primary_state_without_release_cancels_drag() {
    let (mut work, _, _) = dragging();
    // Simulate lost pointer capture without a PointerButton release event.
    work.ctx
        .input_mut(|input| input.pointer = Default::default());
    let output = work.frame(vec![]);
    assert!(work
        .ctx
        .input(|input| !input.pointer.primary_down() && !input.pointer.primary_released()));
    assert!(work.app.tikz.split_drag.is_none());
    work.no_save();
    cards(&output, 0.5);
}

#[test]
fn wheel_dismisses_completion_steps_clamps_and_persists_without_changing_office_width() {
    let mut work = Workspace::new();
    work.app.office.is_tikz = true;
    work.app.office.session = Some("split".into());
    work.app.tikz.width_pt = Some(144.0);
    work.suggestions();
    let mut percent = 50_i32;
    for step in [1, -1].into_iter().chain([1; 7]).chain([-1; 13]) {
        percent = (percent + step * 5).clamp(20, 80);
        let ratio = percent as f32 / 100.0;
        let output = work.frame(wheel(work.scale(), step as f32, Modifiers::NONE));
        assert!(!work.app.tikz.completion.open);
        assert!(work.app.tikz.split_drag.is_none());
        assert_eq!(work.app.tikz.width_pt, Some(144.0));
        work.saved(ratio);
        cards(&output, ratio);
    }
}

#[test]
fn footer_arrows_step_and_clamp_both_directions() {
    let mut work = Workspace::new();
    work.focus_scale();
    let mut percent = 50_i32;
    for (keys, step, count) in [
        ([Key::ArrowRight, Key::ArrowUp], 5, 7),
        ([Key::ArrowDown, Key::ArrowLeft], -5, 13),
    ] {
        for index in 0..count {
            let key = keys[index % 2];
            let output = work.frame(vec![
                zone_key_event(key, true, Modifiers::NONE),
                zone_key_event(key, false, Modifiers::NONE),
            ]);
            percent = (percent + step).clamp(20, 80);
            let ratio = percent as f32 / 100.0;
            work.saved(ratio);
            cards(&output, ratio);
        }
    }
}

#[test]
fn direct_entry_accepts_percent_pairs_and_single_points_by_click_or_enter() {
    for (index, (input, ratio)) in [
        ("35", 0.35),
        ("35%", 0.35),
        ("35/65", 0.35),
        ("33", 0.33),
        ("10", 0.2),
        ("95", 0.8),
    ]
    .into_iter()
    .enumerate()
    {
        let mut work = Workspace::new();
        let enter = || zone_key_event(Key::Enter, true, Modifiers::NONE);
        if index % 2 == 0 {
            work.focus_scale();
            work.frame(vec![enter()]);
        } else {
            let pos = work.press();
            work.frame(vec![button(pos, false)]);
        }
        work.frame(vec![Input::Text(input.into())]);
        work.no_save();
        let output = work.frame(vec![enter()]);
        work.saved(ratio);
        cards(&output, ratio);
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&work.ctx));
    }
}

fn mesh_center(output: &FullOutput, id: egui::TextureId) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Mesh(mesh) if mesh.texture_id == id => Some(mesh.calc_bounds().center()),
            _ => None,
        })
        .expect("preview texture")
}

#[test]
fn ctrl_wheel_immediately_after_drag_release_preserves_new_center() {
    let mut work = Workspace::new();
    let texture = work.preview();
    let old = mesh_center(&work.frame(vec![]), texture);
    let pos = work.press() + Vec2::new(40.0, 0.0);
    work.frame(vec![Input::PointerMoved(pos)]);
    let released = work.frame(vec![button(pos, false)]);
    let center = mesh_center(&released, texture);
    assert!(center.x > old.x + 50.0);
    let zoomed = work.frame(wheel(center, 1.0, Modifiers::CTRL));
    assert_eq!(work.app.persisted.tikz_zoom, 1.1);
    assert!(work.app.tikz.preview_pan.length() < 0.2);
    assert!(mesh_center(&zoomed, texture).distance(center) < 1.0);
    work.saved(0.7);
}

#[test]
fn ctrl_wheel_after_split_uses_new_canvas_center_and_rejects_cached_region() {
    let mut work = Workspace::new();
    let texture = work.preview();
    let initial = stable_frame(&mut work.app, &work.ctx);
    let old = mesh_center(&initial, texture);
    let [left, right] = cards(&initial, 0.5);
    let center = old + Vec2::new((left.width() + right.width()) * 0.15, 0.0);
    // Change the preference between passes so the previous region is still cached.
    work.app.persisted.tikz_split_ratio = 0.8;
    let mut synchronized = false;
    let mut output = work.ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            events: wheel(center, 1.0, Modifiers::CTRL),
            ..Default::default()
        },
        |ui| {
            work.app.draw_ui(ui);
            // egui clears the discard reasons when it reruns the pass.
            synchronized |= ui.ctx().output(|output| {
                output
                    .request_discard_reasons
                    .iter()
                    .any(|cause| cause.reason == "synchronize TikZ zoom and preview header")
            });
        },
    );
    output.textures_delta.clear();
    assert_eq!(work.app.persisted.tikz_zoom, 1.1);
    assert!(work.app.tikz.preview_pan.length() < 0.2);
    assert!(mesh_center(&output, texture).distance(center) < 1.0);
    assert!(synchronized);
    assert_label_fits(&output, viewport(), "110%");
    work.app.finish_zoom_saves();
}

fn header(card: Rect) -> Rect {
    Rect::from_min_size(
        card.min,
        Vec2::new(card.width(), theme::SPACE_LG + theme::BUTTON_HEIGHT + 2.0),
    )
}

fn label_count(output: &FullOutput, area: Rect, label: &str) -> usize {
    output
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, Shape::Text(text)
                if text.galley.text() == label && area.contains(text.visual_bounding_rect().center()))
        })
        .count()
}

fn assert_controls(work: &Workspace, zone: ZoneKind, card: Rect) -> [Rect; 2] {
    let first = work.control(zone, 0);
    let second = work.control(zone, 1);
    let area = header(card);
    assert!(
        area.contains_rect(first) && area.contains_rect(second) && first.right() < second.left(),
        "{area:?}: {first:?} {second:?}"
    );
    if zone == ZoneKind::TikzPreview {
        assert_eq!(first.width(), NUMERIC_CONTROL_WIDTH);
    }
    [first, second]
}

fn assert_button_icon(
    work: &Workspace,
    output: &FullOutput,
    zone: ZoneKind,
    index: usize,
    label: TextKey,
    tooltip: TextKey,
) {
    let id = work.id(zone, index);
    let rect = work.control(zone, index);
    let node = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find_map(|(key, node)| (*key == id.accesskit_id()).then_some(node))
        .unwrap();
    assert_eq!(node.role(), egui::Role::Button);
    assert_eq!(node.label(), Some(work.app.tr(label)));
    assert_eq!(node.description(), Some(work.app.tr(tooltip)));
    let texture_name = match label {
        TextKey::TikzAddCwl => "tabler-icon-file-upload",
        TextKey::TikzTemplate => "tabler-icon-template",
        TextKey::TikzPreview => "tabler-icon-eye",
        _ => unreachable!(),
    };
    let manager = work.ctx.tex_manager();
    let textures = manager.read();
    assert!(
        output.shapes.iter().any(|clipped| {
            let bounds = clipped.shape.visual_bounding_rect();
            rect.contains_rect(bounds)
                && clipped.clip_rect.contains_rect(bounds)
                && textures
                    .meta(clipped.shape.texture_id())
                    .is_some_and(|meta| meta.name == texture_name)
        }),
        "missing {texture_name} in {rect:?}"
    );
}

#[test]
fn full_and_title_hidden_headers_keep_localized_controls_at_minimum_size() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.app.persisted.language = language;
        let full = work.frame(vec![]);
        let [left, right] = cards(&full, 0.5);
        let width = left.width() + right.width();
        for (zone, card, title) in [
            (ZoneKind::TikzHeader, left, TextKey::TikzCode),
            (ZoneKind::TikzPreview, right, TextKey::TikzPreview),
        ] {
            work.app.persisted.tikz_split_ratio = 0.5;
            work.frame(vec![]);
            let [first, last] = assert_controls(&work, zone, card);
            let heading = assert_label_fits(&full, header(card), work.app.tr(title));
            assert!(heading.right() < first.left());
            // Leave room for the buttons and only half of the measured heading.
            let fraction =
                (last.right() - first.left() + 2.0 * theme::SPACE_LG + heading.width() * 0.5)
                    / width;
            let preview = zone == ZoneKind::TikzPreview;
            let ratio = if preview { 1.0 - fraction } else { fraction };
            work.app.persisted.tikz_split_ratio = ratio;
            let compact = work.frame(vec![]);
            let narrow = cards(&compact, ratio)[usize::from(preview)];
            let [start, end] = assert_controls(&work, zone, narrow);
            assert_eq!(
                label_count(&compact, header(narrow), work.app.tr(title)),
                usize::from(preview)
            );
            for (frame, buttons) in [(&full, [first, last]), (&compact, [start, end])] {
                let labels = if preview {
                    ["100%", work.app.tr(TextKey::TikzPreview)]
                } else {
                    [
                        work.app.tr(TextKey::TikzAddCwl),
                        work.app.tr(TextKey::TikzTemplate),
                    ]
                };
                for (rect, label) in buttons.into_iter().zip(labels) {
                    assert_label_fits(frame, rect, label);
                }
            }
        }
    }
}

#[test]
fn narrow_preview_compacts_cleanly_and_reaches_icon_only_in_every_locale() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.ctx.enable_accesskit();
        work.app.persisted.language = language;
        work.app.persisted.tikz_split_ratio = 0.8;
        let output = stable_frame(&mut work.app, &work.ctx);
        let right = cards(&output, 0.8)[1];
        let [zoom, button] = assert_controls(&work, ZoneKind::TikzPreview, right);
        let title = work.app.tr(TextKey::TikzPreview);
        let before_zoom = Rect::from_min_max(right.min, zoom.left_bottom());
        assert_eq!(label_count(&output, before_zoom, title), 0);
        // English `[76px zoom + Preview]` fits Tier 1 at 80/20 on MIN_WINDOW_SIZE,
        // while longer locales (`vi`, `ru`) drop to Tier 2 icon-only.
        if language == Language::En {
            assert_label_fits(&output, button, title);
        } else {
            assert_eq!(label_count(&output, button, title), 0);
            assert_eq!(button.size(), Vec2::splat(theme::BUTTON_HEIGHT));
        }
        assert_button_icon(
            &work,
            &output,
            ZoneKind::TikzPreview,
            1,
            TextKey::TikzPreview,
            TextKey::TikzPreviewTooltip,
        );
        assert_hover(&mut work, button, TextKey::TikzPreviewTooltip);

        // Narrower than full controls forces Tier 2 icon-only while preserving full zoom in every locale.
        let mut compact = work.ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(140.0);
            let tokens = work.app.theme_tokens(ui);
            work.app.draw_tikz_preview_header(ui, tokens);
        });
        compact.textures_delta.clear();
        let compact_area =
            Rect::from_min_size(Pos2::ZERO, Vec2::new(140.0, theme::BUTTON_HEIGHT + 4.0));
        assert_eq!(label_count(&compact, compact_area, title), 0);
        assert_label_fits(&compact, compact_area, "100%");
    }
}

fn assert_hover(work: &mut Workspace, button: Rect, tooltip: TextKey) {
    work.frame(vec![Input::PointerMoved(button.center())]);
    let hovered = stable_frame(&mut work.app, &work.ctx);
    assert_label_fits(&hovered, viewport(), work.app.tr(tooltip));
}

#[test]
fn narrow_zoom_and_wrapped_placeholder_fit_every_locale() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.ctx.enable_accesskit();
        work.app.persisted.language = language;
        work.app.persisted.tikz_split_ratio = 0.8;
        let output = stable_frame(&mut work.app, &work.ctx);
        let right = cards(&output, 0.8)[1];
        let [zoom, _] = assert_controls(&work, ZoneKind::TikzPreview, right);
        assert_label_fits(&output, zoom, "100%");
        let placeholder = work.app.tr(TextKey::TikzEmptyPreview);
        let bounds = assert_label_fits(&output, right, placeholder);
        assert!((bounds.center().x - right.center().x).abs() < 3.0);
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, Shape::Text(text) if text.galley.text() == placeholder
                && text.galley.rows.len() > 1 && !text.galley.elided
        )));
    }
}

#[test]
fn narrow_code_compacts_cleanly_and_reaches_icon_only_in_every_locale() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.ctx.enable_accesskit();
        work.app.persisted.language = language;
        work.app.persisted.tikz_split_ratio = 0.2;
        let output = stable_frame(&mut work.app, &work.ctx);
        let left = cards(&output, 0.2)[0];
        assert_controls(&work, ZoneKind::TikzHeader, left);
        assert_eq!(
            label_count(&output, header(left), work.app.tr(TextKey::TikzCode)),
            0
        );
        for (index, key, tooltip) in [
            (0, TextKey::TikzAddCwl, TextKey::TikzAddCwlTooltip),
            (1, TextKey::TikzTemplate, TextKey::TikzTemplateTooltip),
        ] {
            let button = work.control(ZoneKind::TikzHeader, index);
            let label = work.app.tr(key);
            // Vietnamese `Thêm CWL` + `Mẫu` fits Tier 1 at 20/80 on MIN_WINDOW_SIZE,
            // while longer locales (`en`, `ru`) drop to Tier 2 icon-only.
            if language == Language::Vi {
                assert_label_fits(&output, button, label);
            } else {
                assert_eq!(label_count(&output, button, label), 0);
                assert_eq!(button.size(), Vec2::splat(theme::BUTTON_HEIGHT));
            }
            assert_button_icon(&work, &output, ZoneKind::TikzHeader, index, key, tooltip);
            assert_hover(&mut work, button, tooltip);
        }

        // Narrower than full controls forces Tier 2 icon-only in every locale.
        let mut compact = work.ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(140.0);
            let tokens = work.app.theme_tokens(ui);
            work.app.draw_tikz_code_header(ui, tokens);
        });
        compact.textures_delta.clear();
        let compact_area =
            Rect::from_min_size(Pos2::ZERO, Vec2::new(140.0, theme::BUTTON_HEIGHT + 4.0));
        for key in [
            TextKey::TikzCode,
            TextKey::TikzAddCwl,
            TextKey::TikzTemplate,
        ] {
            assert_eq!(label_count(&compact, compact_area, work.app.tr(key)), 0);
        }
    }
}

#[test]
fn narrow_template_controls_fit_every_locale() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.app.persisted.language = language;
        work.app.persisted.tikz_split_ratio = 0.2;
        work.app.open_tikz_template_editor(&work.ctx);
        work.app
            .tikz
            .template_draft
            .as_mut()
            .unwrap()
            .push_str("\n% edited");
        let output = stable_frame(&mut work.app, &work.ctx);
        let area = header(cards(&output, 0.2)[0]);
        let mut edge = area.left();
        for (index, key) in [
            TextKey::TikzTemplateResetButton,
            TextKey::CommonCancel,
            TextKey::TikzTemplateSaveButton,
        ]
        .into_iter()
        .enumerate()
        {
            let rect = work.control(ZoneKind::TikzHeader, index);
            assert!(
                rect.left() > edge && area.contains_rect(rect),
                "{language:?} {rect:?} in {area:?}"
            );
            assert_label_fits(&output, rect, work.app.tr(key));
            edge = rect.right();
        }
    }
}

#[test]
fn stale_preview_keeps_title_and_paints_unclipped_ring_and_dot_with_localized_hover() {
    for &language in Language::ALL {
        let mut work = Workspace::new();
        work.app.persisted.language = language;
        work.preview();
        assert!(work.app.tikz.matching_preview().is_some());
        work.app.tikz.source.code.push_str(" % stale");
        for ratio in [0.5, 0.8] {
            work.app.persisted.tikz_split_ratio = ratio;
            work.frame(vec![Input::PointerGone]);
            let output = stable_frame(&mut work.app, &work.ctx);
            let right = cards(&output, ratio)[1];
            let [zoom, button] = assert_controls(&work, ZoneKind::TikzPreview, right);
            let title = work.app.tr(TextKey::TikzPreview);
            let stale = work.app.tr(TextKey::TikzPreviewStale);
            assert_eq!(label_count(&output, viewport(), stale), 0);
            if ratio == 0.5 {
                assert!(assert_label_fits(&output, header(right), title).right() < zoom.left());
                assert_label_fits(&output, button, title);
            } else {
                let before_zoom = Rect::from_min_max(right.min, zoom.left_bottom());
                assert_eq!(label_count(&output, before_zoom, title), 0);
            }
            let tokens = work.app.theme_tokens_for_mode(false);
            let center = button.right_top() + Vec2::new(-2.0, 2.0);
            let circles: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Circle(circle) if circle.center == center => {
                        assert!(clipped
                            .clip_rect
                            .contains_rect(circle.visual_bounding_rect()));
                        Some((circle.radius, circle.fill))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                circles,
                [(5.0, tokens.card_bg.to_opaque()), (3.5, tokens.accent)]
            );
            assert_hover(&mut work, button, TextKey::TikzPreviewStale);
            assert!(stale.contains("Ctrl+Enter"));
        }
    }
}
