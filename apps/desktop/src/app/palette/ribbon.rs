//! Three-row symbol and template palette with horizontal navigation.

use crate::app::{
    zone_nav::ZoneKind, App, MatrixDialog, PALETTE_BUTTON_SIZE, PALETTE_GAP, PALETTE_ROWS,
};
use crate::i18n::TextKey;
use crate::{
    palette,
    perf::{tooltip::attach_hover_ui, wheel::record_horizontal_wheel},
    theme, ui,
};
use eframe::egui::{self, Color32, Rect, Vec2};

/// Height of the custom matrix button.
pub(in crate::app) const MATRIX_CUSTOM_BUTTON_HEIGHT: f32 = PALETTE_BUTTON_SIZE.y;
/// Height of a matrix action button.
pub(in crate::app) const MATRIX_ACTION_BUTTON_HEIGHT: f32 = PALETTE_BUTTON_SIZE.y;
/// Width of the matrix tool block spanning two buttons and their gap.
pub(in crate::app) const MATRIX_TOOL_BLOCK_WIDTH: f32 =
    MATRIX_ACTION_BUTTON_WIDTH * 2.0 + PALETTE_GAP;

/// Distance between adjacent palette column origins.
const PALETTE_COLUMN_STRIDE: f32 = PALETTE_BUTTON_SIZE.x + PALETTE_GAP;
/// Extra space between palette subgroups.
const PALETTE_SUBGROUP_GAP: f32 = theme::SPACE_LG;
/// Width of one matrix action button.
const MATRIX_ACTION_BUTTON_WIDTH: f32 = 50.0;
/// Margin reserving space past horizontal overflow fade strips during keyboard auto-scroll.
const PALETTE_SCROLL_STRIP_MARGIN: f32 = 16.0;
/// Matrix tool actions as label, column flag, and insertion flag.
const MATRIX_ACTIONS: [(TextKey, bool, bool); 4] = [
    (TextKey::MatrixAddRow, false, true),
    (TextKey::MatrixRemoveRow, false, false),
    (TextKey::MatrixAddColumn, true, true),
    (TextKey::MatrixRemoveColumn, true, false),
];

impl App {
    /// Renders the fixed-height, three-row palette ribbon inside the top chrome panel.
    pub(in crate::app) fn draw_palette(&mut self, ui: &mut egui::Ui) {
        let layout = prepared_layout(&self.persisted.category);
        ui.add_enabled_ui(!self.source.draft_dirty, |ui| {
            self.draw_palette_grid(ui, &layout);
        });
    }

