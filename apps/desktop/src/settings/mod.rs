//! Persisted desktop application settings, atomic JSON save, and managed background images.
//!
//! [`Settings`] are stored per version (`settings.<version>.json`) in the platform config
//! directory and validated per field so out-of-range numeric preferences or invalid entries
//! fall back safely without resetting unrelated fields. User-selected background images are
//! downscaled and re-encoded as managed PNG files in the config directory via temporary files.

mod background;
mod schema;
pub(crate) use crate::theme::IconStyle;
pub(crate) use background::*;

use crate::{palette, theme};
use eframe::egui;
use eqntide::tikz::{TikzEngine, DEFAULT_TIKZ_DPI};
use image::{
    codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder},
    imageops::FilterType,
    ExtendedColorType, ImageEncoder, ImageReader,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Component, Path, PathBuf},
};

/// Allowed UI zoom range.
pub(crate) const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 1.5..=4.0;
/// Allowed equation export font size range in points.
pub(crate) const FONT_PT_RANGE: std::ops::RangeInclusive<f32> = 6.0..=72.0;
/// Allowed `LaTeX source` editor font size range in points.
pub(crate) const LATEX_FONT_PT_RANGE: std::ops::RangeInclusive<f32> = 8.0..=32.0;
/// Allowed TikZ preview zoom range.
pub(crate) const TIKZ_ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.2..=4.0;
/// Allowed fraction of the TikZ workspace reserved for source code.
pub(crate) const TIKZ_SPLIT_RATIO_RANGE: std::ops::RangeInclusive<f32> = 0.2..=0.8;
/// DPI choices offered by the TikZ footer.
pub(crate) const TIKZ_DPI_CHOICES: [u32; 3] = [150, DEFAULT_TIKZ_DPI, 600];
/// Default UI zoom factor.
pub(crate) const DEFAULT_ZOOM: f32 = 2.0;
/// Default equation export font size in points.
pub(crate) const DEFAULT_FONT_PT: f32 = 12.0;
/// Default `LaTeX source` editor font size in points.
pub(crate) const DEFAULT_LATEX_FONT_PT: f32 = theme::UI_FONT_SIZE;
/// Default equal split between TikZ source and preview.
pub(crate) const DEFAULT_TIKZ_SPLIT_RATIO: f32 = 0.5;
/// Default opacity for the translucent overlay over a custom background image.
pub(crate) const DEFAULT_BACKGROUND_OPACITY: f32 = 0.81;
/// Allowed range for the background overlay opacity.
pub(crate) const BACKGROUND_OPACITY_RANGE: std::ops::RangeInclusive<f32> = 0.38..=1.0;
/// Default opacity for the Equation Canvas and LaTeX source box over a custom background image.
pub(crate) const DEFAULT_CANVAS_OPACITY: f32 = 1.0;
/// Allowed range for the Equation Canvas and LaTeX source box opacity.
pub(crate) const CANVAS_OPACITY_RANGE: std::ops::RangeInclusive<f32> = 0.38..=1.0;
/// Maximum edge length (in pixels) retained when importing a custom background image.
pub(crate) const MAX_BACKGROUND_EDGE: u32 = 2560;
/// Default TikZ preview zoom factor.
const DEFAULT_TIKZ_ZOOM: f32 = 1.0;
const MANAGED_BACKGROUND_PREFIX: &str = "app-background-";

/// Output format used by the equation editor and persisted preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DocumentTarget {
    /// Native Office equation markup.
    #[default]
    Omml,
    /// Embedded MathType object.
    Mathtype,
}

impl DocumentTarget {
    /// Recognizes the stable settings and Office bridge identifiers.
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        match code {
            "omml" => Some(Self::Omml),
            "mathtype" => Some(Self::Mathtype),
            _ => None,
        }
    }

    /// Returns the identifier used by the Office bridge.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Omml => "omml",
            Self::Mathtype => "mathtype",
        }
    }
}

/// Background image loaded for immediate display before attaching a settings file.
pub struct PreparedBackground {
    /// Sanitized file name for the managed background asset.
    pub filename: String,
    /// Unmultiplied RGBA pixel image ready for upload to egui.
    pub image: egui::ColorImage,
    /// Dominant chromatic accent RGB seed extracted from the image, if chromatic.
    pub accent: Option<[u8; 3]>,
}

/// Newly imported managed background PNG, decoded RGBA dimensions, and extracted accent seed.
pub(crate) struct ImportedBackground {
    /// Managed PNG filename stored beside the active settings file.
    pub(crate) filename: String,
    /// Decoded unmultiplied RGBA pixel buffer.
    pub(crate) rgba: Vec<u8>,
    /// Decoded image width in pixels.
    pub(crate) width: u32,
    /// Decoded image height in pixels.
    pub(crate) height: u32,
    /// Dominant chromatic accent RGB seed extracted from the image, if chromatic.
    pub(crate) accent: Option<[u8; 3]>,
}

