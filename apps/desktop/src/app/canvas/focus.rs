//! Canvas focus behavior.

use super::*;
use crate::app::AppTab;

impl App {
    /// Returns whether the canvas caret should be painted on this frame and schedules blink wakes.
    pub(in crate::app) fn is_canvas_caret_visible(&mut self, ui: &egui::Ui) -> bool {
        let active = ui.input(|input| {
            input.focused
                && input.viewport().minimized != Some(true)
                && input.viewport().occluded != Some(true)
        });
        if !active || self.is_pin_picker_open() || self.has_pin_removal_confirmation() {
            self.canvas_input.caret_blink = None;
            return false;
        }
        let style = ui.visuals().text_cursor.clone();
        if !style.blink {
            self.canvas_input.caret_blink = None;
            return true;
        }
        let now = ui.input(|input| input.time);
        let caret = self.document.editor.caret();
        let revision = self.document.editor.revision();
        let command_len = self
            .canvas_input
            .command_input
            .as_ref()
            .map_or(0, |input| input.name.len() + 1);
        let start = match self.canvas_input.caret_blink {
            Some((prev_caret, prev_rev, prev_cmd, start))
                if prev_caret == caret && prev_rev == revision && prev_cmd == command_len =>
            {
                start
            }
            _ => {
                self.canvas_input.caret_blink = Some((caret, revision, command_len, now));
                now
            }
        };
        let on = f64::from(style.on_duration.max(0.05));
        let off = f64::from(style.off_duration.max(0.05));
        let period = on + off;
        let elapsed = (now - start).max(0.0);
        let phase = elapsed % period;
        let visible = phase < on;
        let next_toggle = if visible { on - phase } else { period - phase };
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(next_toggle.max(0.01)));
        visible
    }

    /// Routes source-box paste before canvas keyboard dispatch can consume the clipboard.
    pub(in crate::app) fn route_source_paste(&mut self, ui: &egui::Ui) {
        if self.navigation.tab != AppTab::Editor
            || !ui.is_enabled()
            || self.office.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_ui.shortcut_conflict.is_some()
            || self.office.busy
            || self.has_pin_removal_confirmation()
        {
            return;
        }
        if !ui.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Paste(_)))
        }) {
            return;
        }
        let source_id = Self::editor_focus_id(StartupFocus::Latex);
        let source_focused = ui.memory(|memory| memory.has_focus(source_id));
        let source_hovered = ui.ctx().read_response(source_id).is_some_and(|response| {
            ui.input(|input| input.pointer.hover_pos())
                .is_some_and(|position| {
                    response.rect.contains(position)
                        && ui.ctx().layer_id_at(position) == Some(response.layer_id)
                })
        });
        if source_focused || source_hovered {
            self.dismiss_pin_navigation();
            self.dismiss_command_input();
            self.navigation.pending_focus_restore = None;
            self.navigation.active_editor_focus = StartupFocus::Latex;
            ui.memory_mut(|memory| memory.request_focus(source_id));
        }
    }

    /// Synchronizes keyboard focus tracking between the visual canvas and LaTeX source box.
    pub(in crate::app) fn sync_editor_focus(&mut self, ui: &mut egui::Ui) {
        if self.navigation.tab != AppTab::Editor || !ui.is_enabled() {
            return;
        }
        let canvas_id = Self::editor_focus_id(StartupFocus::Canvas);
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        let (has_canvas, has_latex) =
            ui.memory(|mem| (mem.has_focus(canvas_id), mem.has_focus(latex_id)));
        if let Some(target) = self.navigation.pending_focus_restore.take() {
            if has_canvas {
                self.navigation.active_editor_focus = StartupFocus::Canvas;
            } else if has_latex {
                self.navigation.active_editor_focus = StartupFocus::Latex;
                self.dismiss_command_input();
            } else {
                ui.memory_mut(|mem| mem.request_focus(Self::editor_focus_id(target)));
                self.navigation.active_editor_focus = target;
            }
        } else if has_canvas {
            self.navigation.active_editor_focus = StartupFocus::Canvas;
        } else if has_latex {
            self.navigation.active_editor_focus = StartupFocus::Latex;
            self.dismiss_command_input();
        }
    }

    /// Returns the deterministic `egui::Id` associated with `target`'s editor widget.
    pub(in crate::app) fn editor_focus_id(target: StartupFocus) -> egui::Id {
        match target {
            StartupFocus::Canvas => egui::Id::unique("equation-canvas"),
            StartupFocus::Latex => egui::Id::unique("latex-source"),
        }
    }
}
