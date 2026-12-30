use super::*;

const ACCENT_SEEDS: [Option<[u8; 3]>; 6] = [
    None,
    Some([56, 189, 248]), // sky cyan
    Some([74, 222, 128]), // mint green
    Some([168, 85, 247]), // violet
    Some([244, 63, 94]),  // coral red
    Some([250, 204, 21]), // bright yellow
];

fn assert_pairwise_distinct(palette: TikzSyntaxPalette, context: &str) {
    let roles = [
        ("plain", palette.plain),
        ("command", palette.command),
        ("environment", palette.environment),
        ("option_key", palette.option_key),
        ("number", palette.number),
        ("comment", palette.comment),
    ];
    for i in 0..roles.len() {
        for j in (i + 1)..roles.len() {
            let (name_first, color_first) = roles[i];
            let (name_second, color_second) = roles[j];
            let dist = rgb_distance(color_first, color_second);
            assert!(
                dist >= MIN_ROLE_DISTANCE,
                "{context}: {name_first} ({color_first:?}) and {name_second} ({color_second:?}) collapsed to distance {dist:.1}"
            );
        }
    }
}

fn assert_wcag_and_gutter(
    palette: TikzSyntaxPalette,
    canvas: CanvasPalette,
    min_role_contrast: f32,
    context: &str,
) {
    let opaque_bg = opaque_rgb(canvas.bg);
    let current_line_surface = blend_over(palette.current_line_bg, opaque_bg);
    let opaque_gutter = opaque_rgb(palette.gutter_bg);

    for (role_name, role_color) in [
        ("plain", palette.plain),
        ("command", palette.command),
        ("environment", palette.environment),
        ("option_key", palette.option_key),
        ("number", palette.number),
        ("comment", palette.comment),
    ] {
        assert_eq!(role_color.a(), 255, "{context}: {role_name} must be opaque");
        let bg_ratio = contrast_ratio(role_color, opaque_bg);
        assert!(
            bg_ratio >= min_role_contrast,
            "{context}: {role_name} contrast against canvas.bg is {bg_ratio:.2} < {min_role_contrast}"
        );
        let line_ratio = contrast_ratio(role_color, current_line_surface);
        assert!(
            line_ratio >= MIN_SYNTAX_CONTRAST,
            "{context}: {role_name} contrast on current_line_bg is {line_ratio:.2} < {MIN_SYNTAX_CONTRAST}"
        );
    }

    assert_ne!(palette.gutter_bg, canvas.bg, "{context}: gutter_bg");
    assert_ne!(
        palette.gutter_border, palette.gutter_bg,
        "{context}: gutter_border vs gutter_bg"
    );
    assert_ne!(
        palette.gutter_border, canvas.bg,
        "{context}: gutter_border vs canvas.bg"
    );
    assert_ne!(
        palette.current_line_bg, palette.selection_bg,
        "{context}: current_line_bg vs selection_bg"
    );
    assert!(
        contrast_ratio(palette.gutter_text, opaque_gutter) >= MIN_SYNTAX_CONTRAST,
        "{context}: gutter_text contrast"
    );
    assert!(
        contrast_ratio(palette.gutter_active_text, opaque_gutter) >= MIN_SYNTAX_CONTRAST,
        "{context}: gutter_active_text contrast on gutter"
    );
    assert!(
        contrast_ratio(palette.gutter_active_text, opaque_bg) >= MIN_SYNTAX_CONTRAST,
        "{context}: gutter_active_text contrast on canvas"
    );
}

#[test]
fn light_and_dark_palettes_meet_wcag_contrast_and_ayu_roles() {
    for dark_mode in [false, true] {
        let tokens = ThemeTokens::for_mode(dark_mode);
        let canvas = CanvasPalette::for_mode_with_accent(dark_mode, None);
        let palette = TikzSyntaxPalette::from_theme(tokens, canvas);
        let label = if dark_mode { "dark" } else { "light" };

        assert_eq!(palette.plain, canvas.ink);
        assert_eq!(palette.selection_bg, canvas.selection_bg);
        assert_wcag_and_gutter(palette, canvas, MIN_SYNTAX_CONTRAST, label);
        assert_pairwise_distinct(palette, label);

        // Verify Ayu hue semantics: amber commands, orange environments, blue keys, violet numbers.
        assert!(palette.command.r() > palette.command.g());
        assert!(palette.command.g() > palette.command.b());
        assert!(palette.environment.r() > palette.environment.g());
        assert!(palette.environment.g() >= palette.environment.b());
        assert!(palette.command.g() > palette.environment.g());
        assert!(palette.option_key.b() > palette.option_key.r());
        assert!(palette.number.b() > palette.number.g());
        assert!(palette.number.r() > palette.number.g());
    }
}

