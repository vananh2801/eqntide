//! Font-based arrow recipes, clipping, and extender assembly.

use super::*;

#[derive(Clone, Copy)]
/// Internal arrow assembly specification.
pub(super) struct ExtenderSpec {
    pub(super) ch: char,
    pub(super) ink_min_x: f32,
    pub(super) ink_max_x: f32,
    pub(super) overlap: f32,
}

impl ExtenderSpec {
    fn ink_w(self) -> f32 {
        self.ink_max_x - self.ink_min_x
    }
}

#[derive(Clone, Copy)]
/// Internal arrow assembly specification.
pub(super) struct SingleHeadSpec {
    pub(super) ch: char,
    pub(super) points_right: bool,
    pub(super) ink_min_x: f32,
    pub(super) ink_max_x: f32,
    pub(super) min_clipped_w: f32,
    pub(super) y_min_font: f32,
    pub(super) y_max_font: f32,
    pub(super) ext: ExtenderSpec,
}

#[derive(Clone, Copy)]
/// Internal arrow assembly specification.
pub(super) struct DualHeadSpec {
    pub(super) left_ch: char,
    pub(super) left_min_x: f32,
    pub(super) left_max_x: f32,
    pub(super) left_cap_max_x: f32,
    pub(super) right_ch: char,
    pub(super) right_min_x: f32,
    pub(super) right_max_x: f32,
    pub(super) right_cap_min_x: f32,
    pub(super) fallback_ch: char,
    pub(super) fallback_min_x: f32,
    pub(super) fallback_max_x: f32,
    pub(super) unclipped_min_span: f32,
    pub(super) min_clipped_span: f32,
    pub(super) y_min_font: f32,
    pub(super) y_max_font: f32,
    pub(super) ext: ExtenderSpec,
}

#[derive(Clone, Copy)]
/// Internal arrow assembly specification.
pub(super) struct CompositeCapSpec {
    pub(super) ch: char,
    pub(super) ink_min_x: f32,
    pub(super) ink_max_x: f32,
    pub(super) left_min_w: f32,
    pub(super) right_min_w: f32,
    pub(super) left_wide_cap_max_x: f32,
    pub(super) right_wide_cap_min_x: f32,
    pub(super) wide_ext_left_inset: f32,
    pub(super) wide_ext_right_inset: f32,
    pub(super) y_min_font: f32,
    pub(super) y_max_font: f32,
    /// Offsets relative to `y_glyph` (in layout pixels per font unit, positive downwards)
    /// for each horizontal extender row (1 row for `↦`/`↤`/`⇌`/`⇋`, 2 rows for `⇄`/`⇆`).
    pub(super) ext_rows: &'static [(ExtenderSpec, f32)],
}

#[derive(Clone, Copy)]
/// Internal arrow assembly specification.
pub(super) enum AssemblyRecipe {
    Single(SingleHeadSpec),
    DualHeads(DualHeadSpec),
    CompositeCaps(CompositeCapSpec),
}

const SINGLE_BAR_ROW: &[(ExtenderSpec, f32)] = &[(EXT_BAR, 0.0)];
const DOUBLE_EQUAL_ROW: &[(ExtenderSpec, f32)] = &[(EXT_EQUAL, 0.0)];
const DUAL_BAR_ROWS: &[(ExtenderSpec, f32)] = &[(EXT_BAR, -163.5), (EXT_BAR, 164.0)];

