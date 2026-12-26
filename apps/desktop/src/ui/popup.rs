//! Foreground popup placement. Callers select anchors and own dismissal and focus.

use eframe::egui::{self, emath::GuiRounding as _};

/// Gap between a caret rectangle and an anchored popup.
pub(crate) const CARET_GAP: f32 = 6.0;
/// Viewport inset margin for caret-anchored popups.
pub(crate) const VIEWPORT_MARGIN: f32 = 8.0;
/// Fixed inner width for LaTeX suggestion popups, clamped to narrow viewports.
pub(crate) const LATEX_POPUP_WIDTH: f32 = 400.0;
/// Maximum number of suggestion rows visible without scrolling in LaTeX completion popups.
pub(crate) const LATEX_POPUP_MAX_VISIBLE_ROWS: usize = 5;
/// Canvas caret height threshold above which popups anchor to the right midpoint instead of below/above.
pub(crate) const TALL_CARET_HEIGHT_THRESHOLD: f32 = 44.0;

/// Constrains a popup to the viewport while keeping its feature-specific pivot.
pub(crate) fn anchored_area(id: egui::Id, anchor: egui::Pos2, pivot: egui::Align2) -> egui::Area {
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(anchor)
        .constrain(true)
}

/// Resolves `(anchor, pivot)` to a pixel-rounded `LEFT_TOP` position using the frame's exact outer size.
pub(crate) fn exact_top_left_for_anchor(
    anchor: egui::Pos2,
    pivot: egui::Align2,
    bounds: egui::Rect,
    outer_width: f32,
    exact_outer_height: f32,
    ppp: f32,
) -> egui::Pos2 {
    let left = match pivot.x() {
        egui::Align::Max => (anchor.x - outer_width).clamp(
            bounds.left(),
            (bounds.right() - outer_width).max(bounds.left()),
        ),
        egui::Align::Center => (anchor.x - outer_width * 0.5).clamp(
            bounds.left(),
            (bounds.right() - outer_width).max(bounds.left()),
        ),
        egui::Align::Min => anchor.x,
    };
    let top = match pivot.y() {
        egui::Align::Max => (anchor.y - exact_outer_height).clamp(
            bounds.top(),
            (bounds.bottom() - exact_outer_height).max(bounds.top()),
        ),
        egui::Align::Center => (anchor.y - exact_outer_height * 0.5).clamp(
            bounds.top(),
            (bounds.bottom() - exact_outer_height).max(bounds.top()),
        ),
        egui::Align::Min => anchor.y,
    };
    egui::pos2(left, top).round_to_pixels(ppp)
}

/// Builds a foreground `LEFT_TOP` area pre-seeded with `exact_outer_size` to avoid sizing-pass jitters.
pub(crate) fn exact_size_area(
    ctx: &egui::Context,
    id: egui::Id,
    top_left: egui::Pos2,
    exact_outer_size: egui::Vec2,
) -> egui::Area {
    let layer_id = egui::LayerId::new(egui::Order::Foreground, id);
    let existing = egui::AreaState::load(ctx, id);
    let seeded_state = match existing {
        Some(mut state) => {
            let size_changed = state
                .size
                .is_none_or(|prev| (prev - exact_outer_size).abs().max_elem() > 0.5);
            if size_changed {
                state.size = Some(exact_outer_size);
                Some(state)
            } else {
                None
            }
        }
        None => Some(egui::AreaState {
            pivot_pos: Some(top_left),
            pivot: egui::Align2::LEFT_TOP,
            size: Some(exact_outer_size),
            interactable: true,
            last_became_visible_at: None,
        }),
    };
    if let Some(state) = seeded_state {
        ctx.memory_mut(|mem| mem.areas_mut().set_state(layer_id, state));
    }
    anchored_area(id, top_left, egui::Align2::LEFT_TOP).constrain(false)
}