/// Decoded RGBA pixels from an existing managed background PNG plus its extracted accent seed.
pub(crate) struct LoadedBackground {
    /// Decoded unmultiplied RGBA pixel buffer.
    pub(crate) rgba: Vec<u8>,
    /// Decoded image width in pixels.
    pub(crate) width: u32,
    /// Decoded image height in pixels.
    pub(crate) height: u32,
    /// Dominant chromatic accent RGB seed extracted from the image, if chromatic.
    pub(crate) accent: Option<[u8; 3]>,
}

/// Application background display mode persisted to disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BackgroundMode {
    /// Standard opaque Ayu Light/Dark neutral background.
    #[default]
    Solid,
    /// Custom imported wallpaper image with adjustable overlay scrim.
    Image,
}

/// Application color theme preference persisted to disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// Convert this setting into egui's theme preference.
    pub(crate) fn to_egui(self) -> egui::ThemePreference {
        match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        }
    }

    /// Convert this setting into egui's native window frame theme command target.
    pub(crate) fn to_system_theme(self) -> egui::SystemTheme {
        match self {
            Self::System => egui::SystemTheme::SystemDefault,
            Self::Light => egui::SystemTheme::Light,
            Self::Dark => egui::SystemTheme::Dark,
        }
    }

    /// Derive a concrete [`ThemeMode`] from the currently resolved egui theme.
    pub(crate) fn from_egui_theme(theme: egui::Theme) -> Self {
        match theme {
            egui::Theme::Light => Self::Light,
            egui::Theme::Dark => Self::Dark,
        }
    }
}

/// Which editor pane receives initial keyboard focus when the desktop app starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StartupFocus {
    #[default]
    Canvas,
    Latex,
}

/// File format used when saving outside an Office session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StandaloneSaveFormat {
    /// Transparent PNG image.
    #[default]
    Png,
    /// Vector EMF image.
    Emf,
    /// MathML XML document.
    Mathml,
}

/// Standalone TikZ export format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TikzSaveFormat {
    /// PNG with embedded TikZ source.
    #[default]
    Png,
    /// Vector SVG with outlined text.
    Svg,
    /// Composed LaTeX document.
    Tex,
}

impl TikzSaveFormat {
    /// File extension for the native save dialog.
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Tex => "tex",
        }
    }
}

/// Persisted user preferences and workspace defaults for the desktop application.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub(crate) zoom: f32,
    pub(crate) theme: ThemeMode,
    /// Desktop interface language persisted as its locale code.
    pub(crate) language: crate::i18n::Language,
    /// Icon style (`math` or `outline`) used in the sidebar and symbol palette.
    pub(crate) icon_style: IconStyle,
    /// Display/preview symbol notation (`textbook` by default or `ams`).
    pub(crate) symbol_notation: eqntide::SymbolNotation,
    /// Active application background display mode (`solid` or `image`).
    pub(crate) background_mode: BackgroundMode,
    pub(crate) background_image: Option<String>,
    pub(crate) background_opacity: f32,
    /// Opacity applied to Equation Canvas and LaTeX source surfaces over a custom background image.
    pub(crate) canvas_opacity: f32,
    /// Whether UI and canvas accents adapt to the imported background image seed.
    pub(crate) background_accent_enabled: bool,
    /// Cached RGB accent seed extracted from the managed background image.
    pub(crate) background_accent: Option<[u8; 3]>,
    pub(crate) startup_focus: StartupFocus,
    /// Whether to paint a MathType-style horizontal underline along the active insertion region.
    pub(crate) caret_underline: bool,
    pub(crate) font_pt: f32,
    /// Independent Batch DOCX size; None selects contextual Auto sizing.
    pub(crate) batch_font_pt: Option<f32>,
    /// Monospace font size (pt) used inside the `LaTeX source` editor box.
    pub(crate) latex_font_pt: f32,
    pub(crate) target: DocumentTarget,
    /// Active standalone export format.
    pub(crate) save_format: StandaloneSaveFormat,
    /// Preferred engine for new TikZ figures.
    pub(crate) tikz_engine: TikzEngine,
    /// Preferred PNG resolution for new TikZ figures.
    pub(crate) tikz_dpi: u32,
    /// Magnification of the TikZ preview.
    pub(crate) tikz_zoom: f32,
    /// Fraction of the available pane width used by the TikZ source editor.
    pub(crate) tikz_split_ratio: f32,
    /// Preferred standalone TikZ export format.
    pub(crate) tikz_save_format: TikzSaveFormat,
    pub(crate) category: String,
    /// Whether category labels are hidden in the compact sidebar.
    pub(crate) sidebar_collapsed: bool,
    /// Sparse overrides for customizable palette keyboard shortcuts (`source -> Some(chord) | None`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) palette_shortcuts: BTreeMap<String, Option<String>>,
    pub(crate) batch_target: usize,
    pub(crate) batch_overwrite: bool,
    /// Optional custom directory where exported error report bundles are saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) error_report_dir: Option<String>,
    /// Whether manual update checks also consider published prereleases.
    pub(crate) include_prerelease_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom: DEFAULT_ZOOM,
            theme: ThemeMode::System,
            language: crate::i18n::Language::En,
            icon_style: IconStyle::Math,
            symbol_notation: eqntide::SymbolNotation::Textbook,
            background_mode: BackgroundMode::Solid,
            background_image: None,
            background_opacity: DEFAULT_BACKGROUND_OPACITY,
            canvas_opacity: DEFAULT_CANVAS_OPACITY,
            background_accent_enabled: true,
            background_accent: None,
            startup_focus: StartupFocus::Canvas,
            caret_underline: false,
            font_pt: DEFAULT_FONT_PT,
            batch_font_pt: None,
            latex_font_pt: DEFAULT_LATEX_FONT_PT,
            target: DocumentTarget::default(),
            save_format: StandaloneSaveFormat::default(),
            tikz_engine: TikzEngine::default(),
            tikz_dpi: DEFAULT_TIKZ_DPI,
            tikz_zoom: DEFAULT_TIKZ_ZOOM,
            tikz_split_ratio: DEFAULT_TIKZ_SPLIT_RATIO,
            tikz_save_format: TikzSaveFormat::default(),
            category: palette::DEFAULT_GROUP.into(),
            sidebar_collapsed: false,
            palette_shortcuts: BTreeMap::new(),
            batch_target: 0,
            batch_overwrite: false,
            error_report_dir: None,
            include_prerelease_updates: false,
        }
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::Object(map) => Ok(Self::merge_from_object(&map)),
            _ => Err(serde::de::Error::custom("expected settings JSON object")),
        }
    }
}

