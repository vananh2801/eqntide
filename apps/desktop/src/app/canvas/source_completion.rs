//! Caret-anchored LaTeX source box command autocomplete and placeholder `Tab` navigation.

use super::{App, StartupFocus};
use crate::{commands, i18n::TextKey};
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
    Align2, Pos2, Rect,
};
use std::{
    sync::{Arc, Weak},
    time::Instant,
};

/// Transient autocomplete state for the bottom `LaTeX source` editor.
#[derive(Default)]
pub(in crate::app) struct SourceCompletionState {
    /// Whether the caret-anchored suggestion list is currently visible.
    pub(in crate::app) open: bool,
    /// Index of the currently highlighted suggestion row.
    pub(in crate::app) selected: usize,
    /// One-shot scroll request so keyboard navigation or reopening keeps the selection visible.
    pub(in crate::app) needs_scroll: bool,
    /// Ownership key for the active `\token` passed to `MenuNavigation`.
    token_owner: Option<String>,
    /// Window-space caret rectangle captured from the latest `TextEdit` galley.
    caret_rect: Option<Rect>,
    /// Last character cursor range observed on the `latex-source` widget.
    last_cursor: Option<CCursorRange>,
    /// Preserves the popup across a frame when the pointer interacts with its scrollbar or frame.
    popup_interacted: bool,
    /// Last cumulative frame number in which `draw_latex_panel` serviced this popup.
    last_frame: Option<u64>,
    /// Locked `(anchor, pivot)` placement captured when the active `\token` popup opens.
    locked_placement: Option<(Pos2, Align2)>,
    /// Start byte offset of the `\token` whose placement is currently locked.
    locked_token_start: Option<usize>,
    /// Cached suggestion list keyed by source text and caret index to skip idle catalog scans.
    cached_suggestions: Option<CachedSourceSuggestions>,
    /// Cached active-row caret bounds keyed by galley identity, cursor, viewport, and font size.
    cached_caret: Option<CachedSourceCaret>,
    /// Last rendered popup rectangle exposed to UI tests.
    #[cfg(test)]
    pub(in crate::app) popup_rect: Option<Rect>,
}

impl SourceCompletionState {
    /// Closes the suggestion popup and resets its transient selection and tracking state.
    pub(in crate::app) fn dismiss(&mut self) {
        self.open = false;
        self.selected = 0;
        self.needs_scroll = false;
        self.token_owner = None;
        self.popup_interacted = false;
        self.last_frame = None;
        self.locked_placement = None;
        self.locked_token_start = None;
        self.cached_suggestions = None;
        #[cfg(test)]
        {
            self.popup_rect = None;
        }
    }

    /// Returns the locked `(anchor, pivot)` placement for UI regression tests.
    #[cfg(test)]
    pub(in crate::app) fn locked_placement(&self) -> Option<(Pos2, Align2)> {
        self.locked_placement
    }

    /// Returns the latest tracked caret rectangle for UI regression tests.
    #[cfg(test)]
    pub(in crate::app) fn caret_rect(&self) -> Option<Rect> {
        self.caret_rect
    }

    /// Returns the active `\token` ownership key when the suggestion popup is open.
    pub(in crate::app) fn token_owner(&self) -> Option<&str> {
        self.open.then_some(self.token_owner.as_deref()).flatten()
    }

    /// Records the `TextEdit` active-row caret rectangle at most once per change and shares it when focused.
    pub(in crate::app) fn sync_caret(
        &mut self,
        output: &egui::text_edit::TextEditOutput,
        viewport: Rect,
        font_pt: f32,
    ) -> Option<Rect> {
        if let Some(cursor) = output.cursor_range {
            self.last_cursor = Some(cursor);
            let rect = self.resolve_caret_rect(output, cursor.primary, viewport, font_pt);
            return Some(rect);
        }
        if self.open {
            if let Some(cursor) = self.last_cursor {
                self.resolve_caret_rect(output, cursor.primary, viewport, font_pt);
            }
        }
        None
    }

