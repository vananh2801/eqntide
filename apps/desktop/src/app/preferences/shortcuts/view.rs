//! Settings keyboard shortcuts card covering fixed system bindings and customizable palette keys.

use crate::{
    app::{
        zone_nav::{VirtualListEdge, ZoneKind},
        App, ShortcutCategoryFilter,
    },
    i18n::TextKey,
    palette,
    perf::{
        tooltip::{attach_hover_text, attach_tooltip},
        wheel::suppress_scroll_delta_y,
        SHORTCUT_ATLAS_PAGE_ROWS,
    },
    shortcuts::{self, ShortcutMap},
    theme::{self, ThemeTokens},
    ui,
};
use eframe::egui::{self, Vec2};

/// Height of a customizable shortcut row.
const SHORTCUT_ROW_HEIGHT: f32 = 36.0;
/// Height of a fixed system shortcut row.
const SHORTCUT_SYSTEM_ROW_HEIGHT: f32 = 32.0;
/// Width of the chord capture button.
const SHORTCUT_CAPTURE_BUTTON_WIDTH: f32 = 160.0;
/// Width of the button that removes a chord.
const SHORTCUT_CLEAR_BUTTON_WIDTH: f32 = 28.0;
/// Share of the card width for fixed system shortcuts.
const SHORTCUT_LEFT_COLUMN_RATIO: f32 = 0.30;
/// Space between the fixed and customizable columns.
const SHORTCUT_COLUMN_GAP: f32 = theme::SPACE_XL;
/// Padding inside each shortcut list.
const SHORTCUT_LIST_INNER_MARGIN: egui::Margin = egui::Margin::same(16);
/// List height sized to display all 14 fixed shortcuts (`500.0` px viewport).
const SHORTCUT_SCROLL_HEIGHT: f32 = shortcuts::SYSTEM_SHORTCUTS.len() as f32
    * SHORTCUT_SYSTEM_ROW_HEIGHT
    + (shortcuts::SYSTEM_SHORTCUTS.len() - 1) as f32 * theme::SPACE_XS;

/// Logical bounds of each template preview icon.
const SHORTCUT_ICON_SIZE: Vec2 = Vec2::new(44.0, 28.6);

impl App {
    /// Renders the two-column **Keyboard Shortcuts** card inside the Settings tab.
    pub(in crate::app) fn draw_keyboard_shortcuts_card(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
    ) {
        ui::cards::full_width_card(ui, tokens, |ui| {
            let mut search_has_focus = false;
            let mut search_activated = false;
            let mut reset_clicked = false;
            let pending_focus_id = egui::Id::unique("pending-shortcut-row-focus");

            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), theme::BUTTON_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(theme::section_heading_text(
                        self.tr(TextKey::ShortcutsTitle),
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (has_focus, activated, search_resp, combo_resp) =
                            self.draw_palette_shortcut_filters(ui, tokens);
                        search_has_focus = has_focus;
                        search_activated = activated;

                        let can_reset = !self.shortcut_ui.shortcuts.is_default();
                        let reset_resp = attach_tooltip(
                            ui.add_enabled(
                                can_reset,
                                egui::Button::new(self.tr(TextKey::ShortcutsReset))
                                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                            ),
                            self.tr(TextKey::ShortcutsResetTooltip),
                        );
                        ui::focus::paint_response_focus_ring(
                            ui,
                            &reset_resp,
                            theme::CONTROL_CORNER_RADIUS,
                            tokens,
                            false,
                        );
                        reset_clicked = reset_resp.clicked();
                        if reset_clicked {
                            self.shortcut_ui.shortcuts = ShortcutMap::default_map();
                            self.shortcut_ui.shortcut_capture = None;
                            self.shortcut_ui.shortcut_capture_error = None;
                            self.shortcut_ui.shortcut_conflict = None;
                            self.sync_shortcut_overrides();
                        }
                        self.register_zone_response(ZoneKind::SettingsContent, &reset_resp);
                        self.register_zone_response(ZoneKind::SettingsContent, &search_resp);
                        self.register_zone_response(ZoneKind::SettingsContent, &combo_resp);
                    });
                },
            );

