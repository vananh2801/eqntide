//! Separators and drop target geometry for themed surfaces.

use crate::theme::ThemeTokens;
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};

const STATUS_SEPARATOR_HEIGHT: f32 = 20.0;

/// Renders a section separator line using the active theme border token without adding borders to disabled widgets.
pub(crate) fn section_separator(ui: &mut egui::Ui, tokens: ThemeTokens) {
    let prev_stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    ui.separator();
    ui.visuals_mut().widgets.noninteractive.bg_stroke = prev_stroke;
}

/// Builds the shared rounded dashed outline for desktop drop targets.
pub(crate) fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut points = Vec::with_capacity(37);
    for (center, start) in [
        (
            rect.right_top() + Vec2::new(-radius, radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (rect.right_bottom() - Vec2::splat(radius), 0.0),
        (
            rect.left_bottom() + Vec2::new(radius, -radius),
            std::f32::consts::FRAC_PI_2,
        ),
        (rect.left_top() + Vec2::splat(radius), std::f32::consts::PI),
    ] {
        for index in 0..=8 {
            let angle = start + index as f32 * std::f32::consts::FRAC_PI_2 / 8.0;
            points.push(center + radius * Vec2::angled(angle));
        }
    }
    points.push(points[0]);
    points
}

/// Separates adjacent groups in a horizontal row.
pub(crate) fn vertical_separator(ui: &mut egui::Ui, tokens: ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(1.0, STATUS_SEPARATOR_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0, tokens.border),
    );
}