/// Returns the viewport bounds inset by the standard popup margin.
pub(crate) fn caret_popup_bounds(ui: &egui::Ui) -> egui::Rect {
    ui.input(|input| input.viewport_rect())
        .shrink(VIEWPORT_MARGIN)
}

/// Returns the fixed LaTeX suggestion popup inner width, clamped to fit narrow viewports.
pub(crate) fn latex_popup_width(bounds: egui::Rect, margin: egui::Vec2) -> f32 {
    LATEX_POPUP_WIDTH.min((bounds.width() - margin.x).max(160.0))
}

/// Returns the exact scroll viewport height for [`LATEX_POPUP_MAX_VISIBLE_ROWS`] suggestion rows.
pub(crate) fn latex_popup_list_max_height(row_height: f32, item_spacing_y: f32) -> f32 {
    let rows = LATEX_POPUP_MAX_VISIBLE_ROWS as f32;
    rows * row_height + (rows - 1.0) * item_spacing_y
}

/// Returns the single-line suggestion row width, reserving the scrollbar gutter when scrollable.
pub(crate) fn latex_popup_row_width(width: f32, scrollable: bool) -> f32 {
    let gutter = if scrollable {
        crate::theme::EDITOR_SCROLLBAR_WIDTH + crate::theme::CONTENT_SCROLLBAR_GAP
    } else {
        0.0
    };
    (width - gutter).max(1.0)
}

/// Renders one fixed-width, single-line ellipsis-truncated LaTeX suggestion row button.
pub(crate) fn latex_suggestion_row(
    ui: &mut egui::Ui,
    tokens: crate::theme::ThemeTokens,
    is_selected: bool,
    row_width: f32,
    row_height: f32,
    command_name: &str,
    label: &str,
) -> egui::Response {
    let item_text = format_single_line_suggestion(command_name, label);
    let button = egui::Button::selectable(is_selected, item_text)
        .corner_radius(crate::theme::COMPACT_CORNER_RADIUS)
        .truncate()
        .min_size(egui::Vec2::new(row_width, row_height));
    if is_selected {
        crate::ui::controls::with_selectable_style(ui, tokens, true, |ui| ui.add(button))
    } else {
        ui.add(button)
    }
}

/// Clips `caret` to `viewport`, clamping to the nearest viewport edge when scrolled outside.
pub(crate) fn clip_caret_to_viewport(caret: egui::Rect, viewport: egui::Rect) -> egui::Rect {
    if viewport.min.x > viewport.max.x || viewport.min.y > viewport.max.y {
        return caret;
    }
    if caret.intersects(viewport) {
        caret.intersect(viewport)
    } else {
        egui::Rect::from_min_max(
            caret.min.clamp(viewport.min, viewport.max),
            caret.max.clamp(viewport.min, viewport.max),
        )
    }
}

/// Computes the window-space active row caret bounds for `output`, clipped to `viewport`.
pub(crate) fn text_edit_caret_rect(
    output: &egui::text_edit::TextEditOutput,
    cursor: egui::text::CCursor,
    viewport: egui::Rect,
) -> egui::Rect {
    let layout_cursor = output.galley.layout_from_cursor(cursor);
    let mut caret = output.galley.pos_from_layout_cursor(&layout_cursor);
    if let Some(row) = output
        .galley
        .rows
        .get(layout_cursor.row)
        .or_else(|| output.galley.rows.last())
    {
        let row_rect = row.rect();
        caret.min.y = caret.min.y.min(row_rect.top());
        caret.max.y = caret.max.y.max(row_rect.bottom());
        if !row.visuals.mesh_bounds.is_negative() {
            let mesh_rect = row.visuals.mesh_bounds.translate(row.pos.to_vec2());
            caret.min.y = caret.min.y.min(mesh_rect.top());
            caret.max.y = caret.max.y.max(mesh_rect.bottom());
        }
        for glyph in &row.glyphs {
            let glyph_rect = glyph.logical_rect().translate(row.pos.to_vec2());
            caret.min.y = caret.min.y.min(glyph_rect.top());
            caret.max.y = caret.max.y.max(glyph_rect.bottom());
        }
    }
    clip_caret_to_viewport(caret.translate(output.galley_pos.to_vec2()), viewport)
}

