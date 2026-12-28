//! Transient Text/Math mode feedback, lifetime, and passive caret-anchored painting.

use super::*;
use crate::app::AppTab;

const FADE_IN: f64 = 0.080;
const HOLD_END: f64 = 0.780;
const LIFETIME: f64 = 0.900;

/// Ephemeral mode baseline and notification clock, independent of document history.
#[derive(Default)]
pub(in crate::app) struct ModePopupState {
    previous_text: Option<bool>,
    started: Option<f64>,
    anchor: Option<(Caret, u64)>,
    rect: Option<Rect>,
}

impl ModePopupState {
    /// Discards feedback and establishes a silent baseline on the next observation.
    pub(in crate::app) fn reset(&mut self) {
        *self = Self::default();
    }

    fn observe(&mut self, text: bool, now: f64) -> bool {
        let changed = self.previous_text.is_some_and(|previous| previous != text);
        if changed {
            self.started = Some(now);
            self.anchor = None;
            self.rect = None;
        }
        self.previous_text = Some(text);
        changed
    }

    fn presentation(&mut self, now: f64) -> Option<(&'static str, f32, Duration)> {
        let elapsed = (now - self.started?).max(0.0);
        if elapsed >= LIFETIME {
            self.started = None;
            self.anchor = None;
            self.rect = None;
            return None;
        }
        let (opacity, delay) = if elapsed < FADE_IN {
            (elapsed / FADE_IN, 0.0)
        } else if elapsed < HOLD_END {
            (1.0, HOLD_END - elapsed)
        } else {
            ((LIFETIME - elapsed) / (LIFETIME - HOLD_END), 0.0)
        };
        Some((
            if self.previous_text? { "Text" } else { "Math" },
            opacity as f32,
            Duration::from_secs_f64(delay),
        ))
    }
}

impl App {
    /// Clears feedback when the canvas is inactive, including frames that skip canvas drawing.
    pub(in crate::app) fn reset_mode_popup_if_inactive(&mut self, ui: &egui::Ui) {
        if !self.can_show_mode_popup(ui) {
            self.canvas_input.mode_popup.reset();
        }
    }

    /// Paints feedback at a fixed position captured when the input mode changes.
    pub(in crate::app) fn draw_mode_popup(&mut self, ui: &egui::Ui, origin: Pos2, scale: f32) {
        if !self.can_show_mode_popup(ui) {
            self.canvas_input.mode_popup.reset();
            return;
        }
        let now = ui.input(|input| input.time);
        if self
            .canvas_input
            .mode_popup
            .observe(self.is_caret_in_text(), now)
        {
            self.canvas_input.mode_popup.anchor = Some((
                self.document.editor.caret(),
                self.document.editor.revision(),
            ));
        }
        let Some((label, opacity, delay)) = self.canvas_input.mode_popup.presentation(now) else {
            return;
        };
        let label = self.tr(if label == "Text" {
            crate::i18n::TextKey::CanvasModeText
        } else {
            crate::i18n::TextKey::CanvasModeMath
        });
        ui.ctx().request_repaint_after(delay);
        if self.canvas_render.requested_key != self.canvas_render.render_key {
            return;
        }
        let Some(caret) = self.caret_rect(origin, scale) else {
            return;
        };
        let tokens = crate::theme::ThemeTokens::for_mode_with_accent(
            ui.visuals().dark_mode,
            self.active_accent_seed(),
        );
        let mut painter = ui.painter().clone();
        let galley = painter.layout_no_wrap(
            label.into(),
            egui::FontId::proportional(theme::UI_FONT_SIZE),
            tokens.text_primary,
        );
        let preedit = (!self.canvas_input.ime.is_empty()).then(|| {
            let galley = painter.layout_no_wrap(
                self.canvas_input.ime.clone(),
                egui::FontId::proportional(18.0),
                tokens.text_primary,
            );
            Rect::from_min_size(caret.right_bottom(), galley.size())
        });
        let padding = Vec2::new(theme::SPACE_MD, theme::SPACE_XS);
        if self.canvas_input.mode_popup.rect.is_none()
            && self.canvas_input.mode_popup.anchor
                == Some((
                    self.document.editor.caret(),
                    self.document.editor.revision(),
                ))
        {
            self.canvas_input.mode_popup.rect = mode_popup_rect(
                caret,
                galley.size() + 2.0 * padding,
                ui.clip_rect(),
                preedit,
            );
        }
        let Some(rect) = self.canvas_input.mode_popup.rect else {
            return;
        };
        if !ui.clip_rect().intersects(caret)
            || preedit.is_some_and(|bounds| bounds.intersects(rect))
        {
            return;
        }
        painter.multiply_opacity(opacity);
        let shadow = egui::epaint::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: egui::Color32::from_black_alpha(if ui.visuals().dark_mode { 60 } else { 24 }),
        };
        painter.add(shadow.as_shape(rect, theme::COMPACT_CORNER_RADIUS));
        painter.rect_filled(rect, theme::COMPACT_CORNER_RADIUS, tokens.control_bg);
        painter.galley(rect.min + padding, galley, tokens.text_primary);
    }

    fn can_show_mode_popup(&self, ui: &egui::Ui) -> bool {
        self.navigation.tab == AppTab::Editor
            && ui.is_enabled()
            && !self.source.draft_dirty
            && !self.office.busy
            && self.office.pending.is_none()
            && self.matrix_dialog.is_none()
            && self.shortcut_ui.shortcut_conflict.is_none()
            && self.canvas_input.command_input.is_none()
            && ui.input(|input| input.focused)
            && ui.memory(|memory| memory.has_focus(Self::editor_focus_id(StartupFocus::Canvas)))
    }
}

fn mode_popup_rect(caret: Rect, size: Vec2, viewport: Rect, preedit: Option<Rect>) -> Option<Rect> {
    if !viewport.is_positive() || !viewport.intersects(caret) {
        return None;
    }
    let left = (caret.center().x - size.x / 2.0).clamp(
        viewport.left(),
        (viewport.right() - size.x).max(viewport.left()),
    );
    let below = caret.bottom() + theme::SPACE_MD;
    let above = caret.top() - theme::SPACE_MD - size.y;
    for top in [below, above] {
        let rect = Rect::from_min_size(Pos2::new(left, top), size);
        if viewport.contains_rect(rect) && !preedit.is_some_and(|bounds| bounds.intersects(rect)) {
            return Some(rect);
        }
    }
    let top = below.clamp(
        viewport.top(),
        (viewport.bottom() - size.y).max(viewport.top()),
    );
    let rect = Rect::from_min_size(Pos2::new(left, top), size);
    (!preedit.is_some_and(|bounds| bounds.intersects(rect))).then_some(rect)
}

#[cfg(test)]
mod tests;