    fn draw_palette_grid(&mut self, ui: &mut egui::Ui, layout: &PaletteLayout) {
        let (_, viewport) = ui.allocate_space(ui.available_size());
        let mut grid_ui = ui.new_child(egui::UiBuilder::new().id_salt("tiles").max_rect(viewport));
        grid_ui.shrink_clip_rect(viewport);
        let style = grid_ui.style_mut();
        style.always_scroll_the_only_direction = true;
        style.spacing.scroll.kinetic.rubber_band = false;
        style.spacing.scroll.kinetic.decay_time = 0.0;
        style.spacing.scroll.fade.strength = 0.0;

        let item_rects = layout.item_rects();
        self.handle_palette_arrow_navigation(&grid_ui, layout, &item_rects);

        let salt = ("palette", &self.persisted.category);
        let scroll_id = grid_ui.make_persistent_id(egui::IdSalt::new(salt));
        let scroll_area = egui::ScrollArea::horizontal()
            .id_salt(salt)
            .max_height(viewport.height())
            .min_scrolled_width(0.0)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .scroll_source(egui::scroll_area::ScrollSource::MOUSE_WHEEL);
        let max_offset = (layout.grid_width - viewport.width()).max(0.0);
        let initial_offset = egui::scroll_area::State::load(ui.ctx(), scroll_id)
            .map_or(0.0, |state| state.clamped_offset().x.min(max_offset));
        let mut offset = if max_offset > 0.0 {
            let delta = palette_drag_delta(ui, viewport, scroll_id.with("drag"));
            (initial_offset - delta).clamp(0.0, max_offset)
        } else {
            0.0
        };
        if std::mem::take(&mut self.navigation.zone_nav.pending_palette_scroll)
            && !item_rects.is_empty()
        {
            let target_idx = self
                .navigation
                .zone_nav
                .pending_palette_focus
                .unwrap_or(0)
                .min(item_rects.len() - 1);
            offset = layout.horizontal_scroll_for_item(
                item_rects[target_idx],
                offset,
                viewport.width(),
                max_offset,
            );
        }
        let wheel_delta = if grid_ui.is_enabled() && grid_ui.rect_contains_pointer(viewport) {
            ui.input(|input| input.smooth_scroll_delta().x + input.smooth_scroll_delta().y)
        } else {
            0.0
        };
        let force_full_grid = self.navigation.zone_nav.pending_palette_focus.is_some();
        let pending_focus = self.navigation.zone_nav.pending_palette_focus.take();
        let tokens = self.theme_tokens(ui);
        let output = scroll_area
            .horizontal_scroll_offset(offset)
            .show(&mut grid_ui, |ui| {
                ui.set_min_size(Vec2::new(layout.grid_width, viewport.height()));
                ui.spacing_mut().button_padding = Vec2::splat(3.0);
                self.ensure_atlas_slice(ui.ctx(), &layout.sources, Vec2::new(40.0, 26.0));
                let icon_color = tokens.icon_tint(false, ui.is_enabled());
                let origin = ui.max_rect().min;
                // Keep the full widget tree for keyboard focus and accessibility.
                let range = if force_full_grid || needs_full_grid(ui) {
                    0..layout.tiles.len()
                } else {
                    layout.visible_columns(ui.clip_rect().translate(-origin.to_vec2()))
                };
                crate::perf::diagnostics::scroll_sample("palette-view", || serde_json::json!({
                    "tiles": range.len(), "offset": offset, "max": max_offset,
                    "rect": [viewport.left(), viewport.top(), viewport.right(), viewport.bottom()]
                }));
                ui.skip_ahead_auto_ids(range.start);
                for (offset_idx, placement) in layout.tiles[range.clone()].iter().enumerate() {
                    let tile_idx = range.start + offset_idx;
                    let &(_, label, source) = placement.item;
                    let rect = Rect::from_min_size(origin + placement.offset, PALETTE_BUTTON_SIZE);
                    let response = self.draw_palette_tile(ui, rect, label, source, icon_color);
                    if pending_focus == Some(tile_idx) {
                        response.request_focus();
                    }
                    ui::focus::paint_response_focus_ring(
                        ui,
                        &response,
                        theme::CONTROL_CORNER_RADIUS,
                        tokens,
                        false,
                    );
                    self.register_zone_control(ZoneKind::Palette, response.id, response.enabled());
                    if response.has_focus() || pending_focus == Some(tile_idx) {
                        self.record_palette_focus(tile_idx);
                    }
                    if response.clicked() {
                        self.record_palette_focus(tile_idx);
                        self.canvas_input.command_input = None;
                        self.canvas_input.latex_groups.clear();
                        self.canvas_input.expects_latex_group = false;
                        self.insert_template(source);
                        self.navigation.pending_focus_restore =
                            Some(self.navigation.active_editor_focus);
                    }
                }
                ui.skip_ahead_auto_ids(layout.tiles.len() - range.end);
                if let Some(matrix_tools) = &layout.matrix_tools {
                    self.draw_matrix_tools(
                        ui,
                        origin,
                        matrix_tools,
                        layout.tiles.len(),
                        pending_focus,
                        tokens,
                    );
                }
            });
        record_horizontal_wheel(
            &grid_ui,
            &self.persisted.category,
            viewport,
            output.state.clamped_offset().x.clamp(0.0, max_offset),
            max_offset,
            wheel_delta,
        );
        if max_offset > 0.0 {
            let fade_color = tokens.panel_bg;
            let arrow_color = tokens
                .icon_tint(false, ui.is_enabled())
                .gamma_multiply(0.75);
            let active_offset = output.state.clamped_offset().x.clamp(0.0, max_offset);
            ui::scroll::paint_horizontal_overflow_fades(
                &mut grid_ui,
                scroll_id,
                viewport,
                fade_color,
                arrow_color,
                active_offset,
                max_offset,
            );
        }
        if initial_offset != offset || output.state.clamped_offset().x != offset {
            ui.ctx().request_repaint();
        }
    }