/// Internal conversion stage helper.
pub(super) fn recipe_of(dir: ArrowDir) -> AssemblyRecipe {
    match dir {
        ArrowDir::Right => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '\u{2192}',
            points_right: true,
            ink_min_x: 71.0,
            ink_max_x: 876.0,
            min_clipped_w: 300.0,
            y_min_font: 58.0,
            y_max_font: 459.0,
            ext: EXT_BAR,
        }),
        ArrowDir::Left => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '\u{2190}',
            points_right: false,
            ink_min_x: 72.0,
            ink_max_x: 877.0,
            min_clipped_w: 300.0,
            y_min_font: 59.0,
            y_max_font: 460.0,
            ext: EXT_BAR,
        }),
        ArrowDir::Both => AssemblyRecipe::DualHeads(DualHeadSpec {
            left_ch: '\u{2190}',
            left_min_x: 72.0,
            left_max_x: 877.0,
            left_cap_max_x: 360.0,
            right_ch: '\u{2192}',
            right_min_x: 71.0,
            right_max_x: 876.0,
            right_cap_min_x: 588.0,
            fallback_ch: '\u{2194}',
            fallback_min_x: 39.0,
            fallback_max_x: 909.0,
            unclipped_min_span: 1100.0,
            min_clipped_span: 576.0,
            y_min_font: 58.0,
            y_max_font: 460.0,
            ext: EXT_BAR,
        }),
        ArrowDir::DoubleRight => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '⇒',
            points_right: true,
            ink_min_x: 0.0,
            ink_max_x: 826.0,
            min_clipped_w: 430.0,
            y_min_font: -46.0,
            y_max_font: 564.0,
            ext: EXT_EQUAL,
        }),
        ArrowDir::DoubleLeft => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '⇐',
            points_right: false,
            ink_min_x: 61.0,
            ink_max_x: 887.0,
            min_clipped_w: 430.0,
            y_min_font: -46.0,
            y_max_font: 564.0,
            ext: EXT_EQUAL,
        }),
        ArrowDir::DoubleBoth => AssemblyRecipe::DualHeads(DualHeadSpec {
            left_ch: '⇐',
            left_min_x: 61.0,
            left_max_x: 887.0,
            left_cap_max_x: 475.0,
            right_ch: '⇒',
            right_min_x: 0.0,
            right_max_x: 826.0,
            right_cap_min_x: 410.0,
            fallback_ch: '⇔',
            fallback_min_x: 20.0,
            fallback_max_x: 927.0,
            unclipped_min_span: 1250.0,
            min_clipped_span: 820.0,
            y_min_font: -46.0,
            y_max_font: 564.0,
            ext: EXT_EQUAL,
        }),
        ArrowDir::HarpoonRightUp => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '⇀',
            points_right: true,
            ink_min_x: 55.0,
            ink_max_x: 922.0,
            min_clipped_w: 360.0,
            y_min_font: 225.0,
            y_max_font: 506.0,
            ext: EXT_BAR,
        }),
        ArrowDir::HarpoonLeftUp => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '↼',
            points_right: false,
            ink_min_x: 55.0,
            ink_max_x: 922.0,
            min_clipped_w: 360.0,
            y_min_font: 225.0,
            y_max_font: 506.0,
            ext: EXT_BAR,
        }),
        ArrowDir::HarpoonRightDown => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '⇁',
            points_right: true,
            ink_min_x: 55.0,
            ink_max_x: 922.0,
            min_clipped_w: 360.0,
            y_min_font: 12.0,
            y_max_font: 293.0,
            ext: EXT_BAR,
        }),
        ArrowDir::HarpoonLeftDown => AssemblyRecipe::Single(SingleHeadSpec {
            ch: '↽',
            points_right: false,
            ink_min_x: 55.0,
            ink_max_x: 922.0,
            min_clipped_w: 360.0,
            y_min_font: 12.0,
            y_max_font: 293.0,
            ext: EXT_BAR,
        }),
        ArrowDir::EquilibriumRightLeft => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '⇌',
            ink_min_x: 71.0,
            ink_max_x: 876.0,
            left_min_w: 285.0,
            right_min_w: 285.0,
            left_wide_cap_max_x: 400.0,
            right_wide_cap_min_x: 547.0,
            wide_ext_left_inset: 280.0,
            wide_ext_right_inset: 280.0,
            y_min_font: -34.0,
            y_max_font: 552.0,
            ext_rows: DOUBLE_EQUAL_ROW,
        }),
        ArrowDir::EquilibriumLeftRight => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '⇋',
            ink_min_x: 71.0,
            ink_max_x: 876.0,
            left_min_w: 285.0,
            right_min_w: 285.0,
            left_wide_cap_max_x: 400.0,
            right_wide_cap_min_x: 547.0,
            wide_ext_left_inset: 280.0,
            wide_ext_right_inset: 280.0,
            y_min_font: -34.0,
            y_max_font: 552.0,
            ext_rows: DOUBLE_EQUAL_ROW,
        }),
        ArrowDir::MapsToRight => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '↦',
            ink_min_x: 71.0,
            ink_max_x: 877.0,
            left_min_w: 62.0,
            right_min_w: 278.0,
            left_wide_cap_max_x: 220.0,
            right_wide_cap_min_x: 560.0,
            wide_ext_left_inset: 100.0,
            wide_ext_right_inset: 270.0,
            y_min_font: 58.0,
            y_max_font: 461.0,
            ext_rows: SINGLE_BAR_ROW,
        }),
        ArrowDir::MapsToLeft => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '↤',
            ink_min_x: 71.0,
            ink_max_x: 877.0,
            left_min_w: 278.0,
            right_min_w: 62.0,
            left_wide_cap_max_x: 388.0,
            right_wide_cap_min_x: 728.0,
            wide_ext_left_inset: 270.0,
            wide_ext_right_inset: 100.0,
            y_min_font: 58.0,
            y_max_font: 461.0,
            ext_rows: SINGLE_BAR_ROW,
        }),
        ArrowDir::OpposingRightLeft => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '⇄',
            ink_min_x: 72.0,
            ink_max_x: 876.0,
            left_min_w: 285.0,
            right_min_w: 285.0,
            left_wide_cap_max_x: 400.0,
            right_wide_cap_min_x: 548.0,
            wide_ext_left_inset: 280.0,
            wide_ext_right_inset: 280.0,
            y_min_font: -94.0,
            y_max_font: 612.0,
            ext_rows: DUAL_BAR_ROWS,
        }),
        ArrowDir::OpposingLeftRight => AssemblyRecipe::CompositeCaps(CompositeCapSpec {
            ch: '⇆',
            ink_min_x: 72.0,
            ink_max_x: 876.0,
            left_min_w: 285.0,
            right_min_w: 285.0,
            left_wide_cap_max_x: 400.0,
            right_wide_cap_min_x: 548.0,
            wide_ext_left_inset: 280.0,
            wide_ext_right_inset: 280.0,
            y_min_font: -94.0,
            y_max_font: 612.0,
            ext_rows: DUAL_BAR_ROWS,
        }),
    }
}

