//! Contextual TikZ suggestions, editor key precedence, and popup focus ownership.

use super::{
    catalog::{self, TikzCompletionContext},
    editing,
    scanner::TikzTokenKind,
    view::{dismisses_suggestions, tikz_edit_command},
};
use crate::{
    app::{
        completion::{
            cycle_selection, keys,
            popup::{PopupOutcome, SuggestionListLayout, SuggestionPopup, SuggestionRow},
        },
        keyboard::MenuOwner,
        App,
    },
    i18n::TextKey,
    ui::popup,
};
use eframe::egui::{self, text::CCursorRange, text_edit::TextEditOutput, Event, Key, Modifiers};

use std::sync::Arc;

/// Transient suggestions and input tracking for one TikZ figure.
#[derive(Default)]
pub(super) struct TikzCompletionState {
    /// Whether suggestions are active for the current caret.
    pub(super) open: bool,
    selected: usize,
    needs_scroll: bool,
    locked_placement: Option<LockedPlacement>,
    popup_rect: Option<egui::Rect>,
    ctrl_space_held: bool,
    ime_active: bool,
    query: Option<ActiveQuery>,
    #[cfg(test)]
    pub(super) query_count: usize,
}

impl TikzCompletionState {
    fn open(&mut self) {
        self.open = true;
        self.selected = 0;
        self.needs_scroll = true;
    }

    fn dismiss(&mut self) {
        self.query = None;
        self.open = false;
        self.selected = 0;
        self.needs_scroll = false;
        self.locked_placement = None;
        self.popup_rect = None;
    }

    fn pointer_interacting(&self, ctx: &egui::Context) -> bool {
        self.popup_rect.is_some_and(|rect| {
            ctx.input(|input| {
                (input.pointer.any_pressed()
                    || input.pointer.any_down()
                    || input.pointer.any_released())
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| rect.contains(pos))
            })
        })
    }

    fn update_ime(&mut self, ui: &egui::Ui) -> bool {
        let mut suppress = self.ime_active;
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                        if text.is_empty() {
                            self.ime_active = false;
                        } else {
                            self.ime_active = true;
                            suppress = true;
                        }
                    }
                    Event::Ime(egui::ImeEvent::Commit(_)) => {
                        self.ime_active = false;
                    }
                    Event::Ime(egui::ImeEvent::DeleteSurrounding {
                        before_chars,
                        after_chars,
                    }) if *before_chars > 0 || *after_chars > 0 => {
                        suppress = true;
                    }
                    _ => {}
                }
            }
        });
        suppress
    }
}

/// Input captured before TextEdit consumes it.
#[derive(Default)]
pub(super) struct CompletionInput {
    /// Whether local editing commands may run this frame.
    pub(super) edit_keys: bool,
    allow_popup: bool,
    typed_or_deleted: bool,
}

impl App {
    /// Dismisses suggestions and drops any held menu arrow.
    pub(in crate::app) fn dismiss_tikz_completion(&mut self) {
        if self.tikz.completion.open {
            self.tikz.completion.dismiss();
            self.navigation.menu_navigation.reset_tikz();
        }
    }

    /// Drops suggestion and input tracking when the TikZ editor loses ownership.
    pub(in crate::app) fn reset_tikz_completion(&mut self) {
        self.dismiss_tikz_completion();
        self.tikz.completion = TikzCompletionState::default();
    }

