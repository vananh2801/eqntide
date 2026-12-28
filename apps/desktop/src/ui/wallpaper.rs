//! Cover-crop geometry for wallpaper previews and native background painters.

use eframe::egui::{Pos2, Vec2};

/// Returns the UV origin and span for a centered image filling the viewport.
pub(crate) fn cover_crop(viewport: Vec2, image: Vec2) -> (Pos2, Vec2) {
    if viewport.x <= 0.0 || viewport.y <= 0.0 || image.x <= 0.0 || image.y <= 0.0 {
        return (Pos2::ZERO, Vec2::splat(1.0));
    }

    let view_aspect = viewport.x / viewport.y;
    let image_aspect = image.x / image.y;
    let span = if image_aspect > view_aspect {
        Vec2::new(view_aspect / image_aspect, 1.0)
    } else {
        Vec2::new(1.0, image_aspect / view_aspect)
    };
    (Pos2::ZERO + (Vec2::splat(1.0) - span) * 0.5, span)
}
