//! Theme- and accent-aware keyboard focus ring primitives for desktop controls.

use crate::theme::ThemeTokens;
use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, StrokeKind};

/// Stroke thickness for standard and primary inner keyboard focus rings.
const FOCUS_RING_WIDTH: f32 = 2.0;

/// Outer halo stroke thickness used on accent-filled primary buttons.
const PRIMARY_OUTER_RING_WIDTH: f32 = 1.0;

/// Returns whether keyboard navigation focus rings should currently be painted.
pub(crate) fn is_keyboard_focus_visible(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(focus_visible_id()))
        .unwrap_or(false)
}

/// Updates whether keyboard navigation focus rings should be painted for subsequent frames.
pub(crate) fn set_keyboard_focus_visible(ctx: &egui::Context, visible: bool) {
    ctx.data_mut(|data| data.insert_temp(focus_visible_id(), visible));
}

/// Records or clears the widget ID currently in manual text-editing mode on a numeric control.
pub(crate) fn set_numeric_manual_edit_id(ctx: &egui::Context, id: Option<egui::Id>) {
    ctx.data_mut(|data| {
        if let Some(active) = id {
            data.insert_temp(numeric_manual_edit_id(), active);
        } else {
            data.remove::<egui::Id>(numeric_manual_edit_id());
        }
    });
}

/// Returns whether a numeric slider or `DragValue` currently holds focus in manual text-edit mode.
pub(crate) fn is_numeric_manual_edit_active(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<egui::Id>(numeric_manual_edit_id()))
        .is_some_and(|active_id| ctx.memory(|mem| mem.has_focus(active_id)))
}

/// Stores the active frame [`ThemeTokens`] so stateless UI helpers match adaptive accents.
pub(crate) fn set_frame_tokens(ctx: &egui::Context, tokens: ThemeTokens) {
    ctx.data_mut(|data| data.insert_temp(frame_tokens_id(), tokens));
}

/// Resolves the active frame [`ThemeTokens`], falling back to the current dark-mode palette.
pub(crate) fn resolve_tokens(ui: &egui::Ui) -> ThemeTokens {
    ui.ctx()
        .data(|data| data.get_temp::<ThemeTokens>(frame_tokens_id()))
        .filter(|cached| cached.dark_mode == ui.visuals().dark_mode)
        .unwrap_or_else(|| ThemeTokens::for_mode(ui.visuals().dark_mode))
}

/// Returns the primary focus ring color for standard (`false`) or accent-filled primary (`true`) controls.
pub(crate) fn focus_ring_color(tokens: ThemeTokens, is_primary: bool) -> Color32 {
    if is_primary {
        tokens.primary_fg
    } else {
        tokens.accent
    }
}

/// Paints a theme-aware focus ring around `rect`.
///
/// Accent-filled primary controls use a high-contrast inner border paired with an outer
/// primary-text border so the ring never blends into `tokens.primary_bg` in Light, Dark,
/// or adaptive Image-background modes.
pub(crate) fn paint_focus_ring(
    ui: &egui::Ui,
    rect: Rect,
    corner_radius: CornerRadius,
    tokens: ThemeTokens,
    is_primary: bool,
) {
    let painter = ui.painter();
    let ring_color = focus_ring_color(tokens, is_primary);
    painter.rect_stroke(
        rect,
        corner_radius,
        Stroke::new(FOCUS_RING_WIDTH, ring_color),
        StrokeKind::Inside,
    );
    if is_primary {
        painter.rect_stroke(
            rect,
            corner_radius,
            Stroke::new(PRIMARY_OUTER_RING_WIDTH, tokens.text_primary),
            StrokeKind::Outside,
        );
    }
}

/// Paints a keyboard focus ring on `response` when it is enabled, focused, and keyboard focus is visible.
pub(crate) fn paint_response_focus_ring(
    ui: &egui::Ui,
    response: &egui::Response,
    corner_radius: CornerRadius,
    tokens: ThemeTokens,
    is_primary: bool,
) {
    if response.enabled() && response.has_focus() && is_keyboard_focus_visible(ui.ctx()) {
        paint_focus_ring(ui, response.rect, corner_radius, tokens, is_primary);
    }
}

fn focus_visible_id() -> egui::Id {
    egui::Id::unique("eqntide-keyboard-focus-visible")
}

fn frame_tokens_id() -> egui::Id {
    egui::Id::unique("eqntide-focus-frame-tokens")
}

fn numeric_manual_edit_id() -> egui::Id {
    egui::Id::unique("eqntide-numeric-manual-edit-id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn relative_luminance(color: Color32) -> f32 {
        fn linear(channel: u8) -> f32 {
            let scaled = channel as f32 / 255.0;
            if scaled <= 0.03928 {
                scaled / 12.92
            } else {
                ((scaled + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    fn contrast_ratio(first: Color32, second: Color32) -> f32 {
        let lum_first = relative_luminance(first);
        let lum_second = relative_luminance(second);
        let (hi, lo) = if lum_first >= lum_second {
            (lum_first, lum_second)
        } else {
            (lum_second, lum_first)
        };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn focus_ring_colors_remain_distinct_and_legible_across_light_dark_and_image_accents() {
        let configs = [
            (false, false, None),
            (true, false, None),
            (false, true, Some([34, 139, 230])),
            (true, true, Some([34, 139, 230])),
            (false, true, Some([245, 215, 66])),
            (true, true, Some([245, 215, 66])),
        ];
        for (dark_mode, has_bg, seed) in configs {
            let tokens =
                ThemeTokens::for_mode_with_background_and_accent(dark_mode, has_bg, 0.81, seed);
            let standard_ring = focus_ring_color(tokens, false);
            assert_eq!(standard_ring, tokens.accent);
            let opaque_panel = ThemeTokens::for_mode_with_accent(dark_mode, seed).panel_bg;
            assert!(contrast_ratio(standard_ring, opaque_panel) >= 3.0);

            let primary_ring = focus_ring_color(tokens, true);
            assert_ne!(primary_ring, tokens.primary_bg);
            assert_ne!(primary_ring, tokens.accent);
            assert!(contrast_ratio(primary_ring, tokens.primary_bg) >= 4.5);
        }
    }

    #[test]
    fn response_focus_ring_paints_only_when_keyboard_focus_is_visible() {
        for dark_mode in [false, true] {
            let tokens = ThemeTokens::for_mode(dark_mode);
            let ctx = egui::Context::default();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(if dark_mode {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            set_frame_tokens(&ctx, tokens);

            let mut button_id = egui::Id::NULL;
            let mut init_out = ctx.run_ui(egui::RawInput::default(), |ui| {
                button_id = ui.button("Action").id;
            });
            init_out.textures_delta.clear();

            ctx.memory_mut(|mem| mem.request_focus(button_id));
            set_keyboard_focus_visible(&ctx, false);
            let mut hidden_out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let resp = ui.button("Action");
                paint_response_focus_ring(ui, &resp, theme::CONTROL_CORNER_RADIUS, tokens, false);
            });
            hidden_out.textures_delta.clear();
            assert!(!hidden_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(shape)
                    if shape.stroke.width == FOCUS_RING_WIDTH && shape.stroke.color == tokens.accent
            )));

            set_keyboard_focus_visible(&ctx, true);
            let mut visible_out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let resp = ui.button("Action");
                paint_response_focus_ring(ui, &resp, theme::CONTROL_CORNER_RADIUS, tokens, false);
            });
            visible_out.textures_delta.clear();
            assert!(visible_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(shape)
                    if shape.stroke.width == FOCUS_RING_WIDTH && shape.stroke.color == tokens.accent
            )));
        }
    }
}