/// Internal conversion stage helper.
pub(super) fn glyph_layout_y_bounds(
    y_min_font: f32,
    y_max_font: f32,
    y_glyph: f32,
    em: f32,
) -> (f32, f32) {
    let unit = em / UPEM;
    (y_glyph - y_max_font * unit, y_glyph - y_min_font * unit)
}

/// Internal conversion stage helper.
pub(super) fn emit_single_sided(
    font_set: &Fonts,
    items: &mut Vec<Item>,
    spec: &SingleHeadSpec,
    x_start: f32,
    span: f32,
    y_glyph: f32,
    em: f32,
) {
    let unit = em / UPEM;
    let x_end = x_start + span;
    let ink_w = (spec.ink_max_x - spec.ink_min_x) * unit;
    let min_w = spec.min_clipped_w * unit;

    if span >= ink_w {
        if spec.points_right {
            let glyph_x = x_end - spec.ink_max_x * unit;
            items.push(Item::Glyph {
                ch: spec.ch,
                face: Face::Symbol,
                em,
                x: glyph_x,
                y: y_glyph,
                ssty: 0,
            });
            let head_ink_left = glyph_x + spec.ink_min_x * unit;
            if head_ink_left > x_start + 0.5 * unit {
                let to_x = (head_ink_left + spec.ext.overlap * unit).min(x_end);
                tile_extender(font_set, items, spec.ext, x_start, to_x, y_glyph, em);
            }
        } else {
            let glyph_x = x_start - spec.ink_min_x * unit;
            items.push(Item::Glyph {
                ch: spec.ch,
                face: Face::Symbol,
                em,
                x: glyph_x,
                y: y_glyph,
                ssty: 0,
            });
            let head_ink_right = glyph_x + spec.ink_max_x * unit;
            if head_ink_right < x_end - 0.5 * unit {
                let from_x = (head_ink_right - spec.ext.overlap * unit).max(x_start);
                tile_extender(font_set, items, spec.ext, from_x, x_end, y_glyph, em);
            }
        }
    } else if span >= min_w {
        let glyph_x = if spec.points_right {
            x_end - spec.ink_max_x * unit
        } else {
            x_start - spec.ink_min_x * unit
        };
        emit_clipped_glyph(
            font_set, items, spec.ch, glyph_x, y_glyph, em, x_start, x_end,
        );
    } else {
        emit_natural_centered(
            items,
            spec.ch,
            spec.ink_min_x,
            spec.ink_max_x,
            x_start,
            span,
            y_glyph,
            em,
        );
    }
}