    /// Handles suggestion shortcuts before the code input's local editing commands.
    pub(super) fn prepare_tikz_completion(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        keyboard_available: bool,
    ) -> CompletionInput {
        if !keyboard_available || !ui.input(|input| input.focused) {
            self.reset_tikz_completion();
            return CompletionInput::default();
        }
        if !ui.memory(|mem| mem.has_focus(id)) {
            if self.tikz.completion.pointer_interacting(ui.ctx()) {
                return CompletionInput {
                    allow_popup: true,
                    ..Default::default()
                };
            }
            self.reset_tikz_completion();
            return CompletionInput::default();
        }

        let composing = self.tikz.completion.update_ime(ui);
        let reopen = ui.input_mut(|input| {
            keys::consume_ctrl_space(&mut input.events, &mut self.tikz.completion.ctrl_space_held)
        });
        if composing {
            self.dismiss_tikz_completion();
            ui.input_mut(|input| {
                input.events.retain(|event| {
                    tikz_edit_command(event).is_none()
                        && !matches!(event, Event::Text(text) if text == "\t")
                });
            });
            return CompletionInput::default();
        }

        if ui.input(|input| input.events.iter().any(is_undo_or_redo))
            || self.tikz.preview_clicked
            || self.tikz.save_clicked
            || ui.input(|input| input.events.iter().any(dismisses_suggestions))
        {
            self.dismiss_tikz_completion();
            return CompletionInput {
                edit_keys: true,
                ..Default::default()
            };
        }

        if self.tikz.completion.open
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.dismiss_tikz_completion();
            ui.memory_mut(|mem| mem.request_focus(id));
            return CompletionInput {
                edit_keys: true,
                ..Default::default()
            };
        }

        let jump = ui.input(|input| {
            input
                .events
                .iter()
                .rev()
                .find_map(keys::placeholder_nav_event)
        });
        if let Some(direction) = jump {
            let cursor = self.tikz_completion_cursor(ui.ctx(), id).primary;
            if let Some(slot) =
                direction.empty_placeholder(self.tikz.active_text(), cursor.index.into())
            {
                // Without a destination, let TextEdit perform ordinary word movement.
                keys::consume_placeholder_nav_key(ui);
                keys::set_text_cursor(ui.ctx(), id, slot);
                self.tikz.scroll_to_caret = true;
            }
            self.dismiss_tikz_completion();
            return CompletionInput {
                edit_keys: true,
                ..Default::default()
            };
        }

        if reopen {
            self.tikz.scroll_to_caret = true;
        }
        if self.tikz.completion.open || reopen {
            let cursor = self.tikz_completion_cursor(ui.ctx(), id);
            if let Some(context) = self.tikz_completion_context(cursor) {
                if reopen && !self.tikz.completion.open {
                    self.tikz.completion.open();
                }
                let count = context.candidates.len();
                let owner = MenuOwner::TikzCommand(
                    context.replace_byte_range.start,
                    context.replace_byte_range.end,
                    context.prefix.clone(),
                );
                for key in self.route_tikz_menu_navigation(ui, owner) {
                    cycle_selection(
                        &mut self.tikz.completion.selected,
                        &mut self.tikz.completion.needs_scroll,
                        count,
                        key,
                    );
                }
            } else {
                self.dismiss_tikz_completion();
            }
        }

