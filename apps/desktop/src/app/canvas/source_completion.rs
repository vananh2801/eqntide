//! Caret-anchored LaTeX source box command autocomplete and placeholder `Ctrl+Arrow` navigation.

use super::{App, StartupFocus};
use crate::{
    app::completion::{
        active_token, cycle_selection,
        keys::{self, CompletionKeyConfig},
        popup::{PopupOutcome, SuggestionListLayout, SuggestionPopup},
        CompletionPopupState, Suggestions,
    },
    commands,
    i18n::TextKey,
};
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
    completion: CompletionPopupState,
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
        self.completion.clear_candidates();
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
        if let Some(cursor) = self.last_cursor.filter(|_| self.open) {
            self.resolve_caret_rect(output, cursor.primary, viewport, font_pt);
        }
        None
    }

    fn caret_chars(&self, ctx: &egui::Context, id: egui::Id, latex: &str) -> usize {
        egui::TextEdit::load_state(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .or(self.last_cursor)
            .map_or_else(
                || latex.chars().count(),
                |range| usize::from(range.primary.index),
            )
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

    fn active_suggestions(&mut self, latex: &str, caret_chars: usize) -> Option<Suggestions> {
        self.completion
            .resolve_suggestions(latex, caret_chars, false)
            .filter(|(_, candidates)| !candidates.is_empty())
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
    /// Whether the source may contain a newly typed pin command.
    pub(super) typed_for_pin: bool,
    /// Whether the user typed or deleted text directly.
    pub(super) user_edited_text: bool,
    /// Caret range before the text editor handled this frame's input.
    pub(super) prev_cursor: Option<CCursorRange>,
}

impl App {
    /// Advances `SourceCompletionState` selection on `ArrowUp` or `ArrowDown`.
    pub(in crate::app) fn handle_source_completion_key(
        &mut self,
        ctx: &egui::Context,
        key: egui::Key,
    ) -> bool {
        if !self.source.source_completion.open
            || !matches!(key, egui::Key::ArrowUp | egui::Key::ArrowDown)
        {
            return false;
        }
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        let caret_chars =
            self.source
                .source_completion
                .caret_chars(ctx, latex_id, &self.source.latex);
        let Some((_, candidates)) = self
            .source
            .source_completion
            .active_suggestions(&self.source.latex, caret_chars)
        else {
            self.source.source_completion.dismiss();
            return false;
        };
        cycle_selection(
            &mut self.source.source_completion.selected,
            &mut self.source.source_completion.needs_scroll,
            candidates.len(),
            key,
        )
    }

    /// Processes `Ctrl+Space`, suggestion keys, `Ctrl+Arrow` placeholder jumps, and `Tab` lock before `TextEdit`.
    pub(super) fn prepare_source_completion_before_edit(
        &mut self,
        ui: &mut egui::Ui,
        latex_id: egui::Id,
    ) -> SourcePreInput {
        let frame_nr = ui.ctx().cumulative_frame_nr();
        if !ui.is_enabled()
            || self.office.busy
            || self.office.pending.is_some()
            || self.is_source_pin_picker_open()
            || self.is_pin_picker_open()
            || (self.source.source_completion.open
                && self
                    .source
                    .source_completion
                    .last_frame
                    .is_some_and(|prev| prev + 1 < frame_nr))
        {
            self.source.source_completion.dismiss();
        }

        let has_focus = ui.memory(|mem| mem.has_focus(latex_id));
        if self.source.source_completion.open
            && !has_focus
            && !self.source.source_completion.popup_interacted
        {
            self.source.source_completion.dismiss();
        }
        self.source.source_completion.popup_interacted = false;

        let prev_cursor = egui::TextEdit::load_state(ui.ctx(), latex_id)
            .and_then(|state| state.cursor.char_range());

        if has_focus
            && ui.is_enabled()
            && !self.is_source_pin_picker_open()
            && !self.is_pin_picker_open()
        {
            let keys = source_key_config(self.source.source_completion.open).intercept(
                ui,
                latex_id,
                &mut self.source.source_completion.completion,
            );
            if keys.reopen && !self.source.source_completion.open {
                let caret_chars = self.source.source_completion.caret_chars(
                    ui.ctx(),
                    latex_id,
                    &self.source.latex,
                );
                if let Some(token) = active_token(&self.source.latex, caret_chars, false) {
                    if commands::has_any_suggestion_for_token(&token, true) {
                        self.source.source_completion.open_for(&token);
                    }
                }
            }

            if let Some(direction) = keys::consume_placeholder_nav_key(ui) {
                let caret_chars = self.source.source_completion.caret_chars(
                    ui.ctx(),
                    latex_id,
                    &self.source.latex,
                );
                if let Some(slot_chars) =
                    direction.empty_placeholder(&self.source.latex, caret_chars)
                {
                    let range = keys::set_text_cursor(ui.ctx(), latex_id, slot_chars);
                    self.source.source_completion.last_cursor = Some(range);
                }
            }

            if self.source.source_completion.open {
                self.route_menu_navigation(ui);
                for key in [egui::Key::ArrowDown, egui::Key::ArrowUp] {
                    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key)) {
                        self.handle_source_completion_key(ui.ctx(), key);
                    }
                }
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.source.source_completion.dismiss();
                    self.navigation.menu_navigation.reset();
                } else if keys::consume_enter(ui) {
                    self.accept_source_completion(
                        ui.ctx(),
                        latex_id,
                        self.source.source_completion.selected,
                    );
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
            self.source.source_completion.dismiss();
            return;
        }
        let cursor = egui::TextEdit::load_state(ui.ctx(), latex_id)
            .and_then(|state| state.cursor.char_range());
        let Some(cursor) = cursor.filter(|range| range.is_empty()) else {
            self.source.source_completion.dismiss();
            return;
        };
        let caret_chars = usize::from(cursor.primary.index);
        let should_draw = if changed {
            pre_input.user_edited_text
        } else {
            self.source.source_completion.open
        };
        if let Some((token, candidates)) = should_draw
            .then(|| {
                self.source
                    .source_completion
                    .active_suggestions(&self.source.latex, caret_chars)
            })
            .flatten()
        {
            if changed {
                self.source.source_completion.open_for(&token);
            } else {
                let source = &mut self.source.source_completion;
                let next_owner = token_owner_key(&token);
                if source.token_owner.as_deref() != Some(next_owner.as_str()) {
                    source.selected = 0;
                    source.token_owner = Some(next_owner);
                } else if pre_input.prev_cursor != Some(cursor) {
                    source.selected = source.selected.min(candidates.len() - 1);
                }
            }
            self.draw_source_completion_popup(ui, latex_id, latex_response, &token, &candidates);
        } else if changed || self.source.source_completion.open {
            self.source.source_completion.dismiss();
        }
        if ui.memory(|mem| mem.has_focus(latex_id)) {
            source_key_config(self.source.source_completion.open).lock_focus(ui, latex_id);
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
        let Some(caret) = self.source.source_completion.caret_rect else {
            self.source.source_completion.dismiss();
            return;
        };

        let bounds = crate::ui::popup::caret_popup_bounds(ui);
        let popup_frame = egui::Frame::popup(ui.style());
        let margin = popup_frame.total_margin().sum();
        let width = crate::ui::popup::latex_popup_width(bounds, margin);
        let list_layout = SuggestionListLayout::new(ui, width);
        let item_spacing_y = ui.spacing().item_spacing.y;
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
        let max_inner_height = list_layout.max_height() + item_spacing_y + hint_height;
        let max_height = max_inner_height + margin.y;
        let ppp = ui.ctx().pixels_per_point();
        let (anchor, pivot) = match self.source.source_completion.locked_placement {
            Some((locked_anchor, locked_pivot))
                if self.source.source_completion.locked_token_start == Some(token.start_byte) =>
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
                self.source.source_completion.locked_placement = Some(placement);
                self.source.source_completion.locked_token_start = Some(token.start_byte);
                placement
            }
        };

        let exact_outer_size = egui::Vec2::new(
            width + margin.x,
            list_layout.height(candidates.len()) + item_spacing_y + hint_height + margin.y,
        );
        let top_left = crate::ui::popup::exact_top_left_for_anchor(
            anchor,
            pivot,
            bounds,
            exact_outer_size.x,
            exact_outer_size.y,
            ppp,
        );

        let popup = SuggestionPopup {
            layout: list_layout,
            scroll_id: "source-command-suggestions",
            tokens: self.theme_tokens(ui),
            language: self.persisted.language,
            hint: hint_text,
        };
        let selected = self.source.source_completion.selected;
        let scroll_to_selected = std::mem::take(&mut self.source.source_completion.needs_scroll);
        let output = crate::ui::popup::exact_size_area(
            ui.ctx(),
            egui::Id::unique("source-command-popup"),
            top_left,
            exact_outer_size,
        )
        .show(ui.ctx(), |ui| {
            popup_frame
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_max_width(width);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    popup.draw(ui, candidates, selected, scroll_to_selected)
                })
                .inner
        });

        #[cfg(test)]
        {
            self.source.source_completion.popup_rect = Some(output.response.rect);
        }
        self.source.source_completion.last_frame = Some(ui.ctx().cumulative_frame_nr());

        if let PopupOutcome::Accept(index) = output.inner {
            self.accept_source_completion(ui.ctx(), latex_id, index);
            ui.memory_mut(|mem| mem.request_focus(latex_id));
            self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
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
            self.source.source_completion.popup_interacted = true;
            ui.memory_mut(|mem| mem.request_focus(latex_id));
            self.navigation.pending_focus_restore = Some(StartupFocus::Latex);
        } else {
            self.source.source_completion.popup_interacted = false;
            let latex_has_focus =
                latex_response.has_focus() || ui.memory(|mem| mem.has_focus(latex_id));
            if !latex_has_focus
                || (output.response.clicked_elsewhere() && !latex_response.clicked())
            {
                self.source.source_completion.dismiss();
                self.navigation.menu_navigation.reset();
            }
        }
    }

    fn accept_source_completion(&mut self, ctx: &egui::Context, latex_id: egui::Id, index: usize) {
        let caret_chars =
            self.source
                .source_completion
                .caret_chars(ctx, latex_id, &self.source.latex);
        let Some((token, candidates)) = self
            .source
            .source_completion
            .active_suggestions(&self.source.latex, caret_chars)
        else {
            self.source.source_completion.dismiss();
            self.navigation.menu_navigation.reset();
            return;
        };
        let command = candidates.get(index).copied().unwrap_or(candidates[0]);
        let expansion = commands::expand_command_for_replace(
            command,
            false,
            &self.source.latex[token.replace_end_byte..],
        );
        let before = self.source.latex.clone();
        let mut state = egui::TextEdit::load_state(ctx, latex_id).unwrap_or_default();
        let before_cursor = state
            .cursor
            .char_range()
            .or(self.source.source_completion.last_cursor)
            .unwrap_or_else(|| CCursorRange::one(CCursor::new(caret_chars)));
        let prefix_chars = self.source.latex[..token.start_byte].chars().count();
        self.source
            .latex
            .replace_range(token.start_byte..token.replace_end_byte, &expansion.text);
        let after_cursor =
            CCursorRange::one(CCursor::new(prefix_chars + expansion.cursor_char_offset));
        if before != self.source.latex {
            let mut undoer = state.undoer();
            undoer.add_undo(&(before_cursor, before));
            undoer.add_undo(&(after_cursor, self.source.latex.clone()));
            state.set_undoer(undoer);
        }
        state.cursor.set_char_range(Some(after_cursor));
        state.store(ctx, latex_id);
        self.mark_source_changed(Instant::now());
        self.source.source_completion.dismiss();
        self.source.source_completion.last_cursor = Some(after_cursor);
        self.navigation.menu_navigation.reset();
    }
}

struct CachedSourceCaret {
    cursor: CCursor,
    galley_pos: Pos2,
    viewport: Rect,
    font_pt: f32,
    galley: Weak<egui::Galley>,
}

fn source_key_config(open: bool) -> CompletionKeyConfig {
    CompletionKeyConfig {
        lock_horizontal_arrows: false,
        lock_menu_keys: open,
    }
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