    fn handle_palette_arrow_navigation(
        &mut self,
        ui: &egui::Ui,
        layout: &PaletteLayout,
        item_rects: &[Rect],
    ) {
        if !ui.is_enabled()
            || item_rects.is_empty()
            || self.navigation.zone_nav.overlay_open
            || self.is_zone_nav_blocked(ui.ctx())
        {
            return;
        }
        let focused = ui.memory(|mem| mem.focused());
        let cur_idx = self.navigation.zone_nav.pending_palette_focus.or_else(|| {
            let active = focused?;
            self.navigation
                .zone_nav
                .snapshot
                .zone(ZoneKind::Palette)
                .and_then(|entry| entry.control_ids.iter().position(|item| *item == active))
        });
        let Some(cur_idx) = cur_idx.filter(|idx| *idx < item_rects.len()) else {
            return;
        };

        let mut moved_key = None;
        for key in [
            egui::Key::ArrowRight,
            egui::Key::ArrowLeft,
            egui::Key::ArrowDown,
            egui::Key::ArrowUp,
        ] {
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key)) {
                moved_key = Some(key);
                break;
            }
        }
        ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
        if let Some(key) = moved_key {
            let next_idx = layout.neighbor_index(cur_idx, key).unwrap_or(cur_idx);
            self.mark_keyboard_focus_visible(ui.ctx());
            self.record_palette_focus(next_idx);
            self.navigation.zone_nav.pending_palette_focus = Some(next_idx);
            self.navigation.zone_nav.pending_palette_scroll = true;
        }
    }

    fn draw_matrix_tools(
        &mut self,
        ui: &mut egui::Ui,
        origin: egui::Pos2,
        matrix_tools: &MatrixToolsLayout,
        base_index: usize,
        pending_focus: Option<usize>,
        tokens: theme::ThemeTokens,
    ) {
        let custom_rect = matrix_tools.custom_rect.translate(origin.to_vec2());
        let custom_response = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(theme::SPACE_SM, 2.0);
                labeled_palette_button(
                    ui,
                    custom_rect,
                    egui::Button::new(self.tr(TextKey::MatrixCustom)),
                    self.tr(TextKey::MatrixTitle),
                )
            })
            .inner;
        let custom_response = custom_response.on_hover_text(self.tr(TextKey::MatrixTitle));
        if pending_focus == Some(base_index) {
            custom_response.request_focus();
        }
        ui::focus::paint_response_focus_ring(
            ui,
            &custom_response,
            theme::CONTROL_CORNER_RADIUS,
            tokens,
            false,
        );
        self.register_zone_control(
            ZoneKind::Palette,
            custom_response.id,
            custom_response.enabled(),
        );
        if custom_response.has_focus() || pending_focus == Some(base_index) {
            self.record_palette_focus(base_index);
        }
        if custom_response.clicked() {
            self.record_palette_focus(base_index);
            self.dismiss_command_input();
            self.matrix_dialog = Some(MatrixDialog::default());
            ui.memory_mut(|mem| {
                mem.surrender_focus(Self::editor_focus_id(self.navigation.active_editor_focus))
            });
        }

        ui.scope(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(theme::SPACE_XS, 2.0);
            for (action_idx, (action_rect, (key, column, grow))) in matrix_tools
                .action_rects
                .iter()
                .zip(MATRIX_ACTIONS)
                .enumerate()
            {
                let item_idx = base_index + 1 + action_idx;
                let rect = action_rect.translate(origin.to_vec2());
                let label = self.tr(key);
                let action_response =
                    labeled_palette_button(ui, rect, egui::Button::new(label), label);
                if pending_focus == Some(item_idx) {
                    action_response.request_focus();
                }
                ui::focus::paint_response_focus_ring(
                    ui,
                    &action_response,
                    theme::CONTROL_CORNER_RADIUS,
                    tokens,
                    false,
                );
                self.register_zone_control(
                    ZoneKind::Palette,
                    action_response.id,
                    action_response.enabled(),
                );
                if action_response.has_focus() || pending_focus == Some(item_idx) {
                    self.record_palette_focus(item_idx);
                }
                if action_response.clicked() {
                    self.record_palette_focus(item_idx);
                    let changed = if grow {
                        self.document.editor.grow_matrix(column)
                    } else {
                        self.document.editor.shrink_matrix(column)
                    };
                    if changed {
                        self.mark_canvas_changed();
                    } else {
                        self.status = TextKey::MatrixCaretRequired.into();
                    }
                    self.navigation.pending_focus_restore =
                        Some(self.navigation.active_editor_focus);
                }
            }
        });
    }

    fn draw_palette_tile(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        label: &str,
        source: &str,
        icon_color: Color32,
    ) -> egui::Response {
        let label = crate::i18n::palette_item_label(self.persisted.language, label);
        let button = self
            .palette
            .palette_atlas
            .as_ref()
            .and_then(|atlas| atlas.entries.get(source).map(|entry| (atlas, entry)))
            .map_or_else(
                || egui::Button::new(label).wrap_mode(egui::TextWrapMode::Truncate),
                |(atlas, entry)| {
                    egui::Button::new(ui::svg::SvgImage::new(
                        egui::Image::new((atlas.texture_id(entry), entry.display_size))
                            .uv(entry.uv)
                            .tint(icon_color),
                        entry.display_size,
                        atlas.pixel_size,
                    ))
                },
            );
        let response = labeled_palette_button(ui, rect, button, label);
        attach_hover_ui(response, |ui| {
            if let Some(chord) = self.shortcut_ui.shortcuts.binding_for(source) {
                ui.label(self.tr_fmt(
                    TextKey::ShortcutsWithChord,
                    &[("label", label), ("chord", &chord.to_string())],
                ));
            } else {
                ui.label(label);
            }
            ui.weak(palette::tooltip_source(source).as_ref());
        })
    }
}

