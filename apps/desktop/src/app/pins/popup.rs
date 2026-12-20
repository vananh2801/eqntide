//! Adaptive formula previews and command-style picker rows.

use super::{previews::Preview, App};
use crate::{theme, ui as chrome};
use eframe::egui::{self, emath::GuiRounding as _, Align2, Rect, Vec2};

/// Maximum list viewport height, shared with caret-side placement calculations.
pub(super) const PICKER_LIST_HEIGHT: f32 = 220.0;

const PICKER_HINT: &str = "↑↓ select · Enter insert · Esc cancel · Ctrl+M move · Delete unpin";
const REPLACE_TITLE: &str = "All 10 slots are full. Select a formula to replace.";
const REPLACE_HINT: &str = "↑↓ select · Enter replace · Esc cancel";

const NUMBER_WIDTH: f32 = 28.0;
const PREVIEW_PADDING: f32 = 4.0;
const ACTION_BUTTON_GAP: f32 = 2.0;
const ACTION_RIGHT_PADDING: f32 = 4.0;
const ACTIONS_WIDTH: f32 =
    theme::COMPACT_BUTTON_HEIGHT * 2.0 + ACTION_BUTTON_GAP + ACTION_RIGHT_PADDING;
const ACTION_GAP: f32 = 6.0;
const ROW_OVERHEAD: f32 = NUMBER_WIDTH + PREVIEW_PADDING * 2.0 + ACTIONS_WIDTH + ACTION_GAP;
const POPUP_OVERHEAD: f32 =
    ROW_OVERHEAD + theme::EDITOR_SCROLLBAR_WIDTH + theme::CONTENT_SCROLLBAR_GAP + 2.0;
const DRAG_SCROLL_EDGE: f32 = 28.0;
const DRAG_SCROLL_SPEED: f32 = 320.0;

