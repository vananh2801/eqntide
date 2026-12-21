//! Embedded fonts and glyph helpers used to draw equation previews.

use std::collections::HashMap;
use std::sync::OnceLock;

use read_fonts::tables::math::{MathKern, MathKernCorner};
use read_fonts::TableProvider;
use skrifa::charmap::Charmap;
use skrifa::metrics::GlyphMetrics;
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, GlyphId};

use super::canvas::Canvas;

mod drawing;
mod loading;
mod metrics;
pub use loading::fonts;
mod geometry;
mod metadata;
mod selection;

use geometry::{outline_to_segments, rasterize_segments, segments_bounds, segments_to_polys};

/// Render-private sentinel for the vertically flipped U+223E textbook backsim glyph.
pub(crate) const TEXTBOOK_BACKSIM_GLYPH: char = '\u{E001}';

static FONT_REGULAR: &[u8] =
    include_bytes!("../../../../assets/fonts/stixfonts-2.13b171/STIXTwoText-Regular.ttf");
static FONT_ITALIC: &[u8] =
    include_bytes!("../../../../assets/fonts/stixfonts-2.13b171/STIXTwoText-Italic.ttf");
static FONT_BOLD: &[u8] =
    include_bytes!("../../../../assets/fonts/stixfonts-2.13b171/STIXTwoText-Bold.ttf");
static FONT_MATH: &[u8] =
    include_bytes!("../../../../assets/fonts/stixfonts-2.13b171/STIXTwoMath-Regular.ttf");