/// Positions an edge-pivoted popup above or below `caret` using `max_inner_height`.
pub(crate) fn caret_popup_position(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
) -> (egui::Pos2, egui::Align2) {
    let metrics = PopupViewportMetrics::from_ui(ui, max_inner_height);
    let left = metrics.clamp_left(caret.left(), width);
    let below = metrics.bounds.bottom() - caret.bottom() - CARET_GAP;
    let above = caret.top() - metrics.bounds.top() - CARET_GAP;
    let (position, pivot) = if below >= metrics.max_height || below >= above {
        (
            egui::pos2(left, caret.bottom() + CARET_GAP),
            egui::Align2::LEFT_TOP,
        )
    } else {
        (
            egui::pos2(left, caret.top() - CARET_GAP),
            egui::Align2::LEFT_BOTTOM,
        )
    };
    (position.round_to_pixels(metrics.ppp), pivot)
}

/// Positions a `LEFT_TOP` popup below or above `caret` using `max_inner_height`.
pub(crate) fn caret_popup_top_left(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
) -> (egui::Pos2, egui::Align2) {
    let metrics = PopupViewportMetrics::from_ui(ui, max_inner_height);
    let left = metrics.clamp_left(caret.left(), width);
    let below = metrics.bounds.bottom() - caret.bottom() - CARET_GAP;
    let above = caret.top() - metrics.bounds.top() - CARET_GAP;
    let max_top = (metrics.bounds.bottom() - metrics.max_height).max(metrics.bounds.top());
    let desired_top = if below >= metrics.max_height || below >= above {
        caret.bottom() + CARET_GAP
    } else {
        caret.top() - CARET_GAP - metrics.max_height
    };
    let top = desired_top.clamp(metrics.bounds.top(), max_top);
    (
        egui::pos2(left, top).round_to_pixels(metrics.ppp),
        egui::Align2::LEFT_TOP,
    )
}

/// Positions the Equation canvas `\command` popup using height-adaptive placement:
/// below/above at `caret.left()` for normal carets, or beside `caret.right()` at `caret.center().y` when tall.
pub(crate) fn caret_canvas_command_position(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
    control_center_offset_from_top: f32,
) -> (egui::Pos2, egui::Align2) {
    if caret.height() > TALL_CARET_HEIGHT_THRESHOLD {
        caret_popup_aligned_top_left(
            ui,
            caret,
            width,
            max_inner_height,
            control_center_offset_from_top,
        )
    } else {
        caret_popup_top_left(ui, caret, width, max_inner_height)
    }
}

/// Positions an Equation canvas pinned-formulas popup using height-adaptive placement:
/// below/above at `caret.left()` for normal carets, or beside `caret.right()` at `caret.center().y` when tall.
pub(crate) fn caret_canvas_pin_position(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
) -> (egui::Pos2, egui::Align2) {
    if caret.height() > TALL_CARET_HEIGHT_THRESHOLD {
        caret_mid_popup_position(ui, caret, width, max_inner_height)
    } else {
        caret_popup_position(ui, caret, width, max_inner_height)
    }
}

/// Positions a `LEFT_TOP` popup to the right of `caret`, centering an inner control on `caret.center().y`.
pub(crate) fn caret_popup_aligned_top_left(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
    control_center_offset_from_top: f32,
) -> (egui::Pos2, egui::Align2) {
    let metrics = PopupViewportMetrics::from_ui(ui, max_inner_height);
    let left = metrics.clamp_left(caret.right() + CARET_GAP, width);
    let desired_top = caret.center().y - control_center_offset_from_top;
    let top = desired_top.clamp(
        metrics.bounds.top(),
        (metrics.bounds.bottom() - metrics.max_height).max(metrics.bounds.top()),
    );
    (
        egui::pos2(left, top).round_to_pixels(metrics.ppp),
        egui::Align2::LEFT_TOP,
    )
}