/// Internal conversion stage helper.
pub(super) fn emit_dual_heads(
    font_set: &Fonts,
    items: &mut Vec<Item>,
    spec: &DualHeadSpec,
    x_start: f32,
    span: f32,
    y_glyph: f32,
    em: f32,
) {
    let unit = em / UPEM;
    let x_end = x_start + span;
    if span >= spec.unclipped_min_span * unit {
        let left_x = x_start - spec.left_min_x * unit;
        let right_x = x_end - spec.right_max_x * unit;
        items.push(Item::Glyph {
            ch: spec.left_ch,
            face: Face::Symbol,
            em,
            x: left_x,
            y: y_glyph,
            ssty: 0,
        });
        items.push(Item::Glyph {
            ch: spec.right_ch,
            face: Face::Symbol,
            em,
            x: right_x,
            y: y_glyph,
            ssty: 0,
        });
        let left_ink_right = left_x + spec.left_max_x * unit;
        let right_ink_left = right_x + spec.right_min_x * unit;
        if right_ink_left > left_ink_right + 1.0 * unit {
            let from_x = left_ink_right - spec.ext.overlap * unit;
            let to_x = right_ink_left + spec.ext.overlap * unit;
            tile_extender(font_set, items, spec.ext, from_x, to_x, y_glyph, em);
        }
    } else if span >= spec.min_clipped_span * unit {
        let left_x = x_start - spec.left_min_x * unit;
        let right_x = x_end - spec.right_max_x * unit;
        let left_cap_end = (x_start + (spec.left_cap_max_x - spec.left_min_x) * unit).min(x_end);
        let right_cap_start =
            (x_end - (spec.right_max_x - spec.right_cap_min_x) * unit).max(x_start);
        let x_mid = x_start + span / 2.0;
        let clip_left_max = left_cap_end.max(x_mid + 2.0 * unit);
        let clip_right_min = right_cap_start.min(x_mid - 2.0 * unit);
        emit_clipped_glyph(
            font_set,
            items,
            spec.left_ch,
            left_x,
            y_glyph,
            em,
            x_start,
            clip_left_max,
        );
        emit_clipped_glyph(
            font_set,
            items,
            spec.right_ch,
            right_x,
            y_glyph,
            em,
            clip_right_min,
            x_end,
        );
    } else {
        emit_natural_centered(
            items,
            spec.fallback_ch,
            spec.fallback_min_x,
            spec.fallback_max_x,
            x_start,
            span,
            y_glyph,
            em,
        );
    }
}

/// Internal conversion stage helper.
pub(super) fn emit_composite_caps(
    font_set: &Fonts,
    items: &mut Vec<Item>,
    spec: &CompositeCapSpec,
    x_start: f32,
    span: f32,
    y_glyph: f32,
    em: f32,
) {
    let unit = em / UPEM;
    let x_end = x_start + span;
    let ink_w = (spec.ink_max_x - spec.ink_min_x) * unit;
    let min_w = (spec.left_min_w + spec.right_min_w) * unit;

    if span > ink_w + 1.0 * unit {
        let left_x = x_start - spec.ink_min_x * unit;
        let right_x = x_end - spec.ink_max_x * unit;
        let left_clip_max = x_start + (spec.left_wide_cap_max_x - spec.ink_min_x) * unit;
        let right_clip_min = x_end - (spec.ink_max_x - spec.right_wide_cap_min_x) * unit;
        emit_clipped_glyph(
            font_set,
            items,
            spec.ch,
            left_x,
            y_glyph,
            em,
            x_start,
            left_clip_max,
        );
        emit_clipped_glyph(
            font_set,
            items,
            spec.ch,
            right_x,
            y_glyph,
            em,
            right_clip_min,
            x_end,
        );
        let ext_from = x_start + spec.wide_ext_left_inset * unit;
        let ext_to = x_end - spec.wide_ext_right_inset * unit;
        for &(ext, y_offset_units) in spec.ext_rows {
            tile_extender(
                font_set,
                items,
                ext,
                ext_from,
                ext_to,
                y_glyph + y_offset_units * unit,
                em,
            );
        }
    } else if (span - ink_w).abs() <= 1.0 * unit {
        emit_natural_centered(
            items,
            spec.ch,
            spec.ink_min_x,
            spec.ink_max_x,
            x_start,
            span,
            y_glyph,
            em,
        );
    } else if span >= min_w {
        let left_x = x_start - spec.ink_min_x * unit;
        let right_x = x_end - spec.ink_max_x * unit;
        let left_min_px = spec.left_min_w * unit;
        let right_min_px = spec.right_min_w * unit;
        let split_x = x_start + left_min_px + (span - left_min_px - right_min_px) / 2.0;
        emit_clipped_glyph(
            font_set,
            items,
            spec.ch,
            left_x,
            y_glyph,
            em,
            x_start,
            (split_x + 2.0 * unit).min(x_end),
        );
        emit_clipped_glyph(
            font_set,
            items,
            spec.ch,
            right_x,
            y_glyph,
            em,
            (split_x - 2.0 * unit).max(x_start),
            x_end,
        );
    } else {
        emit_natural_centered(
            items,
            spec.ch,
            spec.ink_min_x,
            spec.ink_max_x,
            x_start,
            span,
            y_glyph,
            em,
        );
    }
}