/// OpenType MATH table constants extracted directly from `STIXTwoMath-Regular.ttf`.
///
/// All linear dimensions are stored as fractions of the em square (`value / upem`),
/// so multiplying by `em_px` yields exact pixel coordinates for any point size.
#[derive(Clone, Copy, Debug)]
pub struct MathConstants {
    /// Height of the mathematical axis above the baseline (fraction of em).
    pub axis_height: f32,
    /// Height above baseline for unflattened math accents (fraction of em).
    pub accent_base_height: f32,
    /// Minimum height for display-style large operators (fraction of em).
    pub display_operator_min_height: f32,
    /// Default thickness of fraction rules (fraction of em).
    pub fraction_rule_thickness: f32,
    /// Numerator baseline shift up in display style (fraction of em).
    pub fraction_num_display_style_shift_up: f32,
    /// Numerator baseline shift up in text/script style (fraction of em).
    pub fraction_num_shift_up: f32,
    /// Denominator baseline shift down in display style (fraction of em).
    pub fraction_den_display_style_shift_down: f32,
    /// Denominator baseline shift down in text/script style (fraction of em).
    pub fraction_den_shift_down: f32,
    /// Minimum gap between numerator bottom and fraction rule in display style (fraction of em).
    pub fraction_num_display_style_gap_min: f32,
    /// Minimum gap between numerator bottom and fraction rule in text/script style (fraction of em).
    pub fraction_num_gap_min: f32,
    /// Minimum gap between denominator top and fraction rule in display style (fraction of em).
    pub fraction_den_display_style_gap_min: f32,
    /// Minimum gap between denominator top and fraction rule in text/script style (fraction of em).
    pub fraction_den_gap_min: f32,
    /// Horizontal gap between numerator/denominator and slash in skewed fractions (fraction of em).
    pub skewed_fraction_horizontal_gap: f32,
    /// Vertical gap between numerator/denominator and slash in skewed fractions (fraction of em).
    pub skewed_fraction_vertical_gap: f32,
    /// Scale factor for script level 1 (e.g. 0.70).
    pub script_percent_scale_down: f32,
    /// Scale factor for script level 2 (e.g. 0.55).
    pub script_script_percent_scale_down: f32,
    /// Superscript shift up in uncramped style (fraction of em).
    pub superscript_shift_up: f32,
    /// Superscript shift up in cramped style (fraction of em).
    pub superscript_shift_up_cramped: f32,
    /// Minimum height of superscript bottom above baseline (fraction of em).
    pub superscript_bottom_min: f32,
    /// Maximum distance superscript baseline may drop below base top (fraction of em).
    pub superscript_baseline_drop_max: f32,
    /// Maximum height of superscript bottom when paired with a subscript (fraction of em).
    pub superscript_bottom_max_with_subscript: f32,
    /// Subscript shift down (fraction of em).
    pub subscript_shift_down: f32,
    /// Maximum height of subscript top above baseline (fraction of em).
    pub subscript_top_max: f32,
    /// Minimum distance subscript baseline drops below base bottom (fraction of em).
    pub subscript_baseline_drop_min: f32,
    /// Minimum clearance between subscript top and superscript bottom (fraction of em).
    pub sub_superscript_gap_min: f32,
    /// Extra horizontal space added after a scripted atom (fraction of em).
    pub space_after_script: f32,
    /// Minimum vertical gap between upper limit bottom and big operator top (fraction of em).
    pub upper_limit_gap_min: f32,
    /// Minimum rise of upper limit baseline above big operator top (fraction of em).
    pub upper_limit_baseline_rise_min: f32,
    /// Minimum vertical gap between lower limit top and big operator bottom (fraction of em).
    pub lower_limit_gap_min: f32,
    /// Minimum drop of lower limit baseline below big operator bottom (fraction of em).
    pub lower_limit_baseline_drop_min: f32,
    /// Vertical gap between base top and overbar rule (fraction of em).
    pub overbar_vertical_gap: f32,
    /// Thickness of overbar rule (fraction of em).
    pub overbar_rule_thickness: f32,
    /// Extra ascender space above overbar rule (fraction of em).
    pub overbar_extra_ascender: f32,
    /// Vertical gap between base bottom and underbar rule (fraction of em).
    pub underbar_vertical_gap: f32,
    /// Thickness of underbar rule (fraction of em).
    pub underbar_rule_thickness: f32,
    /// Extra descender space below underbar rule (fraction of em).
    pub underbar_extra_descender: f32,
    /// Vertical gap between radicand top and radical rule in text style (fraction of em).
    pub radical_vertical_gap: f32,
    /// Vertical gap between radicand top and radical rule in display style (fraction of em).
    pub radical_display_style_vertical_gap: f32,
    /// Thickness of the radical rule (fraction of em).
    pub radical_rule_thickness: f32,
    /// Extra ascender space above the radical rule (fraction of em).
    pub radical_extra_ascender: f32,
    /// Height of the bottom of the radical degree in proportion to radical height.
    pub radical_degree_bottom_raise_percent: f32,
    /// Extra horizontal kern before the radical degree (fraction of em).
    pub radical_kern_before_degree: f32,
    /// Negative horizontal kern after the radical degree (fraction of em).
    pub radical_kern_after_degree: f32,
}

impl Default for MathConstants {
    fn default() -> Self {
        Self {
            axis_height: 0.258,
            accent_base_height: 0.480,
            display_operator_min_height: 1.800,
            fraction_rule_thickness: 0.068,
            fraction_num_display_style_shift_up: 0.640,
            fraction_num_shift_up: 0.585,
            fraction_den_display_style_shift_down: 0.640,
            fraction_den_shift_down: 0.585,
            fraction_num_display_style_gap_min: 0.150,
            fraction_num_gap_min: 0.068,
            fraction_den_display_style_gap_min: 0.150,
            fraction_den_gap_min: 0.068,
            skewed_fraction_horizontal_gap: 0.350,
            skewed_fraction_vertical_gap: 0.068,
            script_percent_scale_down: 0.70,
            script_script_percent_scale_down: 0.55,
            superscript_shift_up: 0.360,
            superscript_shift_up_cramped: 0.252,
            superscript_bottom_min: 0.120,
            superscript_baseline_drop_max: 0.230,
            superscript_bottom_max_with_subscript: 0.380,
            subscript_shift_down: 0.210,
            subscript_top_max: 0.368,
            subscript_baseline_drop_min: 0.160,
            sub_superscript_gap_min: 0.150,
            space_after_script: 0.040,
            upper_limit_gap_min: 0.135,
            upper_limit_baseline_rise_min: 0.300,
            lower_limit_gap_min: 0.135,
            lower_limit_baseline_drop_min: 0.670,
            overbar_vertical_gap: 0.175,
            overbar_rule_thickness: 0.068,
            overbar_extra_ascender: 0.068,
            underbar_vertical_gap: 0.175,
            underbar_rule_thickness: 0.068,
            underbar_extra_descender: 0.068,
            radical_vertical_gap: 0.085,
            radical_display_style_vertical_gap: 0.170,
            radical_rule_thickness: 0.068,
            radical_extra_ascender: 0.078,
            radical_degree_bottom_raise_percent: 0.55,
            radical_kern_before_degree: 0.065,
            radical_kern_after_degree: -0.335,
        }
    }
}