/// Precomputed tile placements and matrix tool bounds for one palette category.
pub(super) struct PaletteLayout {
    /// Template sources in tile order, used to warm the icon atlas.
    pub(super) sources: Vec<&'static str>,
    tiles: Vec<PaletteTilePlacement>,
    matrix_tools: Option<MatrixToolsLayout>,
    grid_width: f32,
}

impl PaletteLayout {
    fn visible_columns(&self, clip: Rect) -> std::ops::Range<usize> {
        if !clip.is_positive() {
            return 0..0;
        }
        let left = clip.left() - PALETTE_COLUMN_STRIDE - PALETTE_BUTTON_SIZE.x;
        let right = clip.right() + PALETTE_COLUMN_STRIDE;
        let start = self.tiles.partition_point(|tile| tile.offset.x < left);
        let end = self.tiles.partition_point(|tile| tile.offset.x <= right);
        start..end.max(start)
    }

    fn item_rects(&self) -> Vec<Rect> {
        let extra = if self.matrix_tools.is_some() { 5 } else { 0 };
        let mut rects = Vec::with_capacity(self.tiles.len() + extra);
        for tile in &self.tiles {
            rects.push(Rect::from_min_size(
                tile.offset.to_pos2(),
                PALETTE_BUTTON_SIZE,
            ));
        }
        if let Some(tools) = &self.matrix_tools {
            rects.push(tools.custom_rect);
            rects.extend_from_slice(&tools.action_rects);
        }
        rects
    }