    fn resolve_caret_rect(
        &mut self,
        output: &egui::text_edit::TextEditOutput,
        cursor: CCursor,
        viewport: Rect,
        font_pt: f32,
    ) -> Rect {
        let cache_hit = !output.response.changed()
            && self.cached_caret.as_ref().is_some_and(|cached| {
                cached.cursor == cursor
                    && cached.galley_pos == output.galley_pos
                    && cached.viewport == viewport
                    && cached.font_pt == font_pt
                    && cached
                        .galley
                        .upgrade()
                        .is_some_and(|cached_galley| Arc::ptr_eq(&cached_galley, &output.galley))
            });
        if cache_hit {
            if let Some(rect) = self.caret_rect {
                return rect;
            }
        }
        let rect = crate::ui::popup::text_edit_caret_rect(output, cursor, viewport);
        self.caret_rect = Some(rect);
        self.cached_caret = Some(CachedSourceCaret {
            cursor,
            galley_pos: output.galley_pos,
            viewport,
            font_pt,
            galley: Arc::downgrade(&output.galley),
        });
        rect
    }

    fn resolve_suggestions(
        &mut self,
        latex: &str,
        caret_chars: usize,
        force_refresh: bool,
    ) -> Option<(commands::ActiveToken, Arc<Vec<commands::Command>>)> {
        if !force_refresh {
            if let Some(cached) = &self.cached_suggestions {
                if cached.caret_chars == caret_chars && cached.latex == latex {
                    return Some((cached.token.clone(), Arc::clone(&cached.candidates)));
                }
            }
        }
        let Some((token, candidates)) = active_source_suggestions(latex, caret_chars) else {
            self.cached_suggestions = None;
            return None;
        };
        let candidates = Arc::new(candidates);
        self.cached_suggestions = Some(CachedSourceSuggestions {
            latex: latex.to_owned(),
            caret_chars,
            token: token.clone(),
            candidates: Arc::clone(&candidates),
        });
        Some((token, candidates))
    }

    fn open_for(&mut self, token: &commands::ActiveToken) {
        self.open = true;
        self.selected = 0;
        self.needs_scroll = true;
        self.token_owner = Some(token_owner_key(token));
    }
}

/// Pre-`TextEdit` input classification captured before `TextEdit` consumes key events.
pub(super) struct SourcePreInput {
    pub(super) typed_for_pin: bool,
    pub(super) user_edited_text: bool,
    pub(super) prev_cursor: Option<CCursorRange>,
}

impl App {
    /// Advances `SourceCompletionState` selection on `ArrowUp` or `ArrowDown`.
    pub(in crate::app) fn handle_source_completion_key(
        &mut self,
        ctx: &egui::Context,
        key: egui::Key,
    ) -> bool {
        if !self.source_completion.open || !matches!(key, egui::Key::ArrowUp | egui::Key::ArrowDown)
        {
            return false;
        }
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        let caret_chars = source_caret_chars(
            ctx,
            latex_id,
            &self.latex,
            self.source_completion.last_cursor,
        );
        let Some((_, candidates)) =
            self.source_completion
                .resolve_suggestions(&self.latex, caret_chars, false)
        else {
            self.source_completion.dismiss();
            return false;
        };
        let count = candidates.len();
        if count == 0 {
            self.source_completion.dismiss();
            return false;
        }
        self.source_completion.selected = if key == egui::Key::ArrowDown {
            (self.source_completion.selected + 1) % count
        } else {
            (self.source_completion.selected + count - 1) % count
        };
        self.source_completion.needs_scroll = true;
        true
    }