/// Part record for vertical assembly of large radical signs.
#[derive(Clone, Copy, Debug)]
pub struct RadicalPart {
    pub glyph_id: u16,
    pub start_connector: u16,
    pub end_connector: u16,
    pub full_advance: u16,
    pub is_extender: bool,
}

/// Assembly recipe for vertically growing radical signs from OpenType MATH table.
#[derive(Clone, Debug)]
pub struct RadicalAssembly {
    pub min_connector_overlap: u16,
    pub parts: Vec<RadicalPart>,
}

/// Precomputed radical variants and assembly info for `U+221A`.
#[derive(Clone, Debug)]
pub struct RadicalInfo {
    /// Ascending list of `(glyph_id, advance_in_font_units)`.
    pub variants: Vec<(u16, u16)>,
    /// Assembly recipe when expressions exceed the tallest variant.
    pub assembly: Option<RadicalAssembly>,
}

/// Which face to draw a character in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathStyle {
    Text,         // Times New Roman
    Function,     // Times New Roman (sin, cos, lim...)
    Variable,     // Times New Roman Italic (x, y, z...)
    LcGreek,      // Lowercase Greek Italic (α, β, γ...)
    UcGreek,      // Uppercase Greek Regular (Γ, Δ, Ω...)
    Symbol,       // Symbol (+, -, =, ±...)
    VectorMatrix, // Times New Roman Bold
    Number,       // Times New Roman (0-9)
    ExtraMath,    // MT Extra (∫, ∑, √, large brackets, ...)
}

pub type Face = MathStyle;

/// One drawing command of a glyph outline, in absolute pixel coordinates (y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// Start a new contour.
    Move(f32, f32),
    /// Straight line to a point.
    Line(f32, f32),
    /// Quadratic Bézier: control point, end point.
    Quad(f32, f32, f32, f32),
    /// Cubic Bézier: two control points, end point.
    Cubic(f32, f32, f32, f32, f32, f32),
    /// Close the current contour.
    Close,
}

impl MathStyle {
    pub fn auto_detect(c: char) -> Self {
        match c {
            '0'..='9' => MathStyle::Number,
            'a'..='z' | 'A'..='Z' => MathStyle::Variable,
            '\u{03B1}'..='\u{03C9}' => MathStyle::LcGreek,
            '\u{0391}'..='\u{03A9}' => MathStyle::UcGreek,
            '∫' | '∬' | '∭' | '∑' | '∏' | '√' => MathStyle::ExtraMath,
            '+' | '-' | '=' | '<' | '>' | '±' | '×' | '÷' | '≤' | '≥' | '≠' | '≈' | '∈' | '∉' => {
                MathStyle::Symbol
            }
            _ => MathStyle::Text,
        }
    }
}

/// The font set.
pub struct Fonts {
    regular: FontRef<'static>,
    italic: FontRef<'static>,
    bold: FontRef<'static>,
    math: FontRef<'static>,
    constants: MathConstants,
    radical_info: RadicalInfo,
    integral_assembly: Option<RadicalAssembly>,
    ssty_map: HashMap<u16, (u16, u16)>,
}

#[cfg(test)]
mod notation_tests;
#[cfg(test)]
mod tests;