    fn neighbor_index(&self, current: usize, key: egui::Key) -> Option<usize> {
        let rects = self.item_rects();
        let cur = *rects.get(current)?;
        match key {
            egui::Key::ArrowRight => {
                let candidates: Vec<(usize, Rect)> = rects
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, rect)| rect.left() >= cur.right() - 1.0)
                    .collect();
                let min_left = candidates
                    .iter()
                    .map(|(_, rect)| rect.left())
                    .fold(f32::INFINITY, f32::min);
                candidates
                    .into_iter()
                    .filter(|(_, rect)| rect.left() <= min_left + 2.0)
                    .min_by(|(_, first), (_, second)| {
                        (first.center().y - cur.center().y)
                            .abs()
                            .total_cmp(&(second.center().y - cur.center().y).abs())
                            .then_with(|| first.left().total_cmp(&second.left()))
                    })
                    .map(|(idx, _)| idx)
            }
            egui::Key::ArrowLeft => {
                let candidates: Vec<(usize, Rect)> = rects
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, rect)| rect.right() <= cur.left() + 1.0)
                    .collect();
                let max_right = candidates
                    .iter()
                    .map(|(_, rect)| rect.right())
                    .fold(f32::NEG_INFINITY, f32::max);
                candidates
                    .into_iter()
                    .filter(|(_, rect)| rect.right() >= max_right - 2.0)
                    .min_by(|(_, first), (_, second)| {
                        (first.center().y - cur.center().y)
                            .abs()
                            .total_cmp(&(second.center().y - cur.center().y).abs())
                            .then_with(|| second.right().total_cmp(&first.right()))
                    })
                    .map(|(idx, _)| idx)
            }
            egui::Key::ArrowDown => {
                let candidates: Vec<(usize, Rect)> = rects
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, rect)| {
                        rect.top() >= cur.bottom() - 1.0
                            && rect.left() < cur.right() - 1.0
                            && rect.right() > cur.left() + 1.0
                    })
                    .collect();
                let min_top = candidates
                    .iter()
                    .map(|(_, rect)| rect.top())
                    .fold(f32::INFINITY, f32::min);
                candidates
                    .into_iter()
                    .filter(|(_, rect)| rect.top() <= min_top + 2.0)
                    .min_by(|(_, first), (_, second)| {
                        (first.center().x - cur.center().x)
                            .abs()
                            .total_cmp(&(second.center().x - cur.center().x).abs())
                            .then_with(|| first.left().total_cmp(&second.left()))
                    })
                    .map(|(idx, _)| idx)
            }
            egui::Key::ArrowUp => {
                let candidates: Vec<(usize, Rect)> = rects
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, rect)| {
                        rect.bottom() <= cur.top() + 1.0
                            && rect.left() < cur.right() - 1.0
                            && rect.right() > cur.left() + 1.0
                    })
                    .collect();
                let max_bottom = candidates
                    .iter()
                    .map(|(_, rect)| rect.bottom())
                    .fold(f32::NEG_INFINITY, f32::max);
                candidates
                    .into_iter()
                    .filter(|(_, rect)| rect.bottom() >= max_bottom - 2.0)
                    .min_by(|(_, first), (_, second)| {
                        (first.center().x - cur.center().x)
                            .abs()
                            .total_cmp(&(second.center().x - cur.center().x).abs())
                            .then_with(|| first.left().total_cmp(&second.left()))
                    })
                    .map(|(idx, _)| idx)
            }
            _ => None,
        }
    }

    fn horizontal_scroll_for_item(
        &self,
        item_rect: Rect,
        current_offset: f32,
        viewport_width: f32,
        max_offset: f32,
    ) -> f32 {
        if max_offset <= 0.0 || viewport_width <= 0.0 {
            return 0.0;
        }
        if item_rect.left() <= 0.5 {
            return 0.0;
        }
        if item_rect.right() >= self.grid_width - 0.5 {
            return max_offset;
        }
        let mut next = current_offset.clamp(0.0, max_offset);
        if item_rect.left() < next + PALETTE_SCROLL_STRIP_MARGIN {
            next = (item_rect.left() - PALETTE_SCROLL_STRIP_MARGIN).max(0.0);
        }
        if item_rect.right() > next + viewport_width - PALETTE_SCROLL_STRIP_MARGIN {
            next = (item_rect.right() + PALETTE_SCROLL_STRIP_MARGIN - viewport_width)
                .clamp(0.0, max_offset);
        }
        next.clamp(0.0, max_offset)
    }
}

