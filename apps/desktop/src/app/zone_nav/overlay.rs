//! Foreground numbered zone overlay badge renderer.

use super::state::ZoneSnapshot;
use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

/// Active red badge fill color in Light mode.
pub(in crate::app) const ACTIVE_BADGE_BG_LIGHT: Color32 = Color32::from_rgb(214, 48, 49);

/// Active red badge fill color in Dark mode.
pub(in crate::app) const ACTIVE_BADGE_BG_DARK: Color32 = Color32::from_rgb(235, 77, 75);

const BADGE_SIZE: f32 = 22.0;
const BADGE_INSET: f32 = 6.0;
const VIEWPORT_MARGIN: f32 = 4.0;
const BADGE_FONT_SIZE: f32 = 12.5;

/// Renders numbered `1..=N` zone badges on [`egui::Order::Foreground`] without intercepting clicks.
pub(super) fn draw_overlay(
    ctx: &egui::Context,
    snapshot: &ZoneSnapshot,
    selected_index: usize,
    tokens: ThemeTokens,
) {
    if snapshot.zones.is_empty() {
        return;
    }
    let screen = ctx.content_rect();
    let active_fill = if tokens.dark_mode {
        ACTIVE_BADGE_BG_DARK
    } else {
        ACTIVE_BADGE_BG_LIGHT
    };
    let inactive_fill = tokens.card_bg.to_opaque();
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("zone-nav-overlay"),
        ))
        .with_clip_rect(screen);
    let font = egui::FontId::new(BADGE_FONT_SIZE, theme::ui_medium_family());
    for (idx, zone) in snapshot.zones.iter().enumerate() {
        if !zone.rect.is_positive() {
            continue;
        }
        let is_active = idx == selected_index;
        let max_x =
            (screen.right() - BADGE_SIZE - VIEWPORT_MARGIN).max(screen.left() + VIEWPORT_MARGIN);
        let max_y =
            (screen.bottom() - BADGE_SIZE - VIEWPORT_MARGIN).max(screen.top() + VIEWPORT_MARGIN);
        let badge_pos = Pos2::new(
            (zone.rect.left() + BADGE_INSET).clamp(screen.left() + VIEWPORT_MARGIN, max_x),
            (zone.rect.top() + BADGE_INSET).clamp(screen.top() + VIEWPORT_MARGIN, max_y),
        );
        let badge_rect = Rect::from_min_size(badge_pos, Vec2::splat(BADGE_SIZE));
        let (fill, border, text_color) = if is_active {
            (
                active_fill,
                Stroke::new(1.5, Color32::WHITE),
                Color32::WHITE,
            )
        } else {
            (
                inactive_fill,
                Stroke::new(1.0, tokens.border_hover),
                tokens.text_primary,
            )
        };
        painter.rect(
            badge_rect,
            CornerRadius::same(theme::RADIUS_CONTROL),
            fill,
            border,
            egui::StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            zone.number.to_string(),
            font.clone(),
            text_color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        zone_nav::{state::ZoneRegistry, ZoneKind},
        AppTab,
    };

    #[test]
    fn overlay_renders_red_active_badge_and_neutral_badges_in_light_and_dark() {
        for dark_mode in [false, true] {
            let ctx = egui::Context::default();
            crate::app::gpu::register_fonts(&ctx);
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(if dark_mode {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            let tokens = ThemeTokens::for_mode(dark_mode);
            let mut reg = ZoneRegistry::default();
            reg.register_rect(
                ZoneKind::Sidebar,
                Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(200.0, 400.0)),
            );
            reg.register_rect(
                ZoneKind::Palette,
                Rect::from_min_size(Pos2::new(200.0, 0.0), Vec2::new(600.0, 120.0)),
            );
            let snapshot = reg.finish(AppTab::Editor);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                    ..Default::default()
                },
                |ui| draw_overlay(ui.ctx(), &snapshot, 1, tokens),
            );
            output.textures_delta.clear();

            let expected_red = if dark_mode {
                ACTIVE_BADGE_BG_DARK
            } else {
                ACTIVE_BADGE_BG_LIGHT
            };
            assert!(output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == expected_red)
            }));
            assert!(output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == tokens.card_bg.to_opaque())
            }));
            assert!(output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "1")
            }));
            assert!(output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "2")
            }));
        }
    }
}
