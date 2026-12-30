//! Two-pane TikZ workspace, raster preview, and compiler diagnostics.

use super::editing::{self, EditCommand};
use crate::{
    app::{keyboard::is_plain_ctrl, zone_nav::ZoneKind, App, AppTab},
    i18n::TextKey,
    perf::{tooltip::attach_hover_text, wheel},
    settings, theme,
    ui::{self, scroll},
};
use eframe::egui::{self, emath::GuiRounding as _, Color32, Pos2, Rect, Stroke, Vec2};

const CHECKER_SIZE: f32 = 12.0;
const PREVIEW_PADDING: f32 = theme::SPACE_LG;
const PREVIEW_MIN_VISIBLE: f32 = 48.0;
const CODE_INNER_MARGIN: egui::Margin = egui::Margin::symmetric(10, 8);

/// Cached preview viewport and pre-applied Ctrl+Wheel state for single-pass zoom sync.
#[derive(Default)]
pub(super) struct PreviewWheel {
    region: Option<PreviewWheelRegion>,
    prepared: Option<PreparedPreviewWheel>,
}

impl App {
    /// Returns the registered code input, including while the Template modal disables it.
    pub(super) fn tikz_code_input_id(&self) -> Option<egui::Id> {
        self.navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::TikzCode)?
            .default_id
    }

    /// Checks whether the editable left-pane TikZ editor (code or template) owns focus.
    pub(in crate::app) fn is_tikz_code_input_focused(&self, ctx: &egui::Context) -> bool {
        self.navigation.tab == AppTab::Tikz
            && !self.tikz.cwl_manager_open
            && self.tikz_controls_enabled()
            && self
                .tikz_code_input_id()
                .is_some_and(|id| ctx.memory(|mem| mem.has_focus(id)))
    }

    /// Checks whether the inline `tikz.tex` template editor currently owns keyboard focus.
    pub(in crate::app) fn is_tikz_template_input_focused(&self, ctx: &egui::Context) -> bool {
        self.navigation.tab == AppTab::Tikz
            && self.tikz.is_editing_template()
            && self.tikz_controls_enabled()
            && self
                .tikz
                .template_editor_id
                .is_some_and(|id| ctx.memory(|mem| mem.has_focus(id)))
    }

    /// Draws the source and preview cards at the current column scale.
    pub(in crate::app) fn draw_tikz_tab(&mut self, ui: &mut egui::Ui) {
        self.tikz.update_max_texture_side(ui.ctx());
        let size = ui.available_size();
        let tokens = self.theme_tokens(ui);
        let gap = theme::SPACE_MD;
        let range = settings::TIKZ_SPLIT_RATIO_RANGE;
        let ratio = self
            .tikz
            .split_drag
            .as_ref()
            .map_or(self.persisted.tikz_split_ratio, |drag| drag.preview_ratio)
            .clamp(*range.start(), *range.end());
        let widths = [(size.x - gap) * ratio, (size.x - gap) * (1.0 - ratio)];
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if self.tikz.split_drag.is_some() {
                self.tikz.preview_wheel.region = None;
                let title = if self.tikz.is_editing_template() {
                    TextKey::TikzTemplate
                } else if self.tikz.cwl_manager_open {
                    TextKey::TikzAddCwl
                } else {
                    TextKey::TikzCode
                };
                let left = (ratio * 100.0).round() as u32;
                for (width, key, percent) in [
                    (widths[0], title, left),
                    (widths[1], TextKey::TikzPreview, 100 - left),
                ] {
                    draw_split_frame(ui, tokens, egui::vec2(width, size.y), self.tr(key), percent);
                }
                return;
            }
            let _ = draw_pane(ui, tokens, egui::vec2(widths[0], size.y), |ui| {
                if self.tikz.cwl_manager_open {
                    self.draw_tikz_cwl_manager(ui, tokens);
                } else {
                    self.draw_tikz_code(ui, tokens);
                }
            });
            let preview_resp = draw_pane(ui, tokens, egui::vec2(widths[1], size.y), |ui| {
                self.draw_tikz_preview(ui, tokens);
            });
            self.register_zone_rect(ZoneKind::TikzPreview, preview_resp.rect);
            self.sample_tikz();
        });
    }

    fn draw_tikz_code(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        let code_id = ui.make_persistent_id("tikz-code-input");
        let template_id = ui.make_persistent_id("tikz-template-input");
        self.tikz.code_editor_id = Some(code_id);
        self.tikz.template_editor_id = Some(template_id);
        self.draw_tikz_code_header(ui, tokens);
        self.sync_tikz_vocab();
        let mut editing_template = self.tikz.is_editing_template();
        let mut id = if editing_template {
            template_id
        } else {
            code_id
        };
        let mut start_figure = false;
        let mut did_reset_editor = false;
        if !editing_template && std::mem::take(&mut self.tikz.reset_editor) {
            did_reset_editor = true;
            self.tikz.restore_code_selection = false;
            start_figure = self.tikz.source.code == super::state::INITIAL_CODE;
            let mut state = egui::text_edit::TextEditState::default();
            if start_figure {
                let body = super::state::INITIAL_CODE
                    .find("\n\n")
                    .expect("empty TikZ body")
                    + 1;
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(body),
                    )));
            }
            state.store(ui.ctx(), code_id);
        }
        if editing_template && std::mem::take(&mut self.tikz.reset_template_editor) {
            store_template_start_state(ui.ctx(), template_id);
        }
        if !editing_template
            && !did_reset_editor
            && std::mem::take(&mut self.tikz.restore_code_selection)
        {
            if let Some(saved) = self.tikz.saved_code_selection {
                let mut state =
                    egui::text_edit::TextEditState::load(ui.ctx(), code_id).unwrap_or_default();
                state.cursor.set_char_range(Some(saved));
                state.store(ui.ctx(), code_id);
                if self.tikz_controls_enabled() && !saved.is_empty() {
                    ui.memory_mut(|mem| mem.request_focus(code_id));
                }
            }
        }
        let enabled = self.tikz_controls_enabled();
        let keyboard_available = ui.is_enabled()
            && enabled
            && !self.navigation.keyboard_handled
            && !self.navigation.zone_nav.overlay_open
            && !self.is_zone_nav_blocked(ui.ctx());
        if self.navigation.keyboard_handled && ui.memory(|mem| mem.has_focus(id)) {
            ui.input_mut(|input| {
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Text(text) if text == "\t"));
            });
        }
        let mut input = self.prepare_tikz_completion(ui, id, keyboard_available);
        let align_typed_closer = input.edit_keys && self.handle_tikz_code_keys(ui.ctx(), id);
        if self.tikz.is_editing_template() != editing_template {
            editing_template = self.tikz.is_editing_template();
            id = if editing_template {
                template_id
            } else {
                code_id
            };
            if editing_template && std::mem::take(&mut self.tikz.reset_template_editor) {
                store_template_start_state(ui.ctx(), template_id);
            }
            input = Default::default();
        }
        self.tikz.layout.select_buffer(editing_template);
        if editing_template {
            if let Some(error) = &self.tikz.template_error {
                let message = error.localized(self.persisted.language);
                attach_hover_text(
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&message).color(ui.visuals().error_fg_color),
                        )
                        .truncate(),
                    ),
                    &message,
                );
                ui.add_space(theme::SPACE_XS);
            }
        }
        let pal = self.active_canvas_palette(tokens.dark_mode);
        let colors = self.tikz.layout.palette(tokens, pal);
        let hint = self.tr(if editing_template {
            TextKey::TikzTemplateHint
        } else {
            TextKey::TikzCodeHint
        });
        let scroll_salt = if editing_template {
            "tikz-template-scroll"
        } else {
            "tikz-code-scroll"
        };
        let box_size = ui.available_size().max(Vec2::ZERO);
        let scroll_height = box_size.y;
        let frame_resp = egui::Frame::new()
            .fill(colors.1.code_bg)
            .corner_radius(egui::CornerRadius::ZERO)
            .show(ui, |ui| {
                ui.set_min_size(box_size);
                ui.set_max_width(box_size.x);
                ui.set_max_height(scroll_height);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, pal.caret);
                ui.visuals_mut().selection.bg_fill = colors.1.selection_bg;
                ui.visuals_mut().selection.stroke = Stroke::new(1.0, pal.caret);
                let area = egui::ScrollArea::vertical()
                    .id_salt(scroll_salt)
                    .max_width(box_size.x)
                    .max_height(scroll_height)
                    .min_scrolled_height(scroll_height)
                    .auto_shrink([false, false]);
                scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                    let font = egui::TextStyle::Monospace.resolve(ui.style());
                    let active_text = self
                        .tikz
                        .template_draft
                        .as_deref()
                        .unwrap_or(&self.tikz.source.code);
                    let (gutter_width, before_digits) =
                        self.tikz.layout.gutter_width(ui, active_text, &font);
                    let before_revision = self.tikz.layout.revision();
                    let viewport = ui.clip_rect();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (_, strip) = ui.allocate_space(egui::vec2(gutter_width, scroll_height));
                        let gutter = Rect::from_min_max(
                            egui::pos2(strip.left(), viewport.top()),
                            egui::pos2(strip.right(), viewport.bottom()),
                        )
                        .intersect(viewport);
                        let painter = ui.painter().clone();
                        painter.rect_filled(gutter, 0.0, colors.1.gutter_bg);
                        painter.vline(
                            gutter.right(),
                            gutter.y_range(),
                            Stroke::new(1.0, colors.1.gutter_border),
                        );
                        // Reserve the tint behind the TextEdit's selection and galley.
                        let current_line = painter.add(egui::Shape::Noop);
                        let width = ui.available_width();
                        let (layout, buffer) = (
                            &mut self.tikz.layout,
                            self.tikz
                                .template_draft
                                .as_mut()
                                .unwrap_or(&mut self.tikz.source.code),
                        );
                        let mut layouter =
                            |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width| {
                                layout.galley(ui, text.as_str(), wrap_width, &font, colors)
                            };
                        let editor = egui::TextEdit::multiline(buffer)
                            .id(id)
                            .font(font.clone())
                            .text_color(pal.ink)
                            .hint_text(hint)
                            .frame(egui::Frame::NONE.inner_margin(CODE_INNER_MARGIN))
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(width, scroll_height))
                            .event_filter(egui::EventFilter {
                                tab: true,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: self.tikz.completion.open,
                            })
                            .interactive(enabled)
                            .layouter(&mut layouter);
                        let output = ui.add_enabled_ui(enabled, |ui| editor.show(ui)).inner;
                        if std::mem::take(&mut self.tikz.scroll_to_caret) {
                            if let Some(cursor) = output.state.cursor.range(&output.galley) {
                                ui.scroll_to_rect(
                                    output
                                        .galley
                                        .pos_from_cursor(cursor.primary)
                                        .translate(output.galley_pos.to_vec2()),
                                    None,
                                );
                            }
                        }
                        layout.paint_lines(
                            &painter,
                            current_line,
                            gutter,
                            &output,
                            &font,
                            colors.1,
                        );
                        let caret_viewport = viewport.intersect(output.text_clip_rect);
                        (output, caret_viewport, before_revision, before_digits)
                    })
                    .inner
                })
                .inner
            });
        let (mut editor, viewport, before_revision, before_digits) = frame_resp.inner;
        let editor_resp = &editor.response;
        crate::perf::diagnostics::scroll_sample("tikz-scroll", || {
            serde_json::json!(editor.galley_pos.y)
        });
        if align_typed_closer && editor_resp.changed() && editor_resp.has_focus() {
            let text = self.tikz.active_text_mut();
            let cursor = editing::editor_cursor(text, &editor.state);
            if let Some((after, after_cursor)) = editing::align_typed_closer(text, cursor) {
                editing::apply_single_step_edit(text, &mut editor.state, after, after_cursor);
                editor.state.clone().store(ui.ctx(), id);
                ui.ctx().request_repaint();
            }
        }
        if !editing_template {
            self.tikz.saved_code_selection = editor.state.cursor.char_range();
        }
        let after_digits = if editor_resp.changed() {
            let active_text = self
                .tikz
                .template_draft
                .as_deref()
                .unwrap_or(&self.tikz.source.code);
            self.tikz
                .layout
                .analysis(active_text)
                .line_starts
                .len()
                .max(1)
                .ilog10()
        } else {
            before_digits
        };
        if after_digits != before_digits {
            ui.ctx()
                .request_discard("resize TikZ line number gutter for updated line count");
            if !ui.ctx().will_discard() {
                ui.ctx().request_repaint();
            }
        }
        let text_changed = self.tikz.layout.revision() != before_revision;
        self.update_tikz_completion(ui, &editor, viewport, input, text_changed);
        if (start_figure || std::mem::take(&mut self.tikz.focus_editor)) && editor_resp.enabled() {
            editor_resp.request_focus();
        }
        self.register_zone_rect(ZoneKind::TikzCode, frame_resp.response.rect);
        self.register_zone_response(ZoneKind::TikzCode, editor_resp);
        self.set_zone_default(ZoneKind::TikzCode, id);
        if editor_resp.enabled()
            && editor_resp.has_focus()
            && ui::focus::is_keyboard_focus_visible(ui.ctx())
        {
            ui::focus::paint_focus_ring(
                ui,
                frame_resp.response.rect,
                egui::CornerRadius::ZERO,
                tokens,
                false,
            );
        }
    }

    fn handle_tikz_code_keys(&mut self, ctx: &egui::Context, id: egui::Id) -> bool {
        let (edits, toggle_template, typed_closing_brace) = ctx.input_mut(|input| {
            let toggle_template = consume_template_shortcut(&mut input.events);
            let last_command = input
                .events
                .iter()
                .rposition(|event| tikz_edit_command(event).is_some());
            let consumed_tab = input.events.iter().any(|event| {
                matches!(
                    tikz_edit_command(event),
                    Some(EditCommand::Indent | EditCommand::Outdent)
                )
            });
            let mut edits = Vec::new();
            let mut index = 0;
            input.events.retain(|event| {
                let before_command = last_command.is_some_and(|last| index < last);
                index += 1;
                if let Some(command) = tikz_edit_command(event) {
                    edits.push(CodeInput::Command(command));
                    return false;
                }
                match event {
                    egui::Event::Text(text) if consumed_tab && text == "\t" => false,
                    egui::Event::Text(text)
                        if before_command && !matches!(text.as_str(), "" | "\n" | "\r") =>
                    {
                        edits.push(CodeInput::Insert {
                            text: text.clone(),
                            typed: true,
                        });
                        false
                    }
                    egui::Event::Paste(text) if before_command && !text.is_empty() => {
                        edits.push(CodeInput::Insert {
                            text: text.clone(),
                            typed: false,
                        });
                        false
                    }
                    _ => true,
                }
            });
            let typed_closing_brace = input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Text(text) if text.ends_with('}')));
            (edits, toggle_template, typed_closing_brace)
        });
        if toggle_template {
            if self.tikz.is_editing_template() {
                self.close_tikz_template_editor(ctx);
            } else {
                self.open_tikz_template_editor(ctx);
            }
            return false;
        }
        if !edits.is_empty() {
            ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
            let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
            let mut source_changed = false;
            for edit in edits {
                let text = self.tikz.active_text();
                let cursor = editing::editor_cursor(text, &state);
                let result = match edit {
                    CodeInput::Command(EditCommand::Enter) => self
                        .tikz_suggestion_at_enter(cursor, source_changed)
                        .or_else(|| {
                            editing::edit(self.tikz.active_text(), cursor, EditCommand::Enter)
                        }),
                    CodeInput::Command(command) => editing::edit(text, cursor, command),
                    CodeInput::Insert {
                        text: inserted,
                        typed,
                    } => Some(editing::insert_text(text, cursor, &inserted, typed)),
                };
                if let Some((after, after_cursor)) = result {
                    let buffer = self.tikz.active_text_mut();
                    source_changed |= *buffer != after;
                    editing::apply_single_step_edit(buffer, &mut state, after, after_cursor);
                    self.tikz.scroll_to_caret = true;
                }
            }
            state.store(ctx, id);
        }
        typed_closing_brace
    }

    fn prepare_tikz_preview_zoom(&mut self, ui: &egui::Ui) {
        self.tikz.preview_wheel.prepared = None;
        let Some(region) = self.tikz.preview_wheel.region.take() else {
            return;
        };
        if self.tikz.split_drag.is_some()
            || region.split_ratio_bits != self.persisted.tikz_split_ratio.to_bits()
            || self.tikz.preview.is_none()
            || self.tikz.error_log.is_some()
            || !ui.is_enabled()
            || !ui.input(|input| {
                input.focused
                    && !input.pointer.any_pressed()
                    && !input.pointer.any_released()
                    && input.raw.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::MouseWheel { modifiers, delta, .. }
                                if delta.y.abs() > f32::EPSILON
                                    && (modifiers.ctrl
                                        || modifiers.command
                                        || input.modifiers.ctrl
                                        || input.modifiers.command)
                        )
                    })
            })
            || region.pass.saturating_add(1) != ui.ctx().cumulative_pass_nr()
            || region.screen != ui.input(|input| input.viewport_rect())
            || region.scale != ui.ctx().pixels_per_point()
            || region.collapsed != self.persisted.sidebar_collapsed
            || !ui.ctx().rect_contains_pointer(region.layer, region.rect)
        {
            return;
        }
        let steps = scroll::ctrl_wheel_steps(ui, region.scroll_id.with("ctrl-wheel-accum"));
        let previous = self.persisted.tikz_zoom;
        let previous_pan = self.tikz.preview_pan;
        let pointer = ui
            .input(|input| input.pointer.interact_pos())
            .unwrap_or(region.center);
        if steps != 0 {
            let next = scroll::step_snapped_value(
                previous,
                steps,
                scroll::ZOOM_STEPS_PER_UNIT,
                settings::TIKZ_ZOOM_RANGE,
            );
            if (next - previous).abs() > f32::EPSILON {
                self.persisted.tikz_zoom = next;
                let cursor = pointer - region.center;
                let ratio = next / previous.max(f32::EPSILON);
                self.tikz.preview_pan = cursor + (previous_pan - cursor) * ratio;
                self.save_wheel_zoom();
            }
        }
        self.tikz.preview_wheel.prepared = Some(PreparedPreviewWheel {
            previous_zoom: previous,
            previous_pan,
            center: region.center,
            pointer,
        });
    }

    fn draw_tikz_preview(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        let checker_id = self.tikz_checker_texture_id(ui.ctx(), tokens.dark_mode);
        let pal = self.active_canvas_palette(tokens.dark_mode);
        self.prepare_tikz_preview_zoom(ui);
        self.draw_tikz_preview_header(ui, tokens);
        if self.tikz.error_log.is_some() {
            let colors = self.tikz.layout.palette(tokens, pal).1;
            self.draw_tikz_error_log(ui, tokens, colors);
            return;
        }
        let preview_info = self
            .tikz
            .preview
            .as_ref()
            .map(|preview| (preview.texture.id(), preview.size_pt));
        let box_size = ui.available_size().max(Vec2::ZERO);
        egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(egui::CornerRadius::ZERO)
            .show(ui, |ui| {
                let viewport = box_size;
                ui.set_min_size(viewport);
                ui.set_max_width(viewport.x);
                ui.set_max_height(viewport.y);
                let Some((texture_id, size_pt)) = preview_info else {
                    let placeholder = if let Some(job) = &self.tikz.job {
                        self.tr(if job.is_stopping() {
                            TextKey::TikzStopping
                        } else {
                            TextKey::TikzCompiling
                        })
                    } else {
                        self.tr(TextKey::TikzEmptyPreview)
                    };
                    let (rect, _) = ui.allocate_exact_size(viewport, egui::Sense::hover());
                    draw_centered_label(
                        ui,
                        rect,
                        egui::RichText::new(placeholder).color(tokens.text_muted),
                    );
                    return;
                };
                let (preview_rect, response) =
                    ui.allocate_exact_size(viewport, egui::Sense::click_and_drag());
                let padded = (viewport - Vec2::splat(PREVIEW_PADDING * 2.0)).max(Vec2::splat(16.0));
                let fit = (padded.x / size_pt.x).min(padded.y / size_pt.y).max(0.01);
                let scroll_id = ui.make_persistent_id("tikz-preview-canvas");
                self.tikz.preview_wheel.region = ui.is_enabled().then(|| PreviewWheelRegion {
                    rect: ui.clip_rect().intersect(preview_rect),
                    center: preview_rect.center(),
                    layer: ui.layer_id(),
                    scroll_id,
                    pass: ui.ctx().cumulative_pass_nr(),
                    screen: ui.input(|input| input.viewport_rect()),
                    scale: ui.ctx().pixels_per_point(),
                    collapsed: self.persisted.sidebar_collapsed,
                    split_ratio_bits: self.persisted.tikz_split_ratio.to_bits(),
                });
                if let Some(prepared) = self.tikz.preview_wheel.prepared.take() {
                    if (self.persisted.tikz_zoom - prepared.previous_zoom).abs() > f32::EPSILON
                        && (prepared.center - preview_rect.center()).length_sq() > 1e-4
                    {
                        let cursor = prepared.pointer - preview_rect.center();
                        let ratio =
                            self.persisted.tikz_zoom / prepared.previous_zoom.max(f32::EPSILON);
                        self.tikz.preview_pan = cursor + (prepared.previous_pan - cursor) * ratio;
                        ui.ctx()
                            .request_discard("re-anchor TikZ preview zoom after geometry change");
                        if !ui.ctx().will_discard() {
                            ui.ctx().request_repaint();
                        }
                    }
                } else if ui.is_enabled() && ui.rect_contains_pointer(preview_rect) {
                    let steps = scroll::ctrl_wheel_steps(ui, scroll_id.with("ctrl-wheel-accum"));
                    if steps != 0 {
                        let previous = self.persisted.tikz_zoom;
                        self.persisted.tikz_zoom = scroll::step_snapped_value(
                            previous,
                            steps,
                            scroll::ZOOM_STEPS_PER_UNIT,
                            settings::TIKZ_ZOOM_RANGE,
                        );
                        if (self.persisted.tikz_zoom - previous).abs() > f32::EPSILON {
                            let pointer = ui
                                .input(|input| input.pointer.interact_pos())
                                .unwrap_or_else(|| preview_rect.center());
                            let cursor = pointer - preview_rect.center();
                            let ratio = self.persisted.tikz_zoom / previous.max(f32::EPSILON);
                            self.tikz.preview_pan =
                                cursor + (self.tikz.preview_pan - cursor) * ratio;
                            self.save_wheel_zoom();
                            ui.ctx()
                                .request_discard("synchronize TikZ zoom and preview header");
                            if !ui.ctx().will_discard() {
                                ui.ctx().request_repaint();
                            }
                        }
                    } else {
                        let scroll_delta = ui.input(|input| input.smooth_scroll_delta());
                        if scroll_delta != Vec2::ZERO {
                            let current_size = size_pt * fit * self.persisted.tikz_zoom;
                            let target = self.tikz.preview_pan + scroll_delta;
                            let clamped = clamp_preview_pan(target, viewport, current_size);
                            self.tikz.preview_pan = clamped;
                            if (clamped - target).length_sq() > 1e-4 {
                                wheel::absorb_zoom_wheel(ui.ctx());
                            }
                        }
                    }
                }
                let size = size_pt * fit * self.persisted.tikz_zoom;
                if ui.is_enabled() {
                    if response.double_clicked_by(egui::PointerButton::Primary) {
                        self.tikz.preview_pan = Vec2::ZERO;
                    } else if response.dragged_by(egui::PointerButton::Primary)
                        || response.dragged_by(egui::PointerButton::Middle)
                    {
                        self.tikz.preview_pan += response.drag_delta();
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                }
                self.tikz.preview_pan = clamp_preview_pan(self.tikz.preview_pan, viewport, size);
                let rect =
                    Rect::from_center_size(preview_rect.center() + self.tikz.preview_pan, size);
                if ui.is_enabled()
                    && response.hovered()
                    && !response.dragged_by(egui::PointerButton::Primary)
                    && !response.dragged_by(egui::PointerButton::Middle)
                    && ui
                        .input(|input| input.pointer.hover_pos())
                        .is_some_and(|position| rect.contains(position))
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                let painter = ui.painter().with_clip_rect(preview_rect);
                let uv_max = Pos2::new(
                    rect.width() / (2.0 * CHECKER_SIZE),
                    rect.height() / (2.0 * CHECKER_SIZE),
                );
                painter.image(
                    checker_id,
                    rect,
                    Rect::from_min_max(Pos2::ZERO, uv_max),
                    Color32::WHITE,
                );
                painter.image(
                    texture_id,
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                painter.rect_stroke(
                    rect.expand(0.5),
                    0.0,
                    Stroke::new(1.0, tokens.border),
                    egui::StrokeKind::Inside,
                );
            });
    }

    fn draw_tikz_error_log(
        &self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        colors: super::highlight::TikzSyntaxPalette,
    ) {
        let log = self.tikz.error_log.as_deref().unwrap_or("");
        let summary = self
            .tikz
            .notice
            .as_ref()
            .map_or_else(String::new, |notice| {
                notice.localized(self.persisted.language)
            });
        let box_size = ui.available_size().max(Vec2::ZERO);
        let scroll_height = box_size.y;
        egui::Frame::new()
            .fill(colors.code_bg)
            .corner_radius(egui::CornerRadius::ZERO)
            .show(ui, |ui| {
                ui.set_min_size(box_size);
                ui.set_max_width(box_size.x);
                ui.set_max_height(scroll_height);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                let area = egui::ScrollArea::vertical()
                    .id_salt("tikz-compiler-log-scroll")
                    .max_width(box_size.x)
                    .max_height(scroll_height)
                    .min_scrolled_height(scroll_height)
                    .auto_shrink([false, false]);
                scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                    egui::Frame::NONE
                        .inner_margin(CODE_INNER_MARGIN)
                        .show(ui, |ui| {
                            let inner_width = ui.available_width();
                            ui.set_min_width(inner_width);
                            ui.set_max_width(inner_width);
                            if !summary.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&summary).color(colors.error),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                            if !log.is_empty() {
                                if !summary.is_empty() {
                                    ui.add_space(theme::SPACE_SM);
                                    ui.label(
                                        egui::RichText::new(self.tr(TextKey::TikzCompilerLog))
                                            .color(colors.comment),
                                    );
                                    ui.add_space(theme::SPACE_XS);
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(log).monospace().color(colors.plain),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                        });
                });
            });
    }

    fn tikz_checker_texture_id(&mut self, ctx: &egui::Context, dark_mode: bool) -> egui::TextureId {
        if let Some((cached_dark, texture)) = &self.tikz.checker {
            if *cached_dark == dark_mode {
                return texture.id();
            }
        }
        let (light_cell, dark_cell) = if dark_mode {
            (Color32::from_gray(236), Color32::from_gray(216))
        } else {
            (Color32::from_gray(246), Color32::from_gray(228))
        };
        let image = egui::ColorImage {
            size: [2, 2],
            source_size: Vec2::splat(2.0),
            pixels: vec![light_cell, dark_cell, dark_cell, light_cell],
        };
        let texture = ctx.load_texture(
            "tikz-transparency-checker",
            image,
            egui::TextureOptions::NEAREST_REPEAT,
        );
        let texture_id = texture.id();
        self.tikz.checker = Some((dark_mode, texture));
        texture_id
    }
}

