//! Zed Ayu-inspired syntax highlighting palette and theme cache key for the TikZ code editor.

use crate::theme::{self, CanvasPalette, ThemeTokens};
use eframe::egui::Color32;

const MIN_SYNTAX_CONTRAST: f32 = 4.5;
const TRANSLUCENT_SYNTAX_CONTRAST: f32 = 5.0;
const MIN_ROLE_DISTANCE: f32 = 42.0;
const COMMAND_ACCENT_WEIGHTS: [f32; 5] = [0.16, 0.12, 0.08, 0.04, 0.0];
const ENVIRONMENT_ACCENT_WEIGHTS: [f32; 4] = [0.12, 0.08, 0.04, 0.0];

const DARK_COMMAND_AMBER: Color32 = Color32::from_rgb(255, 190, 74);
const DARK_ENVIRONMENT_ORANGE: Color32 = Color32::from_rgb(255, 122, 69);
const DARK_OPTION_KEY_BLUE: Color32 = Color32::from_rgb(89, 194, 255);
const DARK_NUMBER_VIOLET: Color32 = Color32::from_rgb(210, 166, 255);

const LIGHT_COMMAND_AMBER: Color32 = Color32::from_rgb(154, 96, 0);
const LIGHT_ENVIRONMENT_ORANGE: Color32 = Color32::from_rgb(194, 45, 12);
const LIGHT_OPTION_KEY_BLUE: Color32 = Color32::from_rgb(27, 108, 168);
const LIGHT_NUMBER_VIOLET: Color32 = Color32::from_rgb(124, 72, 178);

/// Semantic syntax role assigned to a span of TikZ source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum TikzHighlightRole {
    /// Unclassified source text and delimiters.
    Plain,
    /// TeX/TikZ control sequences such as `\draw` or `\node`.
    Command,
    /// Environment names inside `\begin{...}` and `\end{...}`.
    Environment,
    /// TikZ option keys inside `[...]` lists such as `line width` or `dashed`.
    OptionKey,
    /// Numeric literals and dimension values such as `2pt` or `0.5`.
    Number,
    /// Unescaped `%` line comments.
    Comment,
}

/// Cache key capturing theme, canvas surface, and active accent colors for layouter invalidation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ThemeColorKey {
    /// Whether dark mode is active.
    pub(super) dark_mode: bool,
    /// Code background color (including surface opacity in Image mode).
    pub(super) bg: Color32,
    /// Card beneath the translucent code surface.
    card: Color32,
    /// Default foreground ink color.
    pub(super) ink: Color32,
    /// Active desktop accent color.
    pub(super) accent: Color32,
    /// Active canvas caret color.
    pub(super) caret: Color32,
    /// Selection fill color.
    pub(super) selection_bg: Color32,
}

impl ThemeColorKey {
    /// Captures the theme and canvas colors that affect TikZ syntax layout.
    pub(super) const fn from_theme(tokens: ThemeTokens, canvas: CanvasPalette) -> Self {
        Self {
            dark_mode: tokens.dark_mode,
            bg: canvas.bg,
            card: tokens.card_bg,
            ink: canvas.ink,
            accent: tokens.accent,
            caret: canvas.caret,
            selection_bg: canvas.selection_bg,
        }
    }
}

/// Resolved syntax, line-highlight, gutter, and selection colors for the TikZ code editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TikzSyntaxPalette {
    /// Code background over high-contrast wallpaper.
    pub(super) code_bg: Color32,
    /// Compiler error summary on the same surface.
    pub(super) error: Color32,
    /// Ordinary text color (`canvas.ink`).
    pub(super) plain: Color32,
    /// TeX/TikZ command color (Ayu amber, subtly accent-aware).
    pub(super) command: Color32,
    /// Environment name color (Ayu orange, subtly accent-aware).
    pub(super) environment: Color32,
    /// TikZ option key color (Ayu blue).
    pub(super) option_key: Color32,
    /// Numeric literal color (Ayu violet).
    pub(super) number: Color32,
    /// Line comment color (muted ink).
    pub(super) comment: Color32,
    /// Translucent accent-tinted fill behind the active caret line.
    pub(super) current_line_bg: Color32,
    /// Line-number gutter background fill.
    pub(super) gutter_bg: Color32,
    /// Divider stroke between the gutter and source text.
    pub(super) gutter_border: Color32,
    /// Inactive logical line-number color.
    pub(super) gutter_text: Color32,
    /// Active logical line-number color derived from the desktop accent.
    pub(super) gutter_active_text: Color32,
    /// Text selection fill matching the active desktop accent.
    pub(super) selection_bg: Color32,
}