impl Settings {
    /// Locate the active versioned settings path under the EqnTide config directory.
    #[cfg(test)]
    pub(crate) fn default_path() -> Option<PathBuf> {
        eqntide::config::settings_json_path()
    }

    /// Locate the platform-standard default error report folder (`<data_local_dir>/error-reports`).
    pub(crate) fn default_error_report_dir() -> Option<PathBuf> {
        eqntide::config::default_error_report_dir()
    }

    /// Resolve the active error report directory from `error_report_dir` or the platform default.
    pub(crate) fn resolved_error_report_dir(&self) -> Option<PathBuf> {
        self.error_report_dir
            .as_deref()
            .and_then(sanitize_error_report_dir)
            .map(PathBuf::from)
            .or_else(Self::default_error_report_dir)
    }

    /// Merge only intersecting keys from a parsed JSON object using per-field validation.
    pub(crate) fn merge_from_object(raw: &serde_json::Map<String, serde_json::Value>) -> Self {
        schema::merge_from_object(raw)
    }

    /// Resolves the adaptive accent for a successfully loaded background image.
    pub(crate) fn active_background_accent(
        &self,
        image_loaded: bool,
        extracted_seed: Option<[u8; 3]>,
    ) -> Option<[u8; 3]> {
        if image_loaded
            && self.background_mode == BackgroundMode::Image
            && self.background_accent_enabled
        {
            self.background_accent.or(extracted_seed)
        } else {
            None
        }
    }

    /// Clamp fields to valid ranges and normalize fallbacks by value.
    pub(crate) fn sanitized(mut self) -> Self {
        self.sanitize();
        self
    }

    /// Clamp numeric settings, normalize palette selections, and drop unsafe paths in place.
    pub(crate) fn sanitize(&mut self) {
        schema::sanitize_settings(self);
    }

    /// Load and sanitize settings from `path`, falling back to defaults when missing or invalid.
    pub(crate) fn load_from_path(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                Ok(serde_json::Value::Object(map)) => Self::merge_from_object(&map),
                Ok(_) => {
                    eprintln!(
                        "Failed to parse settings {}: expected JSON object",
                        path.display()
                    );
                    Self::default()
                }
                Err(err) => {
                    eprintln!("Failed to parse settings {}: {err}", path.display());
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                eprintln!("Failed to read settings {}: {err}", path.display());
                Self::default()
            }
        }
    }

    /// Load, migrate, or reconcile versioned settings in `config_dir` for `current_version`.
    pub(crate) fn load_or_migrate_in_dir(
        config_dir: &Path,
        current_version: &str,
    ) -> (Self, PathBuf) {
        schema::load_or_migrate_in_dir(config_dir, current_version)
    }

    /// Persist settings to `path` via an fsynced sibling temporary file.
    pub(crate) fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        let parent = config_parent_dir(path);
        std::fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(temp.as_file_mut(), self).map_err(std::io::Error::other)?;
        temp.as_file_mut().write_all(b"\n")?;
        temp.as_file_mut().sync_all()?;
        temp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }
}

/// Accept only non-empty, null-byte-free, absolute directory paths for error reports.
pub(crate) fn sanitize_error_report_dir(raw: &str) -> Option<String> {
    eqntide::config::sanitize_error_report_dir(raw).map(|path| path.to_string_lossy().into_owned())
}

fn config_parent_dir(settings_path: &Path) -> &Path {
    settings_path
        .parent()
        .filter(|parent_path| !parent_path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

#[cfg(test)]
mod tests;