/// Internal conversion stage helper.
fn tile_extender(
    font_set: &Fonts,
    items: &mut Vec<Item>,
    ext: ExtenderSpec,
    from_x: f32,
    to_x: f32,
    y_glyph: f32,
    em: f32,
) {
    let gap = to_x - from_x;
    if gap <= 0.0 {
        return;
    }
    let unit = em / UPEM;
    let ext_w = ext.ink_w() * unit;
    if gap < ext_w {
        let glyph_x = from_x - ext.ink_min_x * unit;
        emit_clipped_glyph(font_set, items, ext.ch, glyph_x, y_glyph, em, from_x, to_x);
        return;
    }
    let seam = (25.0 * unit).min(0.25 * ext_w);
    let stride = (ext_w - seam).max(1.0 * unit);
    let mut cursor = from_x;
    while cursor + ext_w <= to_x + 0.5 * unit {
        let glyph_x = cursor - ext.ink_min_x * unit;
        items.push(Item::Glyph {
            ch: ext.ch,
            face: Face::Symbol,
            em,
            x: glyph_x,
            y: y_glyph,
            ssty: 0,
        });
        cursor += stride;
    }
    if cursor < to_x - 0.5 * unit {
        let clip_min = (cursor - seam).max(from_x).max(to_x - ext_w);
        let glyph_x = clip_min - ext.ink_min_x * unit;
        emit_clipped_glyph(
            font_set, items, ext.ch, glyph_x, y_glyph, em, clip_min, to_x,
        );
    }
}

#[allow(clippy::too_many_arguments)]
/// Internal conversion stage helper.
fn emit_clipped_glyph(
    font_set: &Fonts,
    items: &mut Vec<Item>,
    ch: char,
    origin_x: f32,
    origin_y: f32,
    em: f32,
    clip_min_x: f32,
    clip_max_x: f32,
) {
    let contours: Vec<Vec<(f32, f32)>> = font_set
        .glyph_polys(Face::Symbol, ch, em, em, origin_x, origin_y)
        .into_iter()
        .map(|poly| clip_poly_x(&poly, clip_min_x, clip_max_x))
        .filter(|clipped| clipped.len() >= 3)
        .collect();
    if contours.len() == 1 {
        if let Some(single) = contours.into_iter().next() {
            items.push(Item::Poly(single));
        }
    } else if contours.len() > 1 {
        items.push(Item::Contours(contours));
    }
}

#[allow(clippy::too_many_arguments)]
/// Internal conversion stage helper.
fn emit_natural_centered(
    items: &mut Vec<Item>,
    ch: char,
    ink_min_x: f32,
    ink_max_x: f32,
    x_start: f32,
    span: f32,
    y_glyph: f32,
    em: f32,
) {
    let unit = em / UPEM;
    let mid_font_x = (ink_min_x + ink_max_x) / 2.0;
    let glyph_x = x_start + span / 2.0 - mid_font_x * unit;
    items.push(Item::Glyph {
        ch,
        face: Face::Symbol,
        em,
        x: glyph_x,
        y: y_glyph,
        ssty: 0,
    });
}
