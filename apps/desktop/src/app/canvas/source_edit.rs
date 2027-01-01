//! Source draft synchronization and debounced background parsing.

use crate::{app::App, commands, Event};
use eframe::egui;
use eqntide::MathNode;
use eqntide_editor::Editor;
use std::time::{Duration, Instant};

impl App {
    /// Applies the latest parse while retaining draft text and cursor position.
    pub(in crate::app) fn handle_latex_event(
        &mut self,
        generation: u64,
        result: Result<MathNode, String>,
    ) {
        if self.source.latex_parsing == Some(generation) {
            self.source.latex_parsing = None;
        }
        if generation != self.source.latex_generation || !self.source.draft_dirty {
            return;
        }
        match result {
            Ok(math) => {
                self.apply_parsed_latex_event(&math);
                // Keep the user's source, spacing and cursor position while typing.
                self.source.draft_dirty = false;
                self.source.latex_error = None;
            }
            Err(error) => {
                self.document
                    .editor
                    .set_invalid_draft(self.source.latex.clone(), error.clone());
                self.source.latex_error = Some(error);
            }
        }
    }

    /// Pops a ready debounced LaTeX parse job when the typing deadline has elapsed.
    pub(in crate::app) fn take_latex_request(&mut self, now: Instant) -> Option<(u64, String)> {
        if !self.source.draft_dirty
            || self.source.latex_parsing.is_some()
            || now < self.source.latex_deadline?
        {
            return None;
        }
        self.source.latex_deadline = None;
        self.source.latex_parsing = Some(self.source.latex_generation);
        Some((self.source.latex_generation, self.source.latex.clone()))
    }

    /// Validates and parses desktop LaTeX source into an editable [`MathNode`] tree.
    pub(in crate::app) fn parse_desktop_latex(source: &str) -> Result<MathNode, String> {
        if source.trim().is_empty() {
            return Ok(MathNode::new("math"));
        }
        commands::validate_desktop_latex(source)?;
        let math = eqntide::latex::parse_latex_to_mathml(source).map_err(|err| err.to_string())?;
        Editor::try_new(&math).map(|_| math).map_err(str::to_owned)
    }

    /// Keep source scopes when inserting a completed command or pasted equation.
    pub(in crate::app) fn insert_canvas_latex(&mut self, source: &str) -> Result<(), String> {
        commands::validate_desktop_latex(source)?;
        let parsed =
            eqntide::latex::parse_latex_with_scopes(source).map_err(|error| error.to_string())?;
        self.document
            .editor
            .insert_parsed(&parsed)
            .map_err(str::to_owned)
    }

    /// Spawns a background LaTeX parse thread once the debounce window expires.
    pub(in crate::app) fn request_latex_parse(&mut self, ctx: &egui::Context) {
        if self.is_source_pin_picker_open() {
            return;
        }
        let now = Instant::now();
        if let Some((generation, source)) = self.take_latex_request(now) {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let result = Self::parse_desktop_latex(&source);
                let _ = tx.send(Event::Latex(generation, result));
            });
        }
        if let Some(deadline) = self
            .source
            .latex_deadline
            .filter(|_| self.source.latex_parsing.is_none())
        {
            ctx.request_repaint_after(deadline.saturating_duration_since(now));
        }
    }

    /// Marks the LaTeX source box as having unparsed edits and schedules a debounced parse.
    pub(in crate::app) fn mark_source_changed(&mut self, now: Instant) {
        self.clear_source_pin_error();
        self.dismiss_command_input();
        self.canvas_input.latex_groups.clear();
        self.canvas_input.expects_latex_group = false;
        self.document.editor.set_draft(self.source.latex.clone());
        self.source.draft_dirty = true;
        self.source.latex_generation += 1;
        self.source.latex_deadline = Some(now + Duration::from_millis(180));
        self.source.latex_error = None;
        self.status.clear();
    }

    /// Synchronizes the LaTeX buffer and bumps `render_key` after a visual canvas edit.
    pub(in crate::app) fn mark_canvas_changed(&mut self) {
        self.clear_source_pin_error();
        self.source.source_completion.dismiss();
        self.canvas_render.render_key += 1;
        self.document.editor.clear_draft();
        self.source.latex = self.document.editor.to_latex();
        self.source.draft_dirty = false;
        self.source.latex_generation += 1;
        self.source.latex_deadline = None;
        self.source.latex_error = None;
        self.canvas_input.command_error = None;
        self.status.clear();
    }

    fn apply_parsed_latex_event(&mut self, math: &MathNode) {
        if self.source.latex.trim().is_empty() {
            if self.document.editor.math() != *math {
                self.document.editor.replace(math);
                self.canvas_render.render_key += 1;
            }
            self.document.editor.clear_draft();
            return;
        }
        if let Ok(parsed) = eqntide::latex::parse_latex_with_scopes(&self.source.latex) {
            if parsed.math == *math {
                if self.document.editor.math() != *math {
                    if self.document.editor.replace_from_parsed(&parsed).is_err() {
                        self.document.editor.replace(math);
                        let _ = self.document.editor.try_commit_source(&self.source.latex);
                    }
                    self.canvas_render.render_key += 1;
                } else if self
                    .document
                    .editor
                    .try_commit_source(&self.source.latex)
                    .is_err()
                {
                    let _ = self.document.editor.try_commit_source(&parsed.source);
                }
                self.document.editor.clear_draft();
                return;
            }
        }
        if self.document.editor.math() != *math {
            self.document.editor.replace(math);
            self.canvas_render.render_key += 1;
        }
        let _ = self.document.editor.try_commit_source(&self.source.latex);
        self.document.editor.clear_draft();
    }
}