        CompletionInput {
            edit_keys: true,
            allow_popup: true,
            typed_or_deleted: ui.input(|input| input.events.iter().any(is_direct_edit)),
        }
    }

    /// Updates the popup from the actual edited text and caret position.
    pub(super) fn update_tikz_completion(
        &mut self,
        ui: &mut egui::Ui,
        output: &TextEditOutput,
        viewport: egui::Rect,
        input: CompletionInput,
        text_changed: bool,
    ) {
        let id = output.response.id;
        let popup_pointer = self.tikz.completion.pointer_interacting(ui.ctx());
        if !output.response.enabled() || (!output.response.has_focus() && !popup_pointer) {
            self.reset_tikz_completion();
            return;
        }
        let edited = output.response.changed() && text_changed;
        if input.allow_popup
            && (if edited {
                input.typed_or_deleted
            } else {
                self.tikz.completion.open
            })
        {
            let cursor = editing::editor_cursor(self.tikz.active_text(), &output.state);
            if let Some(context) = self.tikz_completion_context(cursor) {
                if edited
                    || self
                        .tikz
                        .completion
                        .locked_placement
                        .is_some_and(|placement| {
                            placement.token_start != context.replace_byte_range.start
                        })
                {
                    self.tikz.completion.open();
                }
                if output.galley.text() == self.tikz.active_text() {
                    self.draw_tikz_suggestions(ui, output, viewport, cursor, &context);
                } else {
                    // The hint can keep the empty galley for the first keystroke.
                    ui.ctx().request_repaint();
                }
            } else {
                self.dismiss_tikz_completion();
            }
        } else {
            self.dismiss_tikz_completion();
        }

        ui.memory_mut(|mem| {
            mem.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    tab: true,
                    escape: self.tikz.completion.open,
                    vertical_arrows: true,
                    horizontal_arrows: true,
                },
            );
        });
    }

    /// Resolves Enter against the source after earlier edits in the input batch.
    pub(super) fn tikz_suggestion_at_enter(
        &mut self,
        cursor: CCursorRange,
        source_changed: bool,
    ) -> Option<(String, CCursorRange)> {
        if !self.tikz.completion.open {
            return None;
        }
        let selected = if source_changed {
            0
        } else {
            self.tikz.completion.selected
        };
        let context = self.tikz_completion_context(cursor);
        self.dismiss_tikz_completion();
        let context = context?;
        let index = selected.min(context.candidates.len() - 1);
        Some(self.complete_tikz_token(&context, index))
    }

    fn complete_tikz_token(
        &mut self,
        context: &TikzCompletionContext,
        index: usize,
    ) -> (String, CCursorRange) {
        let (after, cursor) = suggestion_replacement(self.tikz.active_text(), context, index);
        let item = &context.candidates[index];
        if matches!(item.match_text.as_ref(), r"\begin" | r"\end")
            && after.chars().nth(cursor.primary.index.into()) == Some('}')
        {
            self.tikz.completion.open();
        }
        if context.kind == TikzTokenKind::Environment {
            if let Some(aligned) = editing::align_typed_closer(&after, cursor) {
                return aligned;
            }
        }
        (after, cursor)
    }

    fn tikz_completion_cursor(&self, ctx: &egui::Context, id: egui::Id) -> CCursorRange {
        let state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        editing::editor_cursor(self.tikz.active_text(), &state)
    }

    fn tikz_completion_context(
        &mut self,
        cursor: CCursorRange,
    ) -> Option<Arc<TikzCompletionContext>> {
        if !cursor.is_empty() {
            self.tikz.completion.query = None;
            return None;
        }
        self.sync_tikz_vocab();
        let is_template = self.tikz.is_editing_template();
        let vocab_generation = self.tikz.vocab.generation();
        let active_text = self
            .tikz
            .template_draft
            .as_deref()
            .unwrap_or(&self.tikz.source.code);
        let _ = self.tikz.layout.analysis(active_text);
        let key = (
            is_template,
            self.tikz.layout.revision(),
            (cursor.primary.index.into(), cursor.secondary.index.into()),
            vocab_generation,
        );
        if let Some(query) = &self.tikz.completion.query {
            if query.key == key {
                return Some(Arc::clone(&query.context));
            }
        }
        #[cfg(test)]
        {
            self.tikz.completion.query_count += 1;
        }
        let context = catalog::resolve_scanned_completion_with_extra(
            active_text,
            self.tikz.layout.analysis(active_text),
            key.2 .0,
            self.tikz.vocab.extra(),
        )
        .filter(|context| !context.candidates.is_empty())
        .map(Arc::new)?;
        self.tikz.completion.query = Some(ActiveQuery {
            key,
            context: Arc::clone(&context),
        });
        Some(context)
    }

    fn accept_tikz_suggestion(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        context: &TikzCompletionContext,
        index: usize,
    ) {
        self.dismiss_tikz_completion();
        let (after, cursor) = self.complete_tikz_token(context, index);
        let buffer = self.tikz.active_text_mut();
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        editing::apply_single_step_edit(buffer, &mut state, after, cursor);
        state.store(ctx, id);
        self.tikz.scroll_to_caret = true;
        ctx.memory_mut(|mem| mem.request_focus(id));
        ctx.request_repaint();
    }

    fn draw_tikz_suggestions(
        &mut self,
        ui: &mut egui::Ui,
        editor: &TextEditOutput,
        viewport: egui::Rect,
        cursor: CCursorRange,
        context: &TikzCompletionContext,
    ) {
        let hint = self.tr(TextKey::TikzCompletionHint);
        let tokens = self.theme_tokens(ui);
        let frame = egui::Frame::popup(ui.style());
        let margin = frame.total_margin().sum();
        let bounds = popup::caret_popup_bounds(ui);
        let width = popup::latex_popup_width(bounds, margin);
        let list = SuggestionListLayout::new(ui, width);
        let hint_height = egui::WidgetText::from(egui::RichText::new(hint).weak())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                width,
                egui::TextStyle::Body,
            )
            .size()
            .y;
        let footer_height = ui.spacing().item_spacing.y + hint_height;
        let max_inner_height = list.max_height() + footer_height;
        let scale = ui.ctx().pixels_per_point();
        let state = &mut self.tikz.completion;
        let token_start = context.replace_byte_range.start;
        let caret = popup::text_edit_caret_rect(editor, cursor.primary, viewport);
        if caret.height() <= 0.0 {
            // Let a newly edited line scroll into view, but never leave a detached popup.
            if state.locked_placement.is_some() {
                self.dismiss_tikz_completion();
            }
            return;
        }
        let placement = state
            .locked_placement
            .filter(|placement| {
                placement.token_start == token_start && placement.row_y == caret.top()
            })
            .unwrap_or_else(|| {
                let (anchor, pivot) =
                    popup::caret_popup_position(ui, caret, width, max_inner_height);
                LockedPlacement {
                    row_y: caret.top(),
                    token_start,
                    anchor,
                    pivot,
                }
            });
        state.locked_placement = Some(placement);
        let anchor = popup::clamp_locked_placement(
            placement.anchor,
            placement.pivot,
            bounds,
            width,
            max_inner_height + margin.y,
            margin,
            scale,
        );
        let count = context.candidates.len();
        let size = egui::vec2(width, list.height(count) + footer_height) + margin;
        let top_left = popup::exact_top_left_for_anchor(
            anchor,
            placement.pivot,
            bounds,
            size.x,
            size.y,
            scale,
        );
        let popup = SuggestionPopup {
            layout: list,
            scroll_id: "tikz-command-suggestions",
            tokens,
            language: self.persisted.language,
            hint,
        };
        let selected = state.selected.min(count - 1);
        let scroll_to_selected = std::mem::take(&mut state.needs_scroll);
        let output = popup::exact_size_area(
            ui.ctx(),
            egui::Id::unique("tikz-command-popup"),
            top_left,
            size,
        )
        .show(ui.ctx(), |ui| {
            frame
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_max_width(width);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    popup.draw_rows(ui, count, selected, scroll_to_selected, |index| {
                        SuggestionRow {
                            primary: &context.candidates[index].display_title,
                            secondary: "",
                        }
                    })
                })
                .inner
        });

        state.popup_rect = Some(output.response.rect);
        let id = editor.response.id;
        if let PopupOutcome::Accept(index) = output.inner {
            self.accept_tikz_suggestion(ui.ctx(), id, context, index);
        } else if state.pointer_interacting(ui.ctx()) {
            ui.memory_mut(|mem| mem.request_focus(id));
        } else if !editor.response.has_focus()
            || (output.response.clicked_elsewhere() && !editor.response.clicked())
        {
            self.reset_tikz_completion();
        }
    }
}

