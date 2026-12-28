//! Glyph measurement, outline extraction, and raster drawing.

use super::*;

impl Fonts {
    pub fn advance(&self, style: MathStyle, ch: char, em_px: f32) -> f32 {
        self.advance_styled(style, ch, em_px, 0)
    }

    pub fn advance_styled(&self, style: MathStyle, ch: char, em_px: f32, ssty: u8) -> f32 {
        if ch == '△' {
            return em_px * 844.0 / 1000.0;
        }
        let (font, id) = self.pick_styled(style, ch, ssty);
        let advance_unscaled = GlyphMetrics::new(font, Size::unscaled(), LocationRef::default())
            .advance_width(id)
            .unwrap_or(0.0);
        advance_unscaled * em_px / Self::units_per_em(font)
    }

    pub fn ink(&self, style: MathStyle, ch: char, em_px: f32) -> (f32, f32) {
        self.ink_styled(style, ch, em_px, 0)
    }

    pub fn ink_styled(&self, style: MathStyle, ch: char, em_px: f32, ssty: u8) -> (f32, f32) {
        if ch == '△' {
            return ((em_px * 662.0 / 1000.0).ceil(), 0.0);
        }
        let (font, id) = self.pick_styled(style, ch, ssty);
        match Self::glyph_px_bounds(font, id, em_px, 0.0, 0.0) {
            Some((_, min_y, _, max_y)) => ((-min_y).max(0.0), max_y.max(0.0)),
            None => (0.0, 0.0),
        }
    }

    pub fn ink_x(&self, style: MathStyle, ch: char, em_px: f32) -> (f32, f32) {
        self.ink_x_styled(style, ch, em_px, 0)
    }

    pub fn ink_x_styled(&self, style: MathStyle, ch: char, em_px: f32, ssty: u8) -> (f32, f32) {
        if ch == '△' {
            return (
                (em_px * 40.0 / 1000.0).floor(),
                (em_px * 804.0 / 1000.0).ceil(),
            );
        }
        let (font, id) = self.pick_styled(style, ch, ssty);
        match Self::glyph_px_bounds(font, id, em_px, 0.0, 0.0) {
            Some((min_x, _, max_x, _)) => (min_x, max_x),
            None => (0.0, 0.0),
        }
    }

    #[cfg(test)]
    pub(crate) fn draw(
        &self,
        style: MathStyle,
        ch: char,
        em_px: f32,
        x: f32,
        y: f32,
        canvas: &mut Canvas,
    ) {
        self.draw_styled(style, ch, em_px, x, y, canvas, 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_styled(
        &self,
        style: MathStyle,
        ch: char,
        em_px: f32,
        x: f32,
        y: f32,
        canvas: &mut Canvas,
        ssty: u8,
    ) {
        let Some(segs) = self.glyph_segments_styled(style, ch, em_px, x, y, ssty) else {
            return;
        };
        let bounds = if ch == '△' {
            segments_bounds(&segs)
        } else {
            let (font, id) = self.pick_styled(style, ch, ssty);
            Self::glyph_px_bounds(font, id, em_px, x, y).or_else(|| segments_bounds(&segs))
        };
        let Some((min_x, min_y, max_x, max_y)) = bounds else {
            return;
        };
        let (min_x, min_y, max_x, max_y) = if let Some(seg_b) = segments_bounds(&segs) {
            (
                min_x.min(seg_b.0),
                min_y.min(seg_b.1),
                max_x.max(seg_b.2),
                max_y.max(seg_b.3),
            )
        } else {
            (min_x, min_y, max_x, max_y)
        };
        rasterize_segments(&segs, min_x, min_y, max_x, max_y, canvas);
    }

    /// The outline of `ch` as drawing commands in pixels (y pointing down), with its
    /// baseline origin at `(x, y)` and `em_px` pixels per em. `None` when the glyph has
    /// no outline (e.g. a space).
    pub fn glyph_segments(
        &self,
        style: MathStyle,
        ch: char,
        em_px: f32,
        x: f32,
        y: f32,
    ) -> Option<Vec<Seg>> {
        self.glyph_segments_styled(style, ch, em_px, x, y, 0)
    }

    pub fn glyph_segments_styled(
        &self,
        style: MathStyle,
        ch: char,
        em_px: f32,
        x: f32,
        y: f32,
        ssty: u8,
    ) -> Option<Vec<Seg>> {
        if ch == '△' {
            return Some(super::geometry::triangle_segments(em_px, x, y));
        }
        let (font, id) = self.pick_styled(style, ch, ssty);
        let upem = Self::units_per_em(font);
        if ch == TEXTBOOK_BACKSIM_GLYPH {
            let (_, y_min, _, y_max) = Self::glyph_bbox(font, id)?;
            let segments = outline_to_segments(font, id, upem, upem, 0.0, 0.0)?;
            // Outline extraction uses y-down coordinates even at design-unit scale.
            let flipped = super::geometry::flip_and_reverse_contours(
                &segments,
                -f32::from(y_min) - f32::from(y_max),
            );
            return Some(super::geometry::scale_segments(
                &flipped,
                em_px / upem,
                x,
                y,
            ));
        }
        outline_to_segments(font, id, upem, em_px, x, y)
    }

    /// The outline of `ch` flattened to polygons (one per contour), drawn with
    /// independent horizontal and vertical scales: `em_x` / `em_y` pixels per em.
    /// The baseline origin sits at `(x, y)`; pixels grow downwards.
    pub fn glyph_polys(
        &self,
        style: MathStyle,
        ch: char,
        em_x: f32,
        em_y: f32,
        x: f32,
        y: f32,
    ) -> Vec<Vec<(f32, f32)>> {
        self.glyph_polys_styled(style, ch, em_x, em_y, x, y, 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn glyph_polys_styled(
        &self,
        style: MathStyle,
        ch: char,
        em_x: f32,
        em_y: f32,
        x: f32,
        y: f32,
        ssty: u8,
    ) -> Vec<Vec<(f32, f32)>> {
        let Some(segs) = self.glyph_segments_styled(style, ch, em_y, 0.0, 0.0, ssty) else {
            return Vec::new();
        };
        segments_to_polys(&segs, em_x, em_y, x, y)
    }

    /// Extract polygon contours of a glyph directly from `STIXTwoMath` by its raw `glyph_id`.
    pub fn math_glyph_polys(
        &self,
        gid: u16,
        em_x: f32,
        em_y: f32,
        x: f32,
        y: f32,
    ) -> Vec<Vec<(f32, f32)>> {
        let font = &self.math;
        let id = GlyphId::from(gid);
        let upem = Self::units_per_em(font);
        let Some(segs) = outline_to_segments(font, id, upem, em_y, 0.0, 0.0) else {
            return Vec::new();
        };
        segments_to_polys(&segs, em_x, em_y, x, y)
    }

    /// Bounding box `(x_min, y_min, x_max, y_max)` in font design units for a glyph in `STIXTwoMath`.
    pub fn math_glyph_bbox(&self, gid: u16) -> Option<(i16, i16, i16, i16)> {
        Self::glyph_bbox(&self.math, GlyphId::from(gid))
    }

    pub fn has_glyph(&self, ch: char) -> bool {
        matches!(ch, '△' | TEXTBOOK_BACKSIM_GLYPH)
            || self.pick(MathStyle::Text, ch).1 != GlyphId::NOTDEF
    }
}