/// Consumes Alt+T and its paired printable Windows text, including modal repeats.
pub(super) fn consume_template_shortcut(events: &mut Vec<egui::Event>) -> bool {
    let mut matched = false;
    let mut paired = false;
    events.retain(|event| {
        if std::mem::take(&mut paired)
            && matches!(event, egui::Event::Text(text) if text.eq_ignore_ascii_case("t"))
        {
            return false;
        }
        paired = is_template_shortcut(event);
        matched |= paired;
        !paired
    });
    matched
}

/// Identifies local actions that take precedence over suggestions.
pub(super) fn dismisses_suggestions(event: &egui::Event) -> bool {
    matches!(tikz_edit_command(event), Some(command) if !matches!(command, EditCommand::Enter))
        || matches!(
            event,
            egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                modifiers: egui::Modifiers::SHIFT,
                ..
            }
        )
        || is_template_shortcut(event)
}

/// Identifies a local line-editing command.
pub(super) fn tikz_edit_command(event: &egui::Event) -> Option<EditCommand> {
    let egui::Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = *event
    else {
        return None;
    };
    match key {
        egui::Key::T if is_plain_ctrl(modifiers) => Some(EditCommand::ToggleComment),
        egui::Key::U if is_plain_ctrl(modifiers) => Some(EditCommand::Uncomment),
        egui::Key::Tab if modifiers == egui::Modifiers::SHIFT => Some(EditCommand::Outdent),
        egui::Key::Tab if modifiers.is_none() => Some(EditCommand::Indent),
        egui::Key::Enter if modifiers.is_none() || modifiers == egui::Modifiers::SHIFT => {
            Some(EditCommand::Enter)
        }
        _ => None,
    }
}

