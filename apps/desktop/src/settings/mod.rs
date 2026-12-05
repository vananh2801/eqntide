//! Persisted desktop application settings, atomic JSON save, and managed background images.
//!
//! [`Settings`] are stored in the platform config directory (`settings.json`) and sanitized on load
//! so out-of-range numeric preferences or invalid palette entries fall back
//! safely to defaults. User-selected background images are downscaled and re-encoded as managed
//! PNG files beside `settings.json` via temporary files so crashes never corrupt stored assets.

mod background;
pub(crate) use background::*;

use crate::{batch, palette, shortcuts, theme};
use eframe::egui;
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
/// Default UI zoom factor.
pub(crate) const DEFAULT_ZOOM: f32 = 2.0;
/// Default equation export font size in points.
pub(crate) const DEFAULT_FONT_PT: f32 = 12.0;
/// Default `LaTeX source` editor font size in points.
pub(crate) const DEFAULT_LATEX_FONT_PT: f32 = theme::UI_FONT_SIZE;
/// Default clipboard/document conversion target identifier.
pub(crate) const DEFAULT_TARGET: &str = "omml";
/// Maximum number of recent palette symbols persisted in settings.
pub(crate) const MAX_RECENT_PALETTE: usize = 24;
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
const MANAGED_BACKGROUND_PREFIX: &str = "app-background-";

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
    /// Managed PNG filename stored beside `settings.json`.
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

    /// Derive a concrete [`ThemeMode`] from the currently resolved egui theme.
    pub(crate) fn from_egui_theme(theme: egui::Theme) -> Self {
        match theme {
            egui::Theme::Light => Self::Light,
            egui::Theme::Dark => Self::Dark,
        }
    }
}

/// Which editor pane receives initial keyboard focus when the desktop app starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StartupFocus {
    #[default]
    Canvas,
    Latex,
}

impl<'de> Deserialize<'de> for StartupFocus {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Option::<String>::deserialize(deserializer)?;
        Ok(match raw.as_deref() {
            Some("latex") => Self::Latex,
            _ => Self::Canvas,
        })
    }
}