    /// Processes `Ctrl+Space`, suggestion keys, and placeholder `Tab`/`Shift+Tab` before `TextEdit`.
    pub(super) fn prepare_source_completion_before_edit(
        &mut self,
        ui: &mut egui::Ui,
        latex_id: egui::Id,
    ) -> SourcePreInput {
        let frame_nr = ui.ctx().cumulative_frame_nr();
        if !ui.is_enabled()
            || self.busy
            || self.pending.is_some()
            || self.is_source_pin_picker_open()
            || self.is_pin_picker_open()
            || (self.source_completion.open
                && self
                    .source_completion
                    .last_frame
                    .is_some_and(|prev| prev + 1 < frame_nr))
        {
            self.source_completion.dismiss();
        }

        let has_focus = ui.memory(|mem| mem.has_focus(latex_id));
        if self.source_completion.open && !has_focus && !self.source_completion.popup_interacted {
            self.source_completion.dismiss();
        }
        self.source_completion.popup_interacted = false;

        let prev_cursor = egui::TextEdit::load_state(ui.ctx(), latex_id)
            .and_then(|state| state.cursor.char_range());

        if has_focus
            && ui.is_enabled()
            && !self.is_source_pin_picker_open()
            && !self.is_pin_picker_open()
        {
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    latex_id,
                    egui::EventFilter {
                        tab: true,
                        vertical_arrows: self.source_completion.open,
                        escape: self.source_completion.open,
                        horizontal_arrows: false,
                    },
                );
                // Clear any focus_direction queued by begin_pass before frame-1 filter took effect.
                mem.move_focus(egui::FocusDirection::None);
            });

            if consume_ctrl_space(ui) {
                let caret_chars = source_caret_chars(
                    ui.ctx(),
                    latex_id,
                    &self.latex,
                    self.source_completion.last_cursor,
                );
                if !self.source_completion.open {
                    if let Some(token) = active_source_token(&self.latex, caret_chars) {
                        if commands::has_any_suggestion_for_token(&token, true) {
                            self.source_completion.open_for(&token);
                        }
                    }
                }
            }

            if self.source_completion.open {
                self.route_menu_navigation(ui);
                let down = ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                });
                let up = ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                });
                if down {
                    self.handle_source_completion_key(ui.ctx(), egui::Key::ArrowDown);
                }
                if up {
                    self.handle_source_completion_key(ui.ctx(), egui::Key::ArrowUp);
                }

                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.source_completion.dismiss();
                    self.menu_navigation.reset();
                } else {
                    let accept_pressed = ui.input_mut(|input| {
                        let enter = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            || input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter);
                        // Match Shift+Tab before Tab because egui ignores extra Shift in NONE;
                        // Shift+Tab must not insert `\t` or move focus, and only Enter/Tab accept.
                        let shift_tab = input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                        let tab = input.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                        if shift_tab || tab {
                            strip_tab_text_events(input);
                        }
                        enter || tab
                    });
                    if accept_pressed {
                        self.accept_source_completion(
                            ui.ctx(),
                            latex_id,
                            self.source_completion.selected,
                        );
                    }
                }
            } else {
                let (shift_tab, plain_tab) = ui.input_mut(|input| {
                    // Match Shift+Tab before Tab because egui ignores extra Shift in NONE.
                    let shift_tab = input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                    let plain_tab = input.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                    if shift_tab || plain_tab {
                        strip_tab_text_events(input);
                    }
                    (shift_tab, plain_tab)
                });
                if shift_tab || plain_tab {
                    let caret_chars = source_caret_chars(
                        ui.ctx(),
                        latex_id,
                        &self.latex,
                        self.source_completion.last_cursor,
                    );
                    let target = if shift_tab {
                        commands::previous_empty_placeholder(&self.latex, caret_chars)
                    } else {
                        commands::next_empty_placeholder(&self.latex, caret_chars)
                    };
                    if let Some(slot_chars) = target {
                        let range = CCursorRange::one(CCursor::new(slot_chars));
                        let mut state =
                            egui::TextEdit::load_state(ui.ctx(), latex_id).unwrap_or_default();
                        state.cursor.set_char_range(Some(range));
                        state.store(ui.ctx(), latex_id);
                        self.source_completion.last_cursor = Some(range);
                    }
                }
            }
        }

        let (typed_for_pin, user_edited_text) = classify_source_input(ui);
        SourcePreInput {
            typed_for_pin,
            user_edited_text,
            prev_cursor,
        }
    }

    /// Updates `SourceCompletionState` after `TextEdit::show` and renders the caret-anchored popup.
    pub(super) fn update_and_draw_source_completion(
        &mut self,
        ui: &mut egui::Ui,
        latex_id: egui::Id,
        latex_response: &egui::Response,
        changed: bool,
        pre_input: SourcePreInput,
    ) {
        if self.is_source_pin_picker_open() || self.is_pin_picker_open() {
            self.source_completion.dismiss();
            return;
        }
        let cursor = egui::TextEdit::load_state(ui.ctx(), latex_id)
            .and_then(|state| state.cursor.char_range());
        let Some(cursor) = cursor.filter(|range| range.is_empty()) else {
            self.source_completion.dismiss();
            return;
        };
        let caret_chars = usize::from(cursor.primary.index);
        let mut draw_state = None;

        if changed && pre_input.user_edited_text {
            if let Some((token, candidates)) = self
                .source_completion
                .resolve_suggestions(&self.latex, caret_chars, true)
                .filter(|(_, candidates)| !candidates.is_empty())
            {
                self.source_completion.open_for(&token);
                draw_state = Some((token, candidates));
            } else {
                self.source_completion.dismiss();
            }
        } else if changed {
            self.source_completion.dismiss();
        } else if self.source_completion.open {
            if let Some((token, candidates)) = self
                .source_completion
                .resolve_suggestions(&self.latex, caret_chars, false)
                .filter(|(_, candidates)| !candidates.is_empty())
            {
                let next_owner = token_owner_key(&token);
                if self.source_completion.token_owner.as_deref() != Some(next_owner.as_str()) {
                    self.source_completion.selected = 0;
                    self.source_completion.token_owner = Some(next_owner);
                } else if pre_input.prev_cursor != Some(cursor) {
                    self.source_completion.selected = self
                        .source_completion
                        .selected
                        .min(candidates.len().saturating_sub(1));
                }
                draw_state = Some((token, candidates));
            } else {
                self.source_completion.dismiss();
            }
        }

        if let Some((token, candidates)) = draw_state {
            self.draw_source_completion_popup(ui, latex_id, latex_response, &token, &candidates);
        }
        if ui.memory(|mem| mem.has_focus(latex_id)) {
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    latex_id,
                    egui::EventFilter {
                        tab: true,
                        vertical_arrows: self.source_completion.open,
                        escape: self.source_completion.open,
                        horizontal_arrows: false,
                    },
                );
            });
        }
    }

    fn draw_source_completion_popup(
        &mut self,
        ui: &mut egui::Ui,
        latex_id: egui::Id,
        latex_response: &egui::Response,
        token: &commands::ActiveToken,
        candidates: &[commands::Command],
    ) {
        if candidates.is_empty() {
            self.source_completion.dismiss();
            return;
        }
        let Some(caret) = self.source_completion.caret_rect else {
            self.source_completion.dismiss();
            return;
        };

        let bounds = crate::ui::popup::caret_popup_bounds(ui);
        let popup_frame = egui::Frame::popup(ui.style());
        let margin = popup_frame.total_margin().sum();
        let width = crate::ui::popup::latex_popup_width(bounds, margin);
        let row_height = crate::ui::scroll::button_row_height(ui);
        let item_spacing_y = ui.spacing().item_spacing.y;
        let is_tall = candidates.len() > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS;
        let list_max_height =
            crate::ui::popup::latex_popup_list_max_height(row_height, item_spacing_y);
        let hint_text = self.tr(TextKey::CompletionSourceSelectHint);
        let hint_height = egui::WidgetText::from(egui::RichText::new(hint_text).weak())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                width,
                egui::TextStyle::Body,
            )
            .size()
            .y;
        let max_inner_height = list_max_height + item_spacing_y + hint_height;
        let max_height = max_inner_height + margin.y;
        let ppp = ui.ctx().pixels_per_point();
        let (anchor, pivot) = match self.source_completion.locked_placement {
            Some((locked_anchor, locked_pivot))
                if self.source_completion.locked_token_start == Some(token.start_byte) =>
            {
                let clamped = crate::ui::popup::clamp_locked_placement(
                    locked_anchor,
                    locked_pivot,
                    bounds,
                    width,
                    max_height,
                    margin,
                    ppp,
                );
                (clamped, locked_pivot)
            }
            _ => {
                let placement = self.caret_popup_position(ui, caret, width, max_inner_height);
                self.source_completion.locked_placement = Some(placement);
                self.source_completion.locked_token_start = Some(token.start_byte);
                placement
            }
        };

        let list_height = if is_tall {
            list_max_height
        } else {
            candidates.len() as f32 * row_height
                + candidates.len().saturating_sub(1) as f32 * item_spacing_y
        };
        let exact_outer_size = egui::Vec2::new(
            width + margin.x,
            list_height + item_spacing_y + hint_height + margin.y,
        );
        let top_left = crate::ui::popup::exact_top_left_for_anchor(
            anchor,
            pivot,
            bounds,
            exact_outer_size.x,
            exact_outer_size.y,
            ppp,
        );

        let tokens = self.theme_tokens(ui);
        let selected = self
            .source_completion
            .selected
            .min(candidates.len().saturating_sub(1));
        let scroll_to_selected = std::mem::take(&mut self.source_completion.needs_scroll);
        let mut accept = None;

        let output = crate::ui::popup::exact_size_area(
            ui.ctx(),
            egui::Id::unique("source-command-popup"),
            top_left,
            exact_outer_size,
        )
        .show(ui.ctx(), |ui| {
            popup_frame.show(ui, |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                let mut render_row = |ui: &mut egui::Ui,
                                      index: usize,
                                      command: commands::Command,
                                      row_width: f32| {
                    let resp = crate::ui::popup::latex_suggestion_row(
                        ui,
                        tokens,
                        index == selected,
                        row_width,
                        row_height,
                        command.name,
                        crate::i18n::palette_item_label(self.language, command.label),
                    );
                    if resp.clicked() {
                        accept = Some(index);
                    }
                    resp
                };
                if is_tall {
                    let scroll_row_width = crate::ui::popup::latex_popup_row_width(width, true);
                    crate::ui::scroll::show_styled_scroll_rows(
                        ui,
                        tokens,
                        egui::ScrollArea::vertical()
                            .id_salt("source-command-suggestions")
                            .min_scrolled_height(list_max_height)
                            .max_height(list_max_height)
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .auto_shrink([false, false]),
                        row_height,
                        candidates.len(),
                        |ui, row_range| {
                            let row_width = scroll_row_width.min(ui.available_width()).max(1.0);
                            ui.set_max_width(row_width);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            if scroll_to_selected {
                                crate::ui::scroll::scroll_to_virtual_row(
                                    ui,
                                    row_range.start,
                                    selected,
                                    row_height,
                                );
                            }
                            for index in row_range {
                                render_row(ui, index, candidates[index], row_width);
                            }
                        },
                    );
                } else {
                    let row_width = crate::ui::popup::latex_popup_row_width(width, false)
                        .min(ui.available_width())
                        .max(1.0);
                    for (index, &command) in candidates.iter().enumerate() {
                        render_row(ui, index, command, row_width);
                    }
                }
                ui.add(egui::Label::new(egui::RichText::new(hint_text).weak()).truncate());
            });
        });

        #[cfg(test)]
        {
            self.source_completion.popup_rect = Some(output.response.rect);
        }
        self.source_completion.last_frame = Some(ui.ctx().cumulative_frame_nr());

        if let Some(index) = accept {
            self.accept_source_completion(ui.ctx(), latex_id, index);
            ui.memory_mut(|mem| mem.request_focus(latex_id));
            self.pending_focus_restore = Some(StartupFocus::Latex);
            ui.ctx().request_repaint();
            return;
        }

        let pointer_in_popup = ui
            .ctx()
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|pos| output.response.rect.contains(pos));
        let interacting_with_popup = pointer_in_popup
            && ui.ctx().input(|input| {
                input.pointer.any_pressed()
                    || input.pointer.any_down()
                    || input.pointer.any_released()
            });
        if interacting_with_popup {
            self.source_completion.popup_interacted = true;
            ui.memory_mut(|mem| mem.request_focus(latex_id));
            self.pending_focus_restore = Some(StartupFocus::Latex);
        } else {
            self.source_completion.popup_interacted = false;
            let latex_has_focus =
                latex_response.has_focus() || ui.memory(|mem| mem.has_focus(latex_id));
            if !latex_has_focus
                || (output.response.clicked_elsewhere() && !latex_response.clicked())
            {
                self.source_completion.dismiss();
                self.menu_navigation.reset();
            }
        }
    }

    fn accept_source_completion(&mut self, ctx: &egui::Context, latex_id: egui::Id, index: usize) {
        let caret_chars = source_caret_chars(
            ctx,
            latex_id,
            &self.latex,
            self.source_completion.last_cursor,
        );
        let Some((token, candidates)) =
            self.source_completion
                .resolve_suggestions(&self.latex, caret_chars, false)
        else {
            self.source_completion.dismiss();
            self.menu_navigation.reset();
            return;
        };
        let Some(command) = candidates
            .get(index)
            .or_else(|| candidates.first())
            .copied()
        else {
            self.source_completion.dismiss();
            self.menu_navigation.reset();
            return;
        };
        let expansion = commands::expand_command_for_replace(
            command,
            false,
            &self.latex[token.replace_end_byte..],
        );
        let before = self.latex.clone();
        let mut state = egui::TextEdit::load_state(ctx, latex_id).unwrap_or_default();
        let before_cursor = state
            .cursor
            .char_range()
            .or(self.source_completion.last_cursor)
            .unwrap_or_else(|| CCursorRange::one(CCursor::new(caret_chars)));
        let prefix_chars = self.latex[..token.start_byte].chars().count();
        self.latex
            .replace_range(token.start_byte..token.replace_end_byte, &expansion.text);
        let after_cursor =
            CCursorRange::one(CCursor::new(prefix_chars + expansion.cursor_char_offset));
        if before != self.latex {
            let mut undoer = state.undoer();
            undoer.add_undo(&(before_cursor, before));
            undoer.add_undo(&(after_cursor, self.latex.clone()));
            state.set_undoer(undoer);
        }
        state.cursor.set_char_range(Some(after_cursor));
        state.store(ctx, latex_id);
        self.mark_source_changed(Instant::now());
        self.source_completion.dismiss();
        self.source_completion.last_cursor = Some(after_cursor);
        self.menu_navigation.reset();
    }
}