struct PreviewWheelRegion {
    rect: Rect,
    center: Pos2,
    layer: egui::LayerId,
    scroll_id: egui::Id,
    pass: u64,
    screen: Rect,
    scale: f32,
    collapsed: bool,
    split_ratio_bits: u32,
}

struct PreparedPreviewWheel {
    previous_zoom: f32,
    previous_pan: Vec2,
    center: Pos2,
    pointer: Pos2,
}

enum CodeInput {
    Command(EditCommand),
    Insert { text: String, typed: bool },
}

fn store_template_start_state(ctx: &egui::Context, id: egui::Id) {
    let mut state = egui::text_edit::TextEditState::default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(0),
        )));
    state.store(ctx, id);
}

fn is_template_shortcut(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key {
            key: egui::Key::T,
            modifiers: egui::Modifiers::ALT,
            pressed: true,
            ..
        }
    )
}

fn clamp_preview_pan(pan: Vec2, viewport: Vec2, size: Vec2) -> Vec2 {
    let min_visible = Vec2::new(
        size.x.min(PREVIEW_MIN_VISIBLE),
        size.y.min(PREVIEW_MIN_VISIBLE),
    );
    let max_pan = ((size + viewport) * 0.5 - min_visible).max(Vec2::ZERO);
    pan.clamp(-max_pan, max_pan)
}