#[test]
fn translucent_image_modes_adapt_brightness_and_preserve_legibility() {
    for dark_mode in [false, true] {
        let opaque_tokens = ThemeTokens::for_mode(dark_mode);
        let opaque_canvas = CanvasPalette::for_mode_with_accent(dark_mode, None);
        let opaque_palette = TikzSyntaxPalette::from_theme(opaque_tokens, opaque_canvas);

        for opacity in [0.38_f32, 0.65_f32, 0.85_f32] {
            for seed in ACCENT_SEEDS {
                let tokens = ThemeTokens::for_mode_with_background_and_accent(
                    dark_mode, true, opacity, seed,
                );
                let canvas = CanvasPalette::for_mode_with_background_and_accent(
                    dark_mode, true, opacity, seed,
                );
                let palette = TikzSyntaxPalette::from_theme(tokens, canvas);
                let label = format!("dark={dark_mode} opacity={opacity} seed={seed:?}");

                let wallpaper = if dark_mode {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                };
                let surface = blend_over(palette.code_bg, blend_over(tokens.card_bg, wallpaper));
                assert!(contrast_ratio(palette.error, surface) >= MIN_SYNTAX_CONTRAST);
                let active = blend_over(palette.current_line_bg, surface);
                for color in [
                    palette.plain,
                    palette.command,
                    palette.environment,
                    palette.number,
                    palette.option_key,
                    palette.comment,
                ] {
                    for background in [surface, active] {
                        assert!(
                            contrast_ratio(color, background) >= MIN_SYNTAX_CONTRAST,
                            "{label} {color:?} on {background:?}"
                        );
                    }
                }
                let gutter = blend_over(palette.gutter_bg, surface);
                for color in [palette.gutter_text, palette.gutter_active_text] {
                    assert!(
                        contrast_ratio(color, gutter) >= MIN_SYNTAX_CONTRAST,
                        "{label}"
                    );
                }
                assert_eq!(palette.gutter_bg.a(), canvas.bg.a(), "{label}");
                assert_eq!(palette.gutter_border.a(), canvas.bg.a(), "{label}");
                assert_wcag_and_gutter(palette, canvas, TRANSLUCENT_SYNTAX_CONTRAST, &label);
                assert_pairwise_distinct(palette, &label);

                if seed.is_none() {
                    if dark_mode {
                        assert!(
                            relative_luminance(palette.option_key)
                                >= relative_luminance(opaque_palette.option_key)
                        );
                    } else {
                        assert!(
                            relative_luminance(palette.option_key)
                                <= relative_luminance(opaque_palette.option_key)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn theme_and_accent_changes_update_key_and_emphasis_without_collapsing_roles() {
    for dark_mode in [false, true] {
        let base_tokens = ThemeTokens::for_mode(dark_mode);
        let base_canvas = CanvasPalette::for_mode_with_accent(dark_mode, None);
        let base_key = ThemeColorKey::from_theme(base_tokens, base_canvas);
        let base_palette = TikzSyntaxPalette::from_theme(base_tokens, base_canvas);
        assert_eq!(
            base_key,
            ThemeColorKey::from_theme(base_tokens, base_canvas)
        );

        for seed in ACCENT_SEEDS.into_iter().flatten() {
            let tokens = ThemeTokens::for_mode_with_accent(dark_mode, Some(seed));
            let canvas = CanvasPalette::for_mode_with_accent(dark_mode, Some(seed));
            let key = ThemeColorKey::from_theme(tokens, canvas);
            let palette = TikzSyntaxPalette::from_theme(tokens, canvas);
            let label = format!("dark={dark_mode} accent={seed:?}");

            assert_ne!(key, base_key, "{label}");
            assert_ne!(
                palette.current_line_bg, base_palette.current_line_bg,
                "{label}"
            );
            assert_ne!(
                palette.gutter_active_text, base_palette.gutter_active_text,
                "{label}"
            );
            assert_ne!(palette.selection_bg, base_palette.selection_bg, "{label}");
            assert_wcag_and_gutter(palette, canvas, MIN_SYNTAX_CONTRAST, &label);
            assert_pairwise_distinct(palette, &label);
        }
    }

    let light_key = ThemeColorKey::from_theme(
        ThemeTokens::for_mode(false),
        CanvasPalette::for_mode_with_accent(false, None),
    );
    let dark_key = ThemeColorKey::from_theme(
        ThemeTokens::for_mode(true),
        CanvasPalette::for_mode_with_accent(true, None),
    );
    assert_ne!(light_key, dark_key);

    let translucent_key = ThemeColorKey::from_theme(
        ThemeTokens::for_mode_with_background_and_accent(true, true, 0.55, None),
        CanvasPalette::for_mode_with_background_and_accent(true, true, 0.55, None),
    );
    assert_ne!(translucent_key, dark_key);
}

#[test]
fn color_for_maps_every_highlight_role() {
    let palette = TikzSyntaxPalette::from_theme(
        ThemeTokens::for_mode(true),
        CanvasPalette::for_mode_with_accent(true, None),
    );
    assert_eq!(palette.color_for(TikzHighlightRole::Plain), palette.plain);
    assert_eq!(
        palette.color_for(TikzHighlightRole::Command),
        palette.command
    );
    assert_eq!(
        palette.color_for(TikzHighlightRole::Environment),
        palette.environment
    );
    assert_eq!(
        palette.color_for(TikzHighlightRole::OptionKey),
        palette.option_key
    );
    assert_eq!(palette.color_for(TikzHighlightRole::Number), palette.number);
    assert_eq!(
        palette.color_for(TikzHighlightRole::Comment),
        palette.comment
    );
}