struct CachedSourceSuggestions {
    latex: String,
    caret_chars: usize,
    token: commands::ActiveToken,
    candidates: Arc<Vec<commands::Command>>,
}

struct CachedSourceCaret {
    cursor: CCursor,
    galley_pos: Pos2,
    viewport: Rect,
    font_pt: f32,
    galley: Weak<egui::Galley>,
}

fn active_source_token(latex: &str, caret_chars: usize) -> Option<commands::ActiveToken> {
    let token = commands::active_command_token(latex, caret_chars, false)?;
    if is_reserved_pin_prefix(&token.prefix) {
        return None;
    }
    Some(token)
}

fn active_source_suggestions(
    latex: &str,
    caret_chars: usize,
) -> Option<(commands::ActiveToken, Vec<commands::Command>)> {
    let token = active_source_token(latex, caret_chars)?;
    let candidates = commands::suggestions_for_token(&token, true);
    Some((token, candidates))
}

fn is_reserved_pin_prefix(prefix: &str) -> bool {
    prefix == "pin"
        || (prefix.len() == 4 && prefix.starts_with("pin") && prefix.as_bytes()[3].is_ascii_digit())
}

fn token_owner_key(token: &commands::ActiveToken) -> String {
    format!(
        "{}..{}/{}:{:?}:{}",
        token.start_byte,
        token.end_byte,
        token.replace_end_byte,
        token.trailing_context,
        token.prefix
    )
}