/// Positions a caret-midpoint-anchored popup to the right of `caret`, preferring below when `max_inner_height` fits.
pub(crate) fn caret_mid_popup_position(
    ui: &egui::Ui,
    caret: egui::Rect,
    width: f32,
    max_inner_height: f32,
) -> (egui::Pos2, egui::Align2) {
    let metrics = PopupViewportMetrics::from_ui(ui, max_inner_height);
    let left = metrics.clamp_left(caret.right() + CARET_GAP, width);
    let anchor_y = caret.center().y;
    let below = metrics.bounds.bottom() - anchor_y;
    let above = anchor_y - metrics.bounds.top();
    let (position, pivot) = if below >= metrics.max_height || below >= above {
        (
            egui::pos2(
                left,
                anchor_y.clamp(
                    metrics.bounds.top(),
                    (metrics.bounds.bottom() - metrics.max_height).max(metrics.bounds.top()),
                ),
            ),
            egui::Align2::LEFT_TOP,
        )
    } else {
        (
            egui::pos2(
                left,
                anchor_y.clamp(
                    (metrics.bounds.top() + metrics.max_height).min(metrics.bounds.bottom()),
                    metrics.bounds.bottom(),
                ),
            ),
            egui::Align2::LEFT_BOTTOM,
        )
    };
    (position.round_to_pixels(metrics.ppp), pivot)
}

/// Re-clamps a locked popup anchor to `bounds` while preserving `pivot` direction.
pub(crate) fn clamp_locked_placement(
    anchor: egui::Pos2,
    pivot: egui::Align2,
    bounds: egui::Rect,
    width: f32,
    max_height: f32,
    margin: egui::Vec2,
    ppp: f32,
) -> egui::Pos2 {
    let outer_width = width + margin.x;
    let clamped_x = clamp_axis(
        anchor.x,
        pivot.x(),
        bounds.left(),
        bounds.right(),
        outer_width,
    );
    let clamped_y = clamp_axis(
        anchor.y,
        pivot.y(),
        bounds.top(),
        bounds.bottom(),
        max_height,
    );
    egui::pos2(clamped_x, clamped_y).round_to_pixels(ppp)
}

struct PopupViewportMetrics {
    bounds: egui::Rect,
    margin: egui::Vec2,
    ppp: f32,
    max_height: f32,
}

impl PopupViewportMetrics {
    fn from_ui(ui: &egui::Ui, max_inner_height: f32) -> Self {
        let bounds = caret_popup_bounds(ui);
        let margin = egui::Frame::popup(ui.style()).total_margin().sum();
        let ppp = ui.ctx().pixels_per_point();
        Self {
            bounds,
            margin,
            ppp,
            max_height: max_inner_height + margin.y,
        }
    }

    fn clamp_left(&self, desired_x: f32, width: f32) -> f32 {
        desired_x.clamp(
            self.bounds.left(),
            (self.bounds.right() - width - self.margin.x).max(self.bounds.left()),
        )
    }
}

fn format_single_line_suggestion(command_name: &str, label: &str) -> String {
    let raw = format!("\\{command_name}   {label}");
    if raw.contains(['\r', '\n']) {
        raw.chars()
            .map(|ch| if matches!(ch, '\r' | '\n') { ' ' } else { ch })
            .collect()
    } else {
        raw
    }
}

fn clamp_axis(coord: f32, align: egui::Align, min: f32, max: f32, extent: f32) -> f32 {
    match align {
        egui::Align::Min => coord.clamp(min, (max - extent).max(min)),
        egui::Align::Max => coord.clamp((min + extent).min(max), max),
        egui::Align::Center => {
            let half = extent * 0.5;
            let center = (min + max) * 0.5;
            coord.clamp((min + half).min(center), (max - half).max(center))
        }
    }
}