/// Persisted user preferences and workspace defaults for the desktop application.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Settings {
    pub(crate) zoom: f32,
    pub(crate) theme: ThemeMode,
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
    pub(crate) font_pt: f32,
    /// Independent Batch DOCX size; None selects contextual Auto sizing.
    pub(crate) batch_font_pt: Option<f32>,
    /// Monospace font size (pt) used inside the `LaTeX source` editor box.
    pub(crate) latex_font_pt: f32,
    pub(crate) target: String,
    pub(crate) category: String,
    pub(crate) recent_palette: Vec<String>,
    /// Sparse overrides for customizable palette keyboard shortcuts (`source -> Some(chord) | None`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) palette_shortcuts: BTreeMap<String, Option<String>>,
    pub(crate) batch_target: usize,
    pub(crate) batch_overwrite: bool,
    /// Optional custom directory where exported error report bundles are saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) error_report_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom: DEFAULT_ZOOM,
            theme: ThemeMode::System,
            background_mode: BackgroundMode::Solid,
            background_image: None,
            background_opacity: DEFAULT_BACKGROUND_OPACITY,
            canvas_opacity: DEFAULT_CANVAS_OPACITY,
            background_accent_enabled: true,
            background_accent: None,
            startup_focus: StartupFocus::Canvas,
            font_pt: DEFAULT_FONT_PT,
            batch_font_pt: None,
            latex_font_pt: DEFAULT_LATEX_FONT_PT,
            target: DEFAULT_TARGET.into(),
            category: palette::DEFAULT_GROUP.into(),
            recent_palette: Vec::new(),
            palette_shortcuts: BTreeMap::new(),
            batch_target: 0,
            batch_overwrite: false,
            error_report_dir: None,
        }
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(default)]
        struct RawSettings {
            zoom: f32,
            theme: ThemeMode,
            #[serde(deserialize_with = "deserialize_optional_background_mode")]
            background_mode: Option<BackgroundMode>,
            background_image: Option<String>,
            background_opacity: f32,
            canvas_opacity: f32,
            background_accent_enabled: bool,
            background_accent: Option<[u8; 3]>,
            startup_focus: StartupFocus,
            font_pt: f32,
            batch_font_pt: Option<f32>,
            latex_font_pt: f32,
            target: String,
            category: String,
            recent_palette: Vec<String>,
            #[serde(deserialize_with = "deserialize_palette_shortcuts")]
            palette_shortcuts: BTreeMap<String, Option<String>>,
            batch_target: usize,
            batch_overwrite: bool,
            error_report_dir: Option<String>,
        }

        impl Default for RawSettings {
            fn default() -> Self {
                let defaults = Settings::default();
                Self {
                    zoom: defaults.zoom,
                    theme: defaults.theme,
                    background_mode: None,
                    background_image: defaults.background_image,
                    background_opacity: defaults.background_opacity,
                    canvas_opacity: defaults.canvas_opacity,
                    background_accent_enabled: defaults.background_accent_enabled,
                    background_accent: defaults.background_accent,
                    startup_focus: defaults.startup_focus,
                    font_pt: defaults.font_pt,
                    batch_font_pt: defaults.batch_font_pt,
                    latex_font_pt: defaults.latex_font_pt,
                    target: defaults.target,
                    category: defaults.category,
                    recent_palette: defaults.recent_palette,
                    palette_shortcuts: defaults.palette_shortcuts,
                    batch_target: defaults.batch_target,
                    batch_overwrite: defaults.batch_overwrite,
                    error_report_dir: defaults.error_report_dir,
                }
            }
        }

        let raw = RawSettings::deserialize(deserializer)?;
        let sanitized_bg = raw
            .background_image
            .as_deref()
            .and_then(sanitize_background_filename);
        let sanitized_error_report_dir = raw
            .error_report_dir
            .as_deref()
            .and_then(sanitize_error_report_dir);
        let background_mode = match raw.background_mode {
            Some(mode) => mode,
            None => {
                if sanitized_bg.is_some() {
                    BackgroundMode::Image
                } else {
                    BackgroundMode::Solid
                }
            }
        };

        Ok(Self {
            zoom: raw.zoom,
            theme: raw.theme,
            background_mode,
            background_image: sanitized_bg,
            background_opacity: raw.background_opacity,
            canvas_opacity: raw.canvas_opacity,
            background_accent_enabled: raw.background_accent_enabled,
            background_accent: raw.background_accent,
            startup_focus: raw.startup_focus,
            font_pt: raw.font_pt,
            batch_font_pt: raw.batch_font_pt,
            latex_font_pt: raw.latex_font_pt,
            target: raw.target,
            category: raw.category,
            recent_palette: raw.recent_palette,
            palette_shortcuts: raw.palette_shortcuts,
            batch_target: raw.batch_target,
            batch_overwrite: raw.batch_overwrite,
            error_report_dir: sanitized_error_report_dir,
        })
    }
}

impl Settings {
    /// Locate the platform-standard `settings.json` path under the EqnTide config directory.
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

    /// Clamp fields to valid ranges and normalize fallbacks by value.
    pub(crate) fn sanitized(mut self) -> Self {
        self.sanitize();
        self
    }