            if search_activated || reset_clicked {
                ui.ctx()
                    .data_mut(|data| data.remove::<(&'static str, bool)>(pending_focus_id));
            }

            if search_activated {
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
            }

            if self.shortcut_ui.shortcut_capture.is_some()
                && !search_has_focus
                && ui.is_enabled()
                && self.shortcut_ui.shortcut_conflict.is_none()
                && !egui::Popup::is_any_open(ui.ctx())
            {
                self.process_shortcut_capture(ui.ctx());
            }

            ui.add_space(theme::SPACE_MD);

            let total_width = ui.available_width();
            let left_width =
                ((total_width - SHORTCUT_COLUMN_GAP).max(0.0) * SHORTCUT_LEFT_COLUMN_RATIO).floor();
            let right_width = (total_width - SHORTCUT_COLUMN_GAP - left_width).max(0.0);

            ui.horizontal_top(|ui| {
                let item_spacing_x = ui.spacing().item_spacing.x;
                ui.spacing_mut().item_spacing.x = 0.0;
                draw_system_shortcuts_group(
                    ui,
                    tokens,
                    self.persisted.language,
                    left_width,
                    item_spacing_x,
                );
                ui.add_space(SHORTCUT_COLUMN_GAP);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = item_spacing_x;
                        ui.set_width(right_width);
                        if let Some(target_source) = self.shortcut_ui.shortcut_capture {
                            if let Some(error_msg) = &self.shortcut_ui.shortcut_capture_error {
                                ui.label(
                                    egui::RichText::new(error_msg)
                                        .small()
                                        .color(tokens.error_fg),
                                );
                            } else {
                                let target_label = crate::i18n::palette_item_label(
                                    self.persisted.language,
                                    shortcuts::palette_label(target_source),
                                );
                                ui.label(
                                    egui::RichText::new(self.tr_fmt(
                                        TextKey::ShortcutsRecording,
                                        &[
                                            ("target_label", target_label),
                                            ("hint", self.tr(TextKey::ShortcutsCaptureHint)),
                                        ],
                                    ))
                                    .small()
                                    .color(tokens.text_muted),
                                );
                            }
                            ui.add_space(theme::SPACE_SM);
                        }

                        self.draw_palette_shortcuts_list(ui, tokens);
                    },
                );
            });
        });
    }

    fn draw_palette_shortcut_filters(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
    ) -> (bool, bool, egui::Response, egui::Response) {
        let selected_text = match self.shortcut_ui.shortcut_filter {
            ShortcutCategoryFilter::All => self.tr(TextKey::ShortcutsAllCategories),
            ShortcutCategoryFilter::AssignedOnly => self.tr(TextKey::ShortcutsAssignedOnly),
            ShortcutCategoryFilter::Group(group_id) => {
                palette::ui_group(group_id).map_or(group_id, |group| {
                    crate::i18n::palette_group_label(self.persisted.language, group.id, group.label)
                })
            }
        };
        let all_categories = self.tr(TextKey::ShortcutsAllCategories);
        let assigned_only = self.tr(TextKey::ShortcutsAssignedOnly);
        let language = self.persisted.language;
        let before_filter = self.shortcut_ui.shortcut_filter;
        let combo_resp = ui::dropdown::Selector::new(
            ui,
            &mut self.palette.ui_icons,
            tokens,
            "shortcut-category-filter",
            196.0,
            selected_text,
        )
        .show(egui::RectAlign::BOTTOM_START, |ui| {
            let mut render_option = |value: ShortcutCategoryFilter, label: &str| {
                attach_tooltip(
                    ui::dropdown::select_value(
                        ui,
                        tokens,
                        &mut self.shortcut_ui.shortcut_filter,
                        value,
                        label,
                    ),
                    label,
                );
            };
            render_option(ShortcutCategoryFilter::All, all_categories);
            render_option(ShortcutCategoryFilter::AssignedOnly, assigned_only);
            for group in palette::UI_GROUPS {
                render_option(
                    ShortcutCategoryFilter::Group(group.id),
                    crate::i18n::palette_group_label(language, group.id, group.label),
                );
            }
        });
        crate::perf::diagnostics::scroll_sample("category-button", || {
            serde_json::json!([combo_resp.rect.center().x, combo_resp.rect.center().y])
        });
        let combo_resp =
            attach_tooltip(combo_resp, self.tr(TextKey::ShortcutsCategoryFilterTooltip));
        let mut search_activated = self.shortcut_ui.shortcut_filter != before_filter;

        let search_hint = self.tr(TextKey::ShortcutsSearch);
        let search_resp = ui.add_sized(
            [240.0, theme::BUTTON_HEIGHT],
            egui::TextEdit::singleline(&mut self.shortcut_ui.shortcut_search)
                .hint_text(search_hint),
        );
        ui::focus::paint_response_focus_ring(
            ui,
            &search_resp,
            theme::CONTROL_CORNER_RADIUS,
            tokens,
            false,
        );
        let search_resp = attach_tooltip(search_resp, self.tr(TextKey::ShortcutsSearchTooltip));
        let search_has_focus = search_resp.has_focus();
        search_activated |= search_resp.gained_focus() || search_resp.changed();
        (search_has_focus, search_activated, search_resp, combo_resp)
    }

    fn draw_palette_shortcuts_list(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        let pending_focus_id = egui::Id::unique("pending-shortcut-row-focus");
        let rows = self.cached_palette_rows(ui);
        if rows.is_empty() {
            ui.ctx()
                .data_mut(|data| data.remove::<(&'static str, bool)>(pending_focus_id));
            ui.weak(self.tr(TextKey::ShortcutsNoMatches));
            return;
        }

        let icon_tint = tokens.icon_tint(false, ui.is_enabled());
        let mut clicked_record: Option<(&'static str, bool)> = None;
        let mut clicked_clear: Option<&'static str> = None;
        let mut outer_scroll_rect: Option<egui::Rect> = None;

        let frame_resp = egui::Frame::new()
            .fill(tokens.panel_bg)
            .corner_radius(theme::CONTROL_CORNER_RADIUS)
            .inner_margin(SHORTCUT_LIST_INNER_MARGIN)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // show_rows measures the stride before calling the row painter.
                ui.spacing_mut().item_spacing.y = theme::SPACE_XS;
                let output = ui::scroll::show_styled_scroll_rows(
                    ui,
                    tokens,
                    egui::ScrollArea::vertical()
                        .id_salt("palette-shortcuts-scroll")
                        .min_scrolled_height(SHORTCUT_SCROLL_HEIGHT)
                        .max_height(SHORTCUT_SCROLL_HEIGHT)
                        .auto_shrink([false, true]),
                    SHORTCUT_ROW_HEIGHT,
                    rows.len(),
                    |ui, row_range| {
                        if let Some(pending) = self.take_zone_virtual_scroll(ZoneKind::SettingsContent) {
                            if let Some(target_row) = rows.get(pending.row_index) {
                                ui::scroll::scroll_to_virtual_row(
                                    ui,
                                    row_range.start,
                                    pending.row_index,
                                    SHORTCUT_ROW_HEIGHT,
                                );
                                ui.ctx().data_mut(|data| {
                                    data.insert_temp(
                                        pending_focus_id,
                                        (target_row.source, pending.focus_first),
                                    );
                                });
                                if !row_range.contains(&pending.row_index)
                                    && ui.ctx().current_pass_index() == 0
                                {
                                    ui.ctx().request_discard("scroll to virtual shortcut row");
                                }
                            }
                        }
                        let mut pending_row_focus = ui
                            .ctx()
                            .data(|data| data.get_temp::<(&'static str, bool)>(pending_focus_id));
                        if !self.navigation.zone_nav.keyboard_focus_visible
                            || self.shortcut_ui.shortcut_capture.is_some()
                        {
                            pending_row_focus = None;
                            ui.ctx()
                                .data_mut(|data| data.remove::<(&'static str, bool)>(pending_focus_id));
                        }

                        // Keep two pages so the viewport fits even at the end of a page.
                        let first =
                            row_range.start / SHORTCUT_ATLAS_PAGE_ROWS * SHORTCUT_ATLAS_PAGE_ROWS;
                        let end = (first + 2 * SHORTCUT_ATLAS_PAGE_ROWS)
                            .min(rows.len())
                            .max(row_range.end);
                        let edge_range = row_range.clone();
                        let visible_rows = &rows[row_range];
                        if visible_rows.is_empty() {
                            return;
                        }
                        let sources = rows[first..end].iter().map(|row| row.source).collect();
                        self.ensure_palette_sources(ui.ctx(), sources, SHORTCUT_ICON_SIZE);
                        let mut first_control = None;
                        let mut last_control = None;
                        for (offset_idx, row) in visible_rows.iter().enumerate() {
                            let is_recording =
                                self.shortcut_ui.shortcut_capture == Some(row.source);
                            let binding = self.shortcut_ui.shortcuts.binding_for(row.source);
                            let atlas_preview = self.palette.palette_atlas.as_ref().and_then(|atlas| {
                                atlas
                                    .entries
                                    .get(row.source)
                                    .map(|entry| (atlas.texture_id(entry), entry.uv, atlas.pixel_size))
                            });

                            ui.push_id(row.source, |ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(ui.available_width(), SHORTCUT_ROW_HEIGHT),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        if let Some((texture_id, uv, pixel_size)) = atlas_preview {
                                            let image =
                                                egui::Image::new((texture_id, SHORTCUT_ICON_SIZE))
                                                    .uv(uv)
                                                    .tint(icon_tint);
                                            let preview = ui.add(ui::svg::SvgImage::new(
                                                image,
                                                SHORTCUT_ICON_SIZE,
                                                pixel_size,
                                            ));
                                            attach_hover_text(
                                                preview,
                                                crate::i18n::palette_item_label(
                                                    self.persisted.language,
                                                    row.label,
                                                ),
                                            );
                                        } else {
                                            ui.allocate_space(SHORTCUT_ICON_SIZE);
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let clear_resp = ui.add_visible(
                                                    binding.is_some(),
                                                    egui::Button::new("×").min_size(Vec2::new(
                                                        SHORTCUT_CLEAR_BUTTON_WIDTH,
                                                        theme::BUTTON_HEIGHT,
                                                    )),
                                                );
                                                ui::focus::paint_response_focus_ring(
                                                    ui,
                                                    &clear_resp,
                                                    theme::CONTROL_CORNER_RADIUS,
                                                    tokens,
                                                    false,
                                                );
                                                let clear_resp = attach_tooltip(
                                                    clear_resp,
                                                    self.tr(TextKey::ShortcutsClear),
                                                );
                                                if clear_resp.clicked() {
                                                    clicked_clear = Some(row.source);
                                                }

                                                let button_text = if is_recording {
                                                    egui::RichText::new(
                                                        self.tr(TextKey::ShortcutsPress),
                                                    )
                                                } else if let Some(chord) = binding {
                                                    egui::RichText::new(
                                                        chord.to_canonical_string(),
                                                    )
                                                    .monospace()
                                                } else {
                                                    egui::RichText::new(
                                                        self.tr(TextKey::ShortcutsSet),
                                                    )
                                                    .color(tokens.text_muted)
                                                };
                                                let capture_btn =
                                                    ui::controls::with_selectable_style(
                                                        ui,
                                                        tokens,
                                                        is_recording,
                                                        |ui| {
                                                            ui::controls::with_accent_border(
                                                                ui,
                                                                tokens,
                                                                is_recording,
                                                                |ui| {
                                                                    ui.add(
                                                                        egui::Button::new(
                                                                            button_text,
                                                                        )
                                                                        .min_size(Vec2::new(
                                                                            SHORTCUT_CAPTURE_BUTTON_WIDTH,
                                                                            theme::BUTTON_HEIGHT,
                                                                        )),
                                                                    )
                                                                },
                                                            )
                                                        },
                                                    );
                                                ui::focus::paint_response_focus_ring(
                                                    ui,
                                                    &capture_btn,
                                                    theme::CONTROL_CORNER_RADIUS,
                                                    tokens,
                                                    false,
                                                );
                                                let capture_tooltip = if is_recording {
                                                    self.tr(TextKey::ShortcutsRecordingTooltip)
                                                } else {
                                                    self.tr(TextKey::ShortcutsCaptureTooltip)
                                                };
                                                let capture_btn =
                                                    attach_tooltip(capture_btn, capture_tooltip);
                                                if capture_btn.clicked() {
                                                    clicked_record =
                                                        Some((row.source, is_recording));
                                                }

                                                if let Some((target_source, focus_first)) =
                                                    pending_row_focus
                                                {
                                                    if target_source == row.source {
                                                        let target_resp = if focus_first
                                                            || !clear_resp.enabled()
                                                        {
                                                            &capture_btn
                                                        } else {
                                                            &clear_resp
                                                        };
                                                        target_resp.request_focus();
                                                        self.navigation.zone_nav.scroll_to_focus_id =
                                                            Some(target_resp.id);
                                                        pending_row_focus = None;
                                                        ui.ctx().data_mut(|data| {
                                                            data.remove::<(&'static str, bool)>(
                                                                pending_focus_id,
                                                            );
                                                        });
                                                    }
                                                }
                                                if self.navigation.zone_nav.scroll_to_focus_id
                                                    == Some(capture_btn.id)
                                                {
                                                    outer_scroll_rect = Some(capture_btn.rect);
                                                } else if clear_resp.enabled()
                                                    && self.navigation.zone_nav.scroll_to_focus_id
                                                        == Some(clear_resp.id)
                                                {
                                                    outer_scroll_rect = Some(clear_resp.rect);
                                                }

                                                self.register_zone_response(
                                                    ZoneKind::SettingsContent,
                                                    &capture_btn,
                                                );
                                                self.register_zone_response(
                                                    ZoneKind::SettingsContent,
                                                    &clear_resp,
                                                );
                                                if offset_idx == 0 {
                                                    first_control = Some(capture_btn.id);
                                                }
                                                if offset_idx + 1 == visible_rows.len() {
                                                    last_control = Some(if clear_resp.enabled() {
                                                        clear_resp.id
                                                    } else {
                                                        capture_btn.id
                                                    });
                                                }

                                                ui.with_layout(
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.set_max_width(ui.available_width());
                                                        ui.add_space(theme::SPACE_SM);
                                                        let source_label = ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(
                                                                    palette::tooltip_source(
                                                                        row.source,
                                                                    )
                                                                    .as_ref(),
                                                                )
                                                                .monospace()
                                                                .color(tokens.text_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                        attach_hover_text(
                                                            source_label,
                                                            crate::i18n::palette_item_label(
                                                                self.persisted.language,
                                                                row.label,
                                                            ),
                                                        );
                                                    },
                                                );
                                            },
                                        );
                                    },
                                );
                            });
                        }
                        self.register_zone_virtual_edge(
                            ZoneKind::SettingsContent,
                            VirtualListEdge {
                                row_range: edge_range,
                                total_rows: rows.len(),
                                first_control,
                                last_control,
                            },
                        );
                    },
                );
                crate::perf::diagnostics::scroll_sample("shortcuts-view", || {
                    let rect = output.inner_rect;
                    serde_json::json!({
                        "rect": [rect.left(), rect.top(), rect.right(), rect.bottom()],
                        "offset": output.state.clamped_offset().y,
                        "max": (output.content_size.y - rect.height()).max(0.0)
                    })
                });
            });

        if let Some(rect) = outer_scroll_rect {
            ui.scroll_to_rect(rect, None);
        }

        // Prevent scroll wheel events inside the right list from chaining to the outer Settings
        // ScrollArea when the inner list is already at its top or bottom boundary.
        if ui.is_enabled() && ui.rect_contains_pointer(frame_resp.response.rect) {
            suppress_scroll_delta_y(ui.ctx());
        }

        if let Some(clear_source) = clicked_clear {
            self.shortcut_ui.shortcuts.clear_binding(clear_source);
            self.sync_shortcut_overrides();
            if self.shortcut_ui.shortcut_capture == Some(clear_source) {
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
            }
            ui.ctx().request_repaint();
        } else if let Some((record_source, was_recording)) = clicked_record {
            if was_recording {
                self.shortcut_ui.shortcut_capture = None;
                self.shortcut_ui.shortcut_capture_error = None;
            } else {
                self.shortcut_ui.shortcut_capture = Some(record_source);
                self.shortcut_ui.shortcut_capture_error = None;
                ui.ctx().memory_mut(|mem| {
                    if let Some(focused) = mem.focused() {
                        mem.surrender_focus(focused);
                    }
                });
            }
            ui.ctx().request_repaint();
        }
    }
}