fn draw_split_frame(
    ui: &mut egui::Ui,
    tokens: theme::ThemeTokens,
    size: Vec2,
    title: &str,
    percent: u32,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let base = if tokens.dark_mode {
        tokens.card_bg.to_opaque()
    } else {
        Color32::WHITE
    };
    let fill = base.lerp_to_gamma(tokens.accent, 0.08);
    let outline = base.lerp_to_gamma(tokens.accent, 0.45);
    let painter = ui.painter();
    painter.rect_filled(rect, theme::SURFACE_CORNER_RADIUS, fill);
    painter.extend(egui::Shape::dashed_line(
        &ui::layout::rounded_outline(
            rect.round_to_pixels(ui.pixels_per_point()).shrink(0.5),
            f32::from(theme::RADIUS_SURFACE) - 0.5,
        ),
        Stroke::new(1.0, outline),
        6.0,
        4.0,
    ));
    draw_centered_label(
        ui,
        rect,
        egui::RichText::new(format!("{title}\n{percent}%")).color(tokens.text_primary),
    );
}

fn draw_centered_label(ui: &mut egui::Ui, rect: Rect, text: egui::RichText) {
    ui.place(
        rect.shrink(theme::SPACE_MD),
        egui::Label::new(text).wrap().halign(egui::Align::Center),
    );
}

fn draw_pane(
    ui: &mut egui::Ui,
    tokens: theme::ThemeTokens,
    outer: Vec2,
    draw: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let inner = (outer - Vec2::splat(2.0 * theme::SPACE_LG)).max(Vec2::ZERO);
    ui.allocate_ui_with_layout(outer, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        tokens.group_frame().show(ui, |ui| {
            ui.set_min_size(inner);
            ui.set_max_width(inner.x);
            ui.set_max_height(inner.y);
            draw(ui);
        });
    })
    .response
}