struct ActiveQuery {
    key: (bool, u64, (usize, usize), u64),
    context: Arc<TikzCompletionContext>,
}

#[derive(Clone, Copy)]
struct LockedPlacement {
    row_y: f32,
    token_start: usize,
    anchor: egui::Pos2,
    pivot: egui::Align2,
}

fn suggestion_replacement(
    code: &str,
    context: &TikzCompletionContext,
    index: usize,
) -> (String, CCursorRange) {
    let edit = catalog::build_completion_edit(code, context, &context.candidates[index]);
    let mut after = code.to_owned();
    after.replace_range(edit.replace_byte_range, &edit.replacement);
    let cursor = CCursorRange::one(egui::text::CCursor::new(edit.caret_char));
    (after, cursor)
}

fn is_direct_edit(event: &Event) -> bool {
    match event {
        Event::Text(_) => true,
        Event::Ime(egui::ImeEvent::Commit(text)) => !text.is_empty(),
        Event::Key {
            key: Key::Backspace | Key::Delete,
            pressed: true,
            ..
        } => true,
        _ => false,
    }
}

fn is_undo_or_redo(event: &Event) -> bool {
    matches!(event, Event::Key { key: Key::Z | Key::Y, pressed: true, modifiers, .. } if modifiers.command)
}

#[cfg(test)]
mod tests;