/// Prepare each known category once. Unknown legacy groups stay uncached.
pub(super) fn prepared_layout(category: &str) -> std::sync::Arc<PaletteLayout> {
    use std::sync::{Arc, OnceLock};
    static LAYOUTS: [OnceLock<Arc<PaletteLayout>>; palette::UI_GROUPS.len()] =
        [const { OnceLock::new() }; palette::UI_GROUPS.len()];
    let build = || {
        Arc::new(build_palette_layout(
            &palette::subgroups_for_ui_group(category),
            palette::group_contains(category, "Matrices"),
        ))
    };
    match palette::UI_GROUPS
        .iter()
        .position(|group| group.id == category)
    {
        Some(index) => LAYOUTS[index].get_or_init(build).clone(),
        None => build(),
    }
}

#[derive(Clone, Copy, Default)]
struct PaletteDrag {
    anchor_x: f32,
    active: bool,
}

struct PaletteTilePlacement {
    item: &'static palette::PaletteItem,
    offset: Vec2,
}

struct MatrixToolsLayout {
    custom_rect: Rect,
    action_rects: [Rect; 4],
}

fn needs_full_grid(ui: &egui::Ui) -> bool {
    use crate::settings::StartupFocus;
    ui.ctx().has_accesskit_node(ui.unique_id())
        || ui.input(|input| input.pointer.any_down())
        || ui.memory(|memory| {
            memory.focused().is_some_and(|id| {
                id != App::editor_focus_id(StartupFocus::Canvas)
                    && id != App::editor_focus_id(StartupFocus::Latex)
            })
        })
}

fn build_palette_layout(
    subgroups: &[palette::PaletteSubgroup],
    has_matrix_tools: bool,
) -> PaletteLayout {
    crate::perf::diagnostics::count("palette-layout");
    let row_stride = PALETTE_BUTTON_SIZE.y + PALETTE_GAP;
    let total_items = subgroups.iter().map(palette::PaletteSubgroup::len).sum();
    let mut tiles = Vec::with_capacity(total_items);
    let mut cursor_x = 0.0;
    let mut has_placed_group = false;

    for subgroup in subgroups {
        if subgroup.is_empty() {
            continue;
        }
        if has_placed_group {
            cursor_x += PALETTE_SUBGROUP_GAP;
        }
        has_placed_group = true;
        let mut has_placed_run = false;
        for run in &subgroup.runs {
            if run.is_empty() {
                continue;
            }
            if has_placed_run {
                cursor_x += PALETTE_GAP;
            }
            has_placed_run = true;
            let run_columns = run.len().div_ceil(PALETTE_ROWS);
            for (item_index, &item) in run.iter().enumerate() {
                let column = (item_index / PALETTE_ROWS) as f32;
                let row = (item_index % PALETTE_ROWS) as f32;
                tiles.push(PaletteTilePlacement {
                    item,
                    offset: Vec2::new(cursor_x + column * PALETTE_COLUMN_STRIDE, row * row_stride),
                });
            }
            cursor_x += (run_columns - 1) as f32 * PALETTE_COLUMN_STRIDE + PALETTE_BUTTON_SIZE.x;
        }
    }

    let matrix_tools = if has_matrix_tools {
        if has_placed_group {
            cursor_x += PALETTE_SUBGROUP_GAP;
        }
        let custom_rect = Rect::from_min_size(
            egui::Pos2::new(cursor_x, 0.0),
            Vec2::new(MATRIX_TOOL_BLOCK_WIDTH, MATRIX_CUSTOM_BUTTON_HEIGHT),
        );
        let row2_y = MATRIX_CUSTOM_BUTTON_HEIGHT + PALETTE_GAP;
        let row3_y = row2_y + MATRIX_ACTION_BUTTON_HEIGHT + PALETTE_GAP;
        let col2_x = cursor_x + MATRIX_ACTION_BUTTON_WIDTH + PALETTE_GAP;
        let action_size = Vec2::new(MATRIX_ACTION_BUTTON_WIDTH, MATRIX_ACTION_BUTTON_HEIGHT);
        let action_rects = [
            Rect::from_min_size(egui::Pos2::new(cursor_x, row2_y), action_size),
            Rect::from_min_size(egui::Pos2::new(col2_x, row2_y), action_size),
            Rect::from_min_size(egui::Pos2::new(cursor_x, row3_y), action_size),
            Rect::from_min_size(egui::Pos2::new(col2_x, row3_y), action_size),
        ];
        cursor_x += MATRIX_TOOL_BLOCK_WIDTH;
        Some(MatrixToolsLayout {
            custom_rect,
            action_rects,
        })
    } else {
        None
    };

    PaletteLayout {
        sources: tiles.iter().map(|tile| tile.item.2).collect(),
        tiles,
        matrix_tools,
        grid_width: cursor_x,
    }
}