impl App {
    /// Renders the picker beside its invoking caret or above the footer pin.
    pub(in crate::app) fn draw_pin_popup(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let replacing = self.pins.pending.is_some();
        let hint = if replacing { REPLACE_HINT } else { PICKER_HINT };
        let available = (ui.ctx().input(|input| input.viewport_rect().width()) - 32.0).max(240.0);
        let scale = ui.ctx().pixels_per_point();
        let preview_limit = available - POPUP_OVERHEAD;
        self.prepare_pin_previews(ui.ctx(), preview_limit, scale);
        let preview_width = self
            .pins
            .store
            .slots
            .iter()
            .flatten()
            .filter_map(|math| {
                self.pins
                    .previews
                    .get(&preview_cache_key(math, scale, self.symbol_notation))
            })
            .map(|preview| preview.texture.size_vec2().x / scale)
            .fold(0.0, f32::max);
        let hint_font = egui::TextStyle::Body.resolve(ui.style());
        let hint_width = ui
            .fonts_mut(|fonts| {
                let hint_width = fonts
                    .layout_no_wrap(hint.into(), hint_font.clone(), egui::Color32::PLACEHOLDER)
                    .size()
                    .x;
                if replacing {
                    hint_width.max(
                        fonts
                            .layout_no_wrap(
                                REPLACE_TITLE.into(),
                                hint_font,
                                egui::Color32::PLACEHOLDER,
                            )
                            .size()
                            .x,
                    )
                } else {
                    hint_width
                }
            })
            .ceil();
        let width = (preview_width + POPUP_OVERHEAD)
            .max(320.0)
            .max(hint_width)
            .min(available);
        let (anchor, pivot) = self.pin_popup_position(ui, width);
        let output = egui::Area::new(egui::Id::unique("pinned-formulas-picker"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(anchor)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    if replacing {
                        ui.label(REPLACE_TITLE);
                    }
                    let mut destination = None;
                    chrome::scroll::show_styled_scroll_area(
                        ui,
                        tokens,
                        egui::ScrollArea::vertical()
                            .id_salt("pinned-formula-suggestions")
                            .max_height(PICKER_LIST_HEIGHT)
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .auto_shrink([false, true]),
                        |ui| {
                            #[cfg(test)]
                            {
                                self.pins.scroll_viewport = Some(ui.clip_rect());
                            }
                            let row_width =
                                ((width - (POPUP_OVERHEAD - ROW_OVERHEAD)) * scale).floor() / scale;
                            for index in 0..10 {
                                let row = self.draw_pin_row(ui, index, scale, row_width);
                                if self.pins.selected == index && self.pins.needs_scroll {
                                    ui.scroll_to_rect(row, None);
                                }
                                if self.pins.dragging.is_some()
                                    && row.intersect(ui.clip_rect()).contains(
                                        ui.input(|input| input.pointer.hover_pos())
                                            .unwrap_or_default(),
                                    )
                                {
                                    destination = Some(index);
                                    self.pins.selected = index;
                                    ui.painter().rect_stroke(
                                        row,
                                        theme::CONTROL_CORNER_RADIUS,
                                        ui.visuals().selection.stroke,
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                            self.scroll_pin_drag(ui);
                        },
                    );
                    self.pins.needs_scroll = false;
                    if self.pins.moving.is_some() && !replacing {
                        ui.weak("↑↓ destination · Enter confirm · Esc cancel");
                    } else {
                        ui.weak(hint);
                    }
                    self.draw_pin_drag(ui, destination, scale);
                });
            });
        if !self.has_pin_removal_confirmation()
            && self.pins.opening_frame != Some(ui.ctx().cumulative_frame_nr())
            && output.response.clicked_elsewhere()
            && self.pins.dragging.is_none()
            && !ui
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|position| {
                    self.pins
                        .toolbar
                        .is_some_and(|rect| rect.contains(position))
                })
        {
            let target = self.pin_focus_target();
            self.dismiss_pin_navigation();
            self.pins.dismissed_frame = Some(ui.ctx().cumulative_frame_nr());
            self.dismiss_command_input();
            self.pending_focus_restore = Some(target);
        }
        #[cfg(test)]
        {
            self.pins.popup = Some(output.response.rect);
        }
        #[cfg(not(test))]
        let _ = output;
    }

    fn scroll_pin_drag(&self, ui: &egui::Ui) {
        if self.pins.dragging.is_none() || !ui.input(|input| input.pointer.primary_down()) {
            return;
        }
        let Some(position) = ui.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        if !ui.input(|input| input.focused && input.viewport_rect().contains(position)) {
            return;
        }
        let viewport = ui.clip_rect();
        let edge = DRAG_SCROLL_EDGE.min(viewport.height() * 0.5);
        let direction =
            if position.y < viewport.top() + edge && ui.min_rect().top() < viewport.top() {
                -((viewport.top() + edge - position.y) / edge).min(1.0)
            } else if position.y > viewport.bottom() - edge
                && ui.min_rect().bottom() > viewport.bottom()
            {
                ((position.y - viewport.bottom() + edge) / edge).min(1.0)
            } else {
                return;
            };
        let elapsed = ui.input(|input| input.stable_dt.min(0.05));
        ui.scroll_with_delta_animation(
            Vec2::new(0.0, -direction * DRAG_SCROLL_SPEED * elapsed),
            egui::style::ScrollAnimation::none(),
        );
        ui.ctx().request_repaint();
    }

    fn prepare_pin_previews(&mut self, context: &egui::Context, width: f32, scale: f32) {
        if self.pins.preview_width != width {
            self.pins.previews.clear();
            self.pins.preview_width = width;
        }
        for math in self.pins.store.slots.iter().flatten() {
            let key = preview_cache_key(math, scale, self.symbol_notation);
            if self.pins.previews.contains_key(&key) {
                continue;
            }
            if let Some(preview) =
                Preview::render(context, math, width, scale, self.symbol_notation)
            {
                self.pins.previews.insert(key, preview);
            }
        }
    }