fn draw_system_shortcuts_group(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    language: crate::i18n::Language,
    width: f32,
    item_spacing_x: f32,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.x = item_spacing_x;
            ui.set_width(width);
            egui::Frame::new()
                .fill(tokens.panel_bg)
                .corner_radius(theme::CONTROL_CORNER_RADIUS)
                .inner_margin(SHORTCUT_LIST_INNER_MARGIN)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(SHORTCUT_SCROLL_HEIGHT);
                    ui.spacing_mut().item_spacing.y = theme::SPACE_XS;
                    for entry in shortcuts::SYSTEM_SHORTCUTS {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), SHORTCUT_SYSTEM_ROW_HEIGHT),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        egui::Frame::new()
                                            .fill(tokens.control_bg)
                                            .corner_radius(theme::COMPACT_CORNER_RADIUS)
                                            .inner_margin(egui::Margin::symmetric(8, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(entry.display)
                                                        .small()
                                                        .monospace()
                                                        .color(tokens.text_primary),
                                                );
                                            });
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_max_width(ui.available_width());
                                                let system_label = ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(crate::i18n::text(
                                                            language,
                                                            entry.text_key,
                                                        ))
                                                        .color(tokens.text_primary),
                                                    )
                                                    .truncate(),
                                                );
                                                attach_hover_text(
                                                    system_label,
                                                    crate::i18n::text(language, entry.text_key),
                                                );
                                            },
                                        );
                                    },
                                );
                            },
                        );
                    }
                });
        },
    );
}