impl TikzSyntaxPalette {
    /// Derives an Ayu-inspired TikZ syntax palette adapted to `tokens` and `canvas`.
    pub(super) fn from_theme(tokens: ThemeTokens, canvas: CanvasPalette) -> Self {
        let dark_mode = tokens.dark_mode;
        let bg_alpha = canvas.bg.a();
        let is_translucent = bg_alpha < 255;
        let translucency = (1.0 - f32::from(bg_alpha) / 255.0).clamp(0.0, 1.0);
        let min_contrast = if is_translucent {
            TRANSLUCENT_SYNTAX_CONTRAST
        } else {
            MIN_SYNTAX_CONTRAST
        };

        // Limit wallpaper contribution through both translucent layers to about 16%.
        // Check contrast against the least favorable wallpaper pixel.
        let wallpaper = if dark_mode {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let card = blend_over(tokens.card_bg, wallpaper);
        let exposed = 255 - tokens.card_bg.a();
        let min_alpha =
            255_u8.saturating_sub((40 * 255 / u16::from(exposed.max(1))).min(255) as u8);
        let code_bg = with_alpha(canvas.bg, bg_alpha.max(min_alpha));
        let opaque_bg = blend_over(code_bg, card);
        let opaque_panel = opaque_rgb(tokens.panel_bg);
        let plain = opaque_rgb(canvas.ink);

        let current_line_alpha = match (dark_mode, is_translucent) {
            (true, false) => 24,
            (true, true) => 28,
            (false, false) => 15,
            (false, true) => 18,
        };
        let current_line_bg = with_alpha(tokens.accent, current_line_alpha);
        let current_line_surface = blend_over(current_line_bg, opaque_bg);

        let (raw_command, raw_environment, raw_option_key, raw_number) = if dark_mode {
            (
                DARK_COMMAND_AMBER,
                DARK_ENVIRONMENT_ORANGE,
                DARK_OPTION_KEY_BLUE,
                DARK_NUMBER_VIOLET,
            )
        } else {
            (
                LIGHT_COMMAND_AMBER,
                LIGHT_ENVIRONMENT_ORANGE,
                LIGHT_OPTION_KEY_BLUE,
                LIGHT_NUMBER_VIOLET,
            )
        };

        let surface = SurfaceContrastContext {
            dark_mode,
            translucency,
            opaque_bg,
            current_line_surface,
            min_contrast,
        };

        let base_command = adapt_brightness_for_surface(raw_command, surface);
        let base_environment = adapt_brightness_for_surface(raw_environment, surface);
        let option_key = adapt_brightness_for_surface(raw_option_key, surface);
        let number = adapt_brightness_for_surface(raw_number, surface);
        let comment = resolve_comment_color(tokens.text_muted, plain, surface);

        let command = resolve_accented_role(
            base_command,
            tokens.accent,
            surface,
            &COMMAND_ACCENT_WEIGHTS,
            &[plain, base_environment, option_key, number, comment],
        );
        let environment = resolve_accented_role(
            base_environment,
            tokens.accent,
            surface,
            &ENVIRONMENT_ACCENT_WEIGHTS,
            &[plain, command, option_key, number, comment],
        );

        let gutter_bg = resolve_gutter_bg(dark_mode, bg_alpha, opaque_bg, opaque_panel, canvas.ink);
        let opaque_gutter_bg = blend_over(gutter_bg, opaque_bg);
        let gutter_border = with_alpha(
            blend_rgb(opaque_gutter_bg, opaque_rgb(tokens.border), 0.55),
            bg_alpha,
        );
        let gutter_text = ensure_contrast(
            opaque_rgb(tokens.text_muted),
            opaque_gutter_bg,
            dark_mode,
            MIN_SYNTAX_CONTRAST,
        );
        let gutter_active_text = resolve_gutter_active_text(
            tokens.accent,
            canvas.caret,
            opaque_gutter_bg,
            opaque_bg,
            dark_mode,
        );

        Self {
            code_bg,
            error: ensure_contrast(tokens.error_fg, opaque_bg, dark_mode, MIN_SYNTAX_CONTRAST),
            plain,
            command,
            environment,
            option_key,
            number,
            comment,
            current_line_bg,
            gutter_bg,
            gutter_border,
            gutter_text,
            gutter_active_text,
            selection_bg: canvas.selection_bg,
        }
    }

    /// Returns the resolved foreground color for `role`.
    pub(super) const fn color_for(self, role: TikzHighlightRole) -> Color32 {
        match role {
            TikzHighlightRole::Plain => self.plain,
            TikzHighlightRole::Command => self.command,
            TikzHighlightRole::Environment => self.environment,
            TikzHighlightRole::OptionKey => self.option_key,
            TikzHighlightRole::Number => self.number,
            TikzHighlightRole::Comment => self.comment,
        }
    }
}

#[derive(Clone, Copy)]
struct SurfaceContrastContext {
    dark_mode: bool,
    translucency: f32,
    opaque_bg: Color32,
    current_line_surface: Color32,
    min_contrast: f32,
}

fn adapt_brightness_for_surface(color: Color32, surface: SurfaceContrastContext) -> Color32 {
    let adjusted = if surface.translucency > 0.0 {
        if surface.dark_mode {
            blend_rgb(color, Color32::WHITE, surface.translucency * 0.12)
        } else {
            blend_rgb(color, Color32::BLACK, surface.translucency * 0.10)
        }
    } else {
        color
    };
    ensure_contrast_against_pair(
        adjusted,
        surface.opaque_bg,
        surface.current_line_surface,
        surface.dark_mode,
        surface.min_contrast,
    )
}

fn resolve_comment_color(
    text_muted: Color32,
    plain: Color32,
    surface: SurfaceContrastContext,
) -> Color32 {
    let candidate = ensure_contrast_against_pair(
        opaque_rgb(text_muted),
        surface.opaque_bg,
        surface.current_line_surface,
        surface.dark_mode,
        surface.min_contrast,
    );
    if rgb_distance(candidate, plain) >= MIN_ROLE_DISTANCE {
        return candidate;
    }
    // A muted green remains distinct when gray would converge with ordinary text.
    let fallback = if surface.dark_mode {
        Color32::from_rgb(135, 183, 142)
    } else {
        Color32::from_rgb(5, 105, 68)
    };
    ensure_contrast_against_pair(
        fallback,
        surface.opaque_bg,
        surface.current_line_surface,
        surface.dark_mode,
        surface.min_contrast,
    )
}

fn resolve_accented_role(
    base: Color32,
    accent: Color32,
    surface: SurfaceContrastContext,
    weights: &[f32],
    siblings: &[Color32],
) -> Color32 {
    let opaque_accent = opaque_rgb(accent);
    for &weight in weights {
        let blended = blend_rgb(base, opaque_accent, weight);
        let candidate = ensure_contrast_against_pair(
            blended,
            surface.opaque_bg,
            surface.current_line_surface,
            surface.dark_mode,
            surface.min_contrast,
        );
        let keeps_distinction = siblings
            .iter()
            .all(|sibling| rgb_distance(candidate, *sibling) >= MIN_ROLE_DISTANCE);
        if keeps_distinction {
            return candidate;
        }
    }
    base
}

fn resolve_gutter_bg(
    dark_mode: bool,
    bg_alpha: u8,
    opaque_bg: Color32,
    opaque_panel: Color32,
    ink: Color32,
) -> Color32 {
    let weight = if dark_mode { 0.42 } else { 0.50 };
    let candidate = blend_rgb(opaque_bg, opaque_panel, weight);
    let gutter_rgb = if candidate == opaque_bg {
        blend_rgb(opaque_bg, opaque_rgb(ink), 0.05)
    } else {
        candidate
    };
    with_alpha(gutter_rgb, bg_alpha)
}

fn resolve_gutter_active_text(
    accent: Color32,
    caret: Color32,
    opaque_gutter_bg: Color32,
    opaque_bg: Color32,
    dark_mode: bool,
) -> Color32 {
    let accent_rgb = opaque_rgb(accent);
    if contrast_ratio(accent_rgb, opaque_gutter_bg) >= MIN_SYNTAX_CONTRAST
        && contrast_ratio(accent_rgb, opaque_bg) >= MIN_SYNTAX_CONTRAST
    {
        return accent_rgb;
    }
    let adjusted_accent = ensure_contrast_against_pair(
        accent_rgb,
        opaque_gutter_bg,
        opaque_bg,
        dark_mode,
        MIN_SYNTAX_CONTRAST,
    );
    if contrast_ratio(adjusted_accent, opaque_gutter_bg) >= MIN_SYNTAX_CONTRAST
        && contrast_ratio(adjusted_accent, opaque_bg) >= MIN_SYNTAX_CONTRAST
    {
        return adjusted_accent;
    }
    ensure_contrast_against_pair(
        opaque_rgb(caret),
        opaque_gutter_bg,
        opaque_bg,
        dark_mode,
        MIN_SYNTAX_CONTRAST,
    )
}

fn ensure_contrast(color: Color32, bg: Color32, dark_mode: bool, min_contrast: f32) -> Color32 {
    if contrast_ratio(color, bg) >= min_contrast {
        return color;
    }
    let (hue, sat, mut lum) = theme::rgb_to_hsl(color.r(), color.g(), color.b());
    let step = if dark_mode { 0.03 } else { -0.03 };
    let mut candidate = color;
    for _ in 0..24 {
        lum = (lum + step).clamp(0.10, 0.94);
        candidate = hsl_to_color32(hue, sat, lum);
        if contrast_ratio(candidate, bg) >= min_contrast {
            return candidate;
        }
    }
    candidate
}

fn ensure_contrast_against_pair(
    color: Color32,
    first_bg: Color32,
    second_bg: Color32,
    dark_mode: bool,
    min_contrast: f32,
) -> Color32 {
    if contrast_ratio(color, first_bg) >= min_contrast
        && contrast_ratio(color, second_bg) >= min_contrast
    {
        return color;
    }
    let (hue, sat, mut lum) = theme::rgb_to_hsl(color.r(), color.g(), color.b());
    let step = if dark_mode { 0.03 } else { -0.03 };
    let mut candidate = color;
    for _ in 0..24 {
        lum = (lum + step).clamp(0.10, 0.94);
        candidate = hsl_to_color32(hue, sat, lum);
        if contrast_ratio(candidate, first_bg) >= min_contrast
            && contrast_ratio(candidate, second_bg) >= min_contrast
        {
            return candidate;
        }
    }
    candidate
}

fn opaque_rgb(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

fn blend_over(fg: Color32, bg: Color32) -> Color32 {
    let [r, g, b, alpha] = fg.to_srgba_unmultiplied();
    let [bg_r, bg_g, bg_b, _] = bg.to_srgba_unmultiplied();
    let alpha_norm = f32::from(alpha) / 255.0;
    let inv = 1.0 - alpha_norm;
    Color32::from_rgb(
        (f32::from(r) * alpha_norm + f32::from(bg_r) * inv).round() as u8,
        (f32::from(g) * alpha_norm + f32::from(bg_g) * inv).round() as u8,
        (f32::from(b) * alpha_norm + f32::from(bg_b) * inv).round() as u8,
    )
}

fn blend_rgb(first: Color32, second: Color32, weight_second: f32) -> Color32 {
    let weight = weight_second.clamp(0.0, 1.0);
    let inv = 1.0 - weight;
    Color32::from_rgb(
        (f32::from(first.r()) * inv + f32::from(second.r()) * weight).round() as u8,
        (f32::from(first.g()) * inv + f32::from(second.g()) * weight).round() as u8,
        (f32::from(first.b()) * inv + f32::from(second.b()) * weight).round() as u8,
    )
}

fn rgb_distance(first: Color32, second: Color32) -> f32 {
    let dr = f32::from(first.r()) - f32::from(second.r());
    let dg = f32::from(first.g()) - f32::from(second.g());
    let db = f32::from(first.b()) - f32::from(second.b());
    (dr * dr + dg * dg + db * db).sqrt()
}

fn relative_luminance(color: Color32) -> f32 {
    fn linear(channel: u8) -> f32 {
        let scaled = f32::from(channel) / 255.0;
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

fn hsl_to_color32(hue_deg: f32, sat: f32, lum: f32) -> Color32 {
    let hue = ((hue_deg % 360.0) + 360.0) % 360.0;
    let sat = sat.clamp(0.0, 1.0);
    let lum = lum.clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * lum - 1.0).abs()) * sat;
    let sector = hue / 60.0;
    let secondary = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
    let (r1, g1, b1) = match sector as u32 {
        0 => (chroma, secondary, 0.0),
        1 => (secondary, chroma, 0.0),
        2 => (0.0, chroma, secondary),
        3 => (0.0, secondary, chroma),
        4 => (secondary, 0.0, chroma),
        _ => (chroma, 0.0, secondary),
    };
    let match_lum = lum - chroma * 0.5;
    Color32::from_rgb(
        ((r1 + match_lum).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((g1 + match_lum).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((b1 + match_lum).clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests;