    fn draw_pin_row(&mut self, ui: &mut egui::Ui, index: usize, scale: f32, width: f32) -> Rect {
        let tokens = self.theme_tokens(ui);
        let can_manage = ui.is_enabled() && self.pins.pending.is_none();
        let math = self.pins.store.slots[index].clone();
        let cached_preview = math
            .as_ref()
            .and_then(|math| {
                self.pins
                    .previews
                    .get(&preview_cache_key(math, scale, self.symbol_notation))
            })
            .cloned();
        let compact_height =
            ui.text_style_height(&egui::TextStyle::Button) + ui.spacing().button_padding.y * 2.0;
        let height = cached_preview
            .as_ref()
            .map_or(compact_height, |cached_preview| {
                (cached_preview.texture.size_vec2().y / scale + 8.0).max(compact_height)
            });
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("pinned-row", index))
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let ui = &mut row_ui;
        let selected = self.pins.selected == index;
        let preview = Rect::from_min_max(
            egui::pos2(rect.left() + NUMBER_WIDTH, rect.top()),
            egui::pos2(
                if math.is_some() {
                    rect.right() - ACTIONS_WIDTH - ACTION_GAP
                } else {
                    rect.right()
                },
                rect.bottom(),
            ),
        );
        let response = chrome::widgets::with_selectable_style(ui, tokens, selected, |ui| {
            ui.put(
                preview,
                egui::Button::selectable(selected, "").corner_radius(theme::CONTROL_CORNER_RADIUS),
            )
        });
        let color = tokens.text_muted;
        let number_left = rect.left() - egui::Frame::popup(ui.style()).total_margin().left;
        ui.painter().text(
            egui::pos2((number_left + preview.left()) * 0.5, rect.center().y),
            Align2::CENTER_CENTER,
            format!("{}", (index + 1) % 10),
            egui::FontId::proportional(13.0),
            color,
        );
        let content = egui::pos2(preview.left() + PREVIEW_PADDING, rect.center().y);
        if let Some(cached_preview) = cached_preview {
            let image = Rect::from_min_size(
                egui::pos2(
                    content.x,
                    content.y - cached_preview.texture.size_vec2().y / scale / 2.0,
                )
                .round_to_pixels(scale),
                cached_preview.texture.size_vec2() / scale,
            );
            cached_preview.paint(
                ui.painter(),
                image,
                if selected {
                    tokens.selected_fg
                } else {
                    ui.visuals().text_color()
                },
                self.active_canvas_palette(ui.visuals().dark_mode),
            );
        } else if math.is_none() {
            ui.painter().text(
                content,
                Align2::LEFT_CENTER,
                "Empty",
                egui::FontId::proportional(13.0),
                if selected { tokens.selected_fg } else { color },
            );
        }
        if response.clicked() {
            self.activate_pin(index);
            if !self.pins.open {
                ui.ctx().request_repaint();
            }
        }
        if math.is_some() {
            let trash_rect = Rect::from_center_size(
                egui::pos2(
                    rect.right()
                        - ACTION_RIGHT_PADDING
                        - theme::COMPACT_BUTTON_HEIGHT * 1.5
                        - ACTION_BUTTON_GAP,
                    rect.center().y,
                ),
                Vec2::splat(theme::COMPACT_BUTTON_HEIGHT),
            );
            let handle_rect = Rect::from_center_size(
                egui::pos2(
                    rect.right() - ACTION_RIGHT_PADDING - theme::COMPACT_BUTTON_HEIGHT * 0.5,
                    rect.center().y,
                ),
                Vec2::splat(theme::COMPACT_BUTTON_HEIGHT),
            );
            let trash_tint = if !can_manage {
                tokens.text_disabled
            } else if ui.rect_contains_pointer(trash_rect) {
                tokens.error_fg
            } else {
                tokens.text_primary.gamma_multiply(0.8)
            };
            let image =
                self.ui_icons
                    .image(ui.ctx(), "trash", chrome::icons::UI_ICON_SIZE, trash_tint);
            ui.spacing_mut().button_padding = Vec2::splat(2.0);
            let trash = ui
                .add_enabled_ui(can_manage, |ui| {
                    ui.put(
                        trash_rect,
                        egui::Button::new(image).frame_when_inactive(false),
                    )
                })
                .inner
                .on_hover_text("Unpin");
            if can_manage && trash.clicked() {
                self.remove_pin(index);
            }
            let handle_tint = if !can_manage {
                tokens.text_disabled
            } else if ui.rect_contains_pointer(handle_rect) || self.pins.dragging == Some(index) {
                tokens.text_primary
            } else {
                tokens.text_primary.gamma_multiply(0.8)
            };
            let image = self.ui_icons.image(
                ui.ctx(),
                "grip-vertical",
                chrome::icons::UI_ICON_SIZE,
                handle_tint,
            );
            let handle = ui
                .add_enabled_ui(can_manage, |ui| {
                    ui.put(
                        handle_rect,
                        egui::Button::new(image)
                            .frame_when_inactive(false)
                            .sense(egui::Sense::drag()),
                    )
                })
                .inner;
            let handle = if can_manage {
                handle
                    .on_hover_cursor(egui::CursorIcon::Grab)
                    .on_hover_text("Drag to reorder")
            } else {
                handle
            };
            if can_manage && handle.drag_started() {
                self.pins.dragging = Some(index);
            }
            #[cfg(test)]
            {
                self.pins.trash[index] = Some(trash.rect);
                self.pins.handles[index] = Some(handle.rect);
            }
        }
        #[cfg(test)]
        {
            self.pins.highlights[index] = Some(preview);
            self.pins.images[index] = math
                .as_ref()
                .and_then(|math| {
                    self.pins
                        .previews
                        .get(&preview_cache_key(math, scale, self.symbol_notation))
                })
                .map(|cached_preview| {
                    Rect::from_min_size(
                        egui::pos2(
                            content.x,
                            content.y - cached_preview.texture.size_vec2().y / scale / 2.0,
                        )
                        .round_to_pixels(scale),
                        cached_preview.texture.size_vec2() / scale,
                    )
                });
            self.pins.rows[index] = Some(rect);
        }
        rect
    }

    fn draw_pin_drag(&mut self, ui: &mut egui::Ui, destination: Option<usize>, scale: f32) {
        let Some(source) = self.pins.dragging else {
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(position) = ui.input(|input| input.pointer.hover_pos()) {
            if let Some(math) = &self.pins.store.slots[source] {
                if let Some(cached_preview) =
                    self.pins
                        .previews
                        .get(&preview_cache_key(math, scale, self.symbol_notation))
                {
                    let painter = ui.ctx().layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("pin-drag"),
                    ));
                    let mut palette = self.active_canvas_palette(ui.visuals().dark_mode);
                    palette.placeholder_stroke = palette.placeholder_stroke.gamma_multiply(0.7);
                    cached_preview.paint(
                        &painter,
                        Rect::from_min_size(
                            (position + Vec2::splat(12.0)).round_to_pixels(scale),
                            cached_preview.texture.size_vec2() / scale,
                        ),
                        ui.visuals().text_color().gamma_multiply(0.7),
                        palette,
                    );
                }
            }
        }
        if ui.input(|input| input.pointer.any_released()) {
            if let Some(target) = destination {
                let mut slots = self.pins.store.slots.clone();
                slots.swap(source, target);
                self.commit_pins(slots);
            }
            self.pins.dragging = None;
        }
    }
}

fn preview_cache_key(
    math: &eqntide::mathml::MathNode,
    scale: f32,
    notation: eqntide::SymbolNotation,
) -> String {
    format!("{}@{scale}@{notation:?}", math.to_xml())
}