fn labeled_palette_button(
    ui: &mut egui::Ui,
    rect: Rect,
    button: egui::Button<'_>,
    label: &str,
) -> egui::Response {
    let response = ui.put(rect, button);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    response
}

fn palette_drag_delta(ui: &egui::Ui, viewport: Rect, id: egui::Id) -> f32 {
    // Register the drag target before the tiles so the buttons still receive clicks.
    let drag = ui.interact(viewport, id, egui::Sense::DRAG);
    let primary = egui::PointerButton::Primary;
    let pending = ui.data_mut(|data| data.remove_temp::<PaletteDrag>(id));
    let dragging = drag.dragged_by(primary);
    if !ui.is_enabled() || !(dragging || drag.drag_stopped_by(primary)) {
        return 0.0;
    }
    let Some(position) = ui.input(|input| input.pointer.interact_pos()) else {
        return 0.0;
    };
    let mut gesture = if drag.drag_started_by(primary) {
        let Some(origin) = ui.input(|input| input.pointer.press_origin()) else {
            return 0.0;
        };
        PaletteDrag {
            anchor_x: origin.x,
            active: false,
        }
    } else if let Some(pending) = pending {
        pending
    } else {
        return 0.0;
    };
    let delta = position.x - gesture.anchor_x;
    let threshold = ui
        .ctx()
        .options(|options| options.input_options.max_click_dist);
    gesture.active |= delta.abs() > threshold;
    if gesture.active {
        gesture.anchor_x = position.x;
    }
    if dragging {
        ui.data_mut(|data| data.insert_temp(id, gesture));
        if gesture.active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }
    if gesture.active {
        delta
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_layout_preserves_every_group_and_visible_column() {
        for group in palette::UI_GROUPS {
            let layout = prepared_layout(group.id);
            assert!(std::sync::Arc::ptr_eq(&layout, &prepared_layout(group.id)));
            let items = palette::items_for_ui_group(group.id);
            assert!(layout
                .sources
                .iter()
                .copied()
                .eq(items.iter().map(|item| item.2)));
            for left in (0..layout.grid_width as usize).step_by(29) {
                let clip =
                    Rect::from_min_size(egui::pos2(left as f32, 0.0), Vec2::new(110.0, 104.0));
                let range = layout.visible_columns(clip);
                assert!(range.len() <= 6 * PALETTE_ROWS);
                for (index, tile) in layout.tiles.iter().enumerate() {
                    let rect = Rect::from_min_size(tile.offset.to_pos2(), PALETTE_BUTTON_SIZE);
                    assert!(!clip.intersects(rect) || range.contains(&index));
                }
            }
        }
    }

    #[test]
    fn visible_columns_handles_empty_and_inverted_clips_without_panicking() {
        let layout = prepared_layout(palette::UI_GROUPS[0].id);
        let inverted = Rect::from_min_max(egui::pos2(100.0, 100.0), egui::pos2(10.0, 10.0));
        let zero_sized = Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::ZERO);

        for clip in [Rect::NOTHING, inverted, zero_sized] {
            let range = layout.visible_columns(clip);
            assert_eq!(range, 0..0);
            assert!(layout.tiles[range].is_empty());
        }
    }

    #[test]
    fn accessibility_retains_offscreen_tiles() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx.run_ui(Default::default(), |ui| {
            ui.scope(|ui| assert!(needs_full_grid(ui)));
        })
        .textures_delta
        .clear();
    }
}