    /// Clamp numeric settings, normalize palette selections, and drop unsafe paths in place.
    pub(crate) fn sanitize(&mut self) {
        self.zoom = if self.zoom.is_finite() {
            let clamped = self.zoom.clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
            (clamped * 100.0).round() / 100.0
        } else {
            DEFAULT_ZOOM
        };

        self.batch_font_pt = self
            .batch_font_pt
            .filter(|points| points.is_finite())
            .map(|points| {
                (points.clamp(*FONT_PT_RANGE.start(), *FONT_PT_RANGE.end()) * 2.0).round() / 2.0
            });

        self.font_pt = if self.font_pt.is_finite() {
            let clamped = self
                .font_pt
                .clamp(*FONT_PT_RANGE.start(), *FONT_PT_RANGE.end());
            (clamped * 2.0).round() / 2.0
        } else {
            DEFAULT_FONT_PT
        };

        self.latex_font_pt = if self.latex_font_pt.is_finite() {
            let clamped = self
                .latex_font_pt
                .clamp(*LATEX_FONT_PT_RANGE.start(), *LATEX_FONT_PT_RANGE.end());
            (clamped * 2.0).round() / 2.0
        } else {
            DEFAULT_LATEX_FONT_PT
        };

        if self.target != "omml" && self.target != "mathtype" {
            self.target = DEFAULT_TARGET.into();
        }

        let mut deduped: Vec<&'static str> = Vec::with_capacity(MAX_RECENT_PALETTE);
        for source in &self.recent_palette {
            if let Some(canonical) = palette::canonical_source(source) {
                if !deduped.contains(&canonical) {
                    deduped.push(canonical);
                    if deduped.len() == MAX_RECENT_PALETTE {
                        break;
                    }
                }
            }
        }
        self.recent_palette = deduped.into_iter().map(str::to_owned).collect();

        self.palette_shortcuts = shortcuts::sanitize_overrides(&self.palette_shortcuts);

        let valid_category = palette::ui_group(&self.category).is_some()
            && (self.category != palette::RECENT_GROUP || !self.recent_palette.is_empty());
        if !valid_category {
            self.category = palette::DEFAULT_GROUP.into();
        }

        if self.batch_target >= batch::TARGETS.len() {
            self.batch_target = 0;
        }

        self.background_image = self
            .background_image
            .as_deref()
            .and_then(sanitize_background_filename);
        if self.background_image.is_none() {
            self.background_mode = BackgroundMode::Solid;
            self.background_accent = None;
        }
        self.background_opacity = if self.background_opacity.is_finite() {
            let clamped = self.background_opacity.clamp(
                *BACKGROUND_OPACITY_RANGE.start(),
                *BACKGROUND_OPACITY_RANGE.end(),
            );
            (clamped * 100.0).round() / 100.0
        } else {
            DEFAULT_BACKGROUND_OPACITY
        };
        self.canvas_opacity = if self.canvas_opacity.is_finite() {
            let clamped = self
                .canvas_opacity
                .clamp(*CANVAS_OPACITY_RANGE.start(), *CANVAS_OPACITY_RANGE.end());
            (clamped * 100.0).round() / 100.0
        } else {
            DEFAULT_CANVAS_OPACITY
        };

        self.error_report_dir = self
            .error_report_dir
            .as_deref()
            .and_then(sanitize_error_report_dir);
    }

    /// Return the deduplicated list of canonical palette snippets from `recent_palette`.
    pub(crate) fn resolved_recent_palette(&self) -> Vec<&'static str> {
        let mut resolved = Vec::with_capacity(MAX_RECENT_PALETTE);
        for source in &self.recent_palette {
            if let Some(canonical) = palette::canonical_source(source) {
                if !resolved.contains(&canonical) {
                    resolved.push(canonical);
                    if resolved.len() == MAX_RECENT_PALETTE {
                        break;
                    }
                }
            }
        }
        resolved
    }

    /// Load and sanitize settings from `path`, falling back to defaults when missing or invalid.
    pub(crate) fn load_from_path(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<Self>(&raw) {
                Ok(settings) => settings.sanitized(),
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

fn deserialize_optional_background_mode<'de, D>(
    deserializer: D,
) -> Result<Option<BackgroundMode>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("solid") => Some(BackgroundMode::Solid),
        Some("image") => Some(BackgroundMode::Image),
        _ => None,
    })
}

fn deserialize_palette_shortcuts<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<BTreeMap<String, Option<String>>>::deserialize(deserializer)?.unwrap_or_default())
}

fn config_parent_dir(settings_path: &Path) -> &Path {
    settings_path
        .parent()
        .filter(|parent_path| !parent_path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

#[cfg(test)]
mod tests;
