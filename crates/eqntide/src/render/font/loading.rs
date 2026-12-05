//! Initialize the bundled font set and OpenType constants.

use super::*;

fn load_bundled_font(data: &'static [u8]) -> FontRef<'static> {
    FontRef::new(data).expect("bundled font is valid")
}

/// Access the lazily-loaded font set.
pub fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let math_face = load_bundled_font(FONT_MATH);
        let upem = Fonts::units_per_em(&math_face);
        let constants = if let Ok(math) = math_face.math() {
            if let Ok(constants) = math.math_constants() {
                let norm = |record: &read_fonts::tables::math::MathValueRecord| {
                    record.value().to_i16() as f32 / upem
                };
                MathConstants {
                    axis_height: norm(constants.axis_height()),
                    accent_base_height: norm(constants.accent_base_height()),
                    display_operator_min_height: constants.display_operator_min_height().to_u16()
                        as f32
                        / upem,
                    fraction_rule_thickness: norm(constants.fraction_rule_thickness()),
                    fraction_num_display_style_shift_up: norm(
                        constants.fraction_numerator_display_style_shift_up(),
                    ),
                    fraction_num_shift_up: norm(constants.fraction_numerator_shift_up()),
                    fraction_den_display_style_shift_down: norm(
                        constants.fraction_denominator_display_style_shift_down(),
                    ),
                    fraction_den_shift_down: norm(constants.fraction_denominator_shift_down()),
                    fraction_num_display_style_gap_min: norm(
                        constants.fraction_num_display_style_gap_min(),
                    ),
                    fraction_num_gap_min: norm(constants.fraction_numerator_gap_min()),
                    fraction_den_display_style_gap_min: norm(
                        constants.fraction_denom_display_style_gap_min(),
                    ),
                    fraction_den_gap_min: norm(constants.fraction_denominator_gap_min()),
                    skewed_fraction_horizontal_gap: norm(
                        constants.skewed_fraction_horizontal_gap(),
                    ),
                    skewed_fraction_vertical_gap: norm(constants.skewed_fraction_vertical_gap()),
                    script_percent_scale_down: constants.script_percent_scale_down() as f32 / 100.0,
                    script_script_percent_scale_down: constants.script_script_percent_scale_down()
                        as f32
                        / 100.0,
                    superscript_shift_up: norm(constants.superscript_shift_up()),
                    superscript_shift_up_cramped: norm(constants.superscript_shift_up_cramped()),
                    superscript_bottom_min: norm(constants.superscript_bottom_min()),
                    superscript_baseline_drop_max: norm(constants.superscript_baseline_drop_max()),
                    superscript_bottom_max_with_subscript: norm(
                        constants.superscript_bottom_max_with_subscript(),
                    ),
                    subscript_shift_down: norm(constants.subscript_shift_down()),
                    subscript_top_max: norm(constants.subscript_top_max()),
                    subscript_baseline_drop_min: norm(constants.subscript_baseline_drop_min()),
                    sub_superscript_gap_min: norm(constants.sub_superscript_gap_min()),
                    space_after_script: norm(constants.space_after_script()),
                    upper_limit_gap_min: norm(constants.upper_limit_gap_min()),
                    upper_limit_baseline_rise_min: norm(constants.upper_limit_baseline_rise_min()),
                    lower_limit_gap_min: norm(constants.lower_limit_gap_min()),
                    lower_limit_baseline_drop_min: norm(constants.lower_limit_baseline_drop_min()),
                    overbar_vertical_gap: norm(constants.overbar_vertical_gap()),
                    overbar_rule_thickness: norm(constants.overbar_rule_thickness()),
                    overbar_extra_ascender: norm(constants.overbar_extra_ascender()),
                    underbar_vertical_gap: norm(constants.underbar_vertical_gap()),
                    underbar_rule_thickness: norm(constants.underbar_rule_thickness()),
                    underbar_extra_descender: norm(constants.underbar_extra_descender()),
                    radical_vertical_gap: norm(constants.radical_vertical_gap()),
                    radical_display_style_vertical_gap: norm(
                        constants.radical_display_style_vertical_gap(),
                    ),
                    radical_rule_thickness: norm(constants.radical_rule_thickness()),
                    radical_extra_ascender: norm(constants.radical_extra_ascender()),
                    radical_degree_bottom_raise_percent: constants
                        .radical_degree_bottom_raise_percent()
                        as f32
                        / 100.0,
                    radical_kern_before_degree: norm(constants.radical_kern_before_degree()),
                    radical_kern_after_degree: norm(constants.radical_kern_after_degree()),
                }
            } else {
                MathConstants::default()
            }
        } else {
            MathConstants::default()
        };

        let radical_info = metadata::vertical_glyph_info(&math_face, '√');
        let integral_assembly = metadata::vertical_glyph_info(&math_face, '∫').assembly;
        let ssty_map = metadata::ssty_map(&math_face);

        Fonts {
            regular: load_bundled_font(FONT_REGULAR),
            italic: load_bundled_font(FONT_ITALIC),
            bold: load_bundled_font(FONT_BOLD),
            math: math_face,
            constants,
            radical_info,
            integral_assembly,
            ssty_map,
        }
    })
}