fn source_caret_chars(
    ctx: &egui::Context,
    latex_id: egui::Id,
    latex: &str,
    fallback_cursor: Option<CCursorRange>,
) -> usize {
    egui::TextEdit::load_state(ctx, latex_id)
        .and_then(|state| state.cursor.char_range())
        .or(fallback_cursor)
        .map_or_else(
            || latex.chars().count(),
            |range| usize::from(range.primary.index),
        )
}

fn consume_ctrl_space(ui: &mut egui::Ui) -> bool {
    ui.input_mut(|input| {
        let matched = input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Space,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.ctrl && !modifiers.alt && !modifiers.shift
            )
        });
        if matched {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Space,
                        modifiers,
                        ..
                    } if modifiers.ctrl && !modifiers.alt && !modifiers.shift
                ) && !matches!(event, egui::Event::Text(text) if text == " ")
            });
        }
        matched
    })
}

fn strip_tab_text_events(input: &mut egui::InputState) {
    input
        .events
        .retain(|event| !matches!(event, egui::Event::Text(text) if text == "\t"));
}

fn classify_source_input(ui: &egui::Ui) -> (bool, bool) {
    ui.input(|input| {
        let mut has_text_or_ime = false;
        let mut has_backspace_or_delete = false;
        let mut has_paste = false;
        let mut has_undo_redo = false;
        for event in &input.events {
            match event {
                egui::Event::Text(_)
                | egui::Event::Ime(
                    egui::ImeEvent::Commit(_) | egui::ImeEvent::DeleteSurrounding { .. },
                ) => {
                    has_text_or_ime = true;
                }
                egui::Event::Paste(_) => {
                    has_paste = true;
                }
                egui::Event::Key {
                    key: egui::Key::Backspace | egui::Key::Delete,
                    pressed: true,
                    ..
                } => {
                    has_backspace_or_delete = true;
                }
                egui::Event::Key {
                    key: egui::Key::Z | egui::Key::Y,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => {
                    has_undo_redo = true;
                }
                _ => {}
            }
        }
        (
            has_text_or_ime,
            !has_paste && !has_undo_redo && (has_text_or_ime || has_backspace_or_delete),
        )
    })
}
