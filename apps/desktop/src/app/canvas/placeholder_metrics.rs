//! Cached baseline-relative geometry of the renderer's synthetic placeholder glyph.

use super::{CaretMathStyle, CANVAS_FONT_PT};
use eqntide::render::{font::fonts, font::Face, PX_PER_PT};
use std::sync::OnceLock;

/// Measures placeholder ascent/descent at the active style, including bold variants.
pub(super) fn measure_placeholder(style: CaretMathStyle, variant: Option<&str>) -> (f32, f32) {
    static METRICS: OnceLock<[[(f32, f32); 3]; 2]> = OnceLock::new();
    let metrics = METRICS.get_or_init(|| {
        [false, true].map(|bold| {
            [0, 1, 2].map(|level| {
                let constants = fonts().constants();
                let font_pt = CANVAS_FONT_PT
                    * match level {
                        1 => constants.script_percent_scale_down,
                        2 => constants.script_script_percent_scale_down,
                        _ => 1.0,
                    };
                let face = if bold {
                    Face::VectorMatrix
                } else {
                    Face::Symbol
                };
                let (ascent, descent) = fonts().ink_styled(face, '□', font_pt * PX_PER_PT, level);
                (ascent / PX_PER_PT, descent / PX_PER_PT)
            })
        })
    });
    let bold = matches!(variant, Some("bold" | "bold-italic"));
    let level = match style {
        CaretMathStyle::Display | CaretMathStyle::Text => 0,
        CaretMathStyle::Script => 1,
        CaretMathStyle::ScriptScript => 2,
    };
    metrics[usize::from(bold)][level]
}
