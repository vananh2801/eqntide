//! Office TikZ sources, off-thread PNG preparation, and texture uploads.

use super::compile::CompilePurpose;
use super::state::{Preview, INITIAL_CODE};
use crate::{
    app::{App, AppTab},
    i18n::TextKey,
    status::StatusMessage,
};
use eframe::egui;
use eqntide::tikz::{self, TikzEngine, TikzSourceMetadata};
use eqntide_bridge::DesktopWindowRequest;
use image::{ImageFormat, ImageReader};
use serde_json::Value;
use std::{
    io::Cursor,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

impl App {
    /// Selects the TikZ workspace and initializes a blank figure on first use.
    pub(in crate::app) fn activate_tikz_tab(&mut self) {
        self.tikz.initialize(&self.persisted);
        if self.navigation.tab != AppTab::Tikz && self.tikz.saved_code_selection.is_some() {
            self.tikz.restore_code_selection = true;
        }
        self.navigation.tab = AppTab::Tikz;
    }

    /// Uses a window request or session snapshot to open a TikZ figure.
    pub(in crate::app) fn load_tikz_source(&mut self, ctx: &egui::Context, value: &Value) {
        self.reset_tikz_completion();
        self.activate_tikz_tab();
        self.tikz.update_max_texture_side(ctx);
        let preview = value["tikz_preview_png_base64"].as_str();
        let code = value["tikz_code"]
            .as_str()
            .filter(|code| !code.trim().is_empty());
        let source = TikzSourceMetadata {
            v: tikz::TIKZ_METADATA_VERSION,
            code: eqntide::latex::normalize_source_lines(code.unwrap_or(INITIAL_CODE)),
            template: value["tikz_template"]
                .as_str()
                .filter(|template| preview.is_some() || !template.is_empty())
                .map_or_else(tikz::load_tikz_template, str::to_owned),
            engine: value["tikz_engine"]
                .as_str()
                .map_or(self.persisted.tikz_engine, TikzEngine::from_str_lossy),
            dpi: value["tikz_dpi"]
                .as_u64()
                .map_or(self.persisted.tikz_dpi, |dpi| dpi.clamp(72, 600) as u32),
            background: serde_json::from_value(value["tikz_background"].clone())
                .unwrap_or_default(),
        };
        let width_pt = value["width_pt"]
            .as_f64()
            .map(|width| width as f32)
            .filter(|width| width.is_finite() && *width > 0.0);
        if value["operation"] == "edit" && code.is_some() {
            // Office may have stretched or resampled the stored raster.
            self.tikz.open(source, width_pt);
            self.start_tikz_compile(CompilePurpose::Preview);
            return;
        }
        self.tikz.open(source.clone(), width_pt);
        if let Some(encoded) = preview {
            self.start_tikz_supplied_png_prepare(encoded.to_owned(), source);
        }
    }
}

/// Indicates that an activation targets the TikZ workspace.
pub(in crate::app) fn is_tikz_request(request: &DesktopWindowRequest) -> bool {
    request.session_kind.as_deref() == Some("tikz") || request.tab.as_deref() == Some("tikz")
}

/// Retains activation details when the bridge snapshot omits them.
pub(in crate::app) fn merge_tikz_window_payload(value: &mut Value, request: DesktopWindowRequest) {
    if !is_tikz_request(&request) {
        return;
    }
    let Some(fields) = value.as_object_mut() else {
        return;
    };
    for (key, field) in [
        ("kind", Value::from("tikz")),
        ("tikz_code", Value::from(request.tikz_code)),
        ("tikz_template", Value::from(request.tikz_template)),
        ("tikz_engine", Value::from(request.tikz_engine)),
        ("tikz_dpi", Value::from(request.tikz_dpi)),
        ("tikz_background", Value::from(request.tikz_background)),
        (
            "tikz_preview_png_base64",
            Value::from(request.tikz_preview_png_base64),
        ),
    ] {
        if !field.is_null() && fields.get(key).is_none_or(Value::is_null) {
            fields.insert(key.to_owned(), field);
        }
    }
}

/// Reason off-thread PNG preparation stopped before producing display pixels.
pub(super) enum PrepareFailure {
    /// Cooperative cancellation was observed between stages.
    Cancelled,
    /// Decoding or reading the PNG failed.
    Invalid(StatusMessage),
}

/// Decoded, resized, and color-converted PNG ready for UI texture upload.
pub(super) struct PreparedPreview {
    source: TikzSourceMetadata,
    image: egui::ColorImage,
    png: Arc<[u8]>,
    size_pt: egui::Vec2,
}

impl PreparedPreview {
    /// Decodes, downscales to `max_texture_side`, and converts to `ColorImage` off the UI thread.
    pub(super) fn prepare(
        png: Arc<[u8]>,
        source: TikzSourceMetadata,
        max_texture_side: u32,
        cancel: &AtomicBool,
    ) -> Result<Self, PrepareFailure> {
        let limit = max_texture_side.max(1);
        if cancel.load(Ordering::Relaxed) {
            return Err(PrepareFailure::Cancelled);
        }
        let decoded = {
            let _timer = super::metrics::Stage::start("tikz-decode");
            ImageReader::with_format(Cursor::new(png.as_ref()), ImageFormat::Png)
                .decode()
                .map_err(|error| PrepareFailure::Invalid(preview_error_status(error)))?
                .into_rgba8()
        };
        if cancel.load(Ordering::Relaxed) {
            drop(decoded);
            return Err(PrepareFailure::Cancelled);
        }
        let (width, height) = decoded.dimensions();
        let size_pt = egui::vec2(width as f32, height as f32) * 72.0 / source.dpi.max(1) as f32;
        let _timer = super::metrics::Stage::start("tikz-prepare");
        let resized = if width.max(height) > limit {
            image::DynamicImage::ImageRgba8(decoded)
                .thumbnail(limit, limit)
                .into_rgba8()
        } else {
            decoded
        };
        if cancel.load(Ordering::Relaxed) {
            drop(resized);
            return Err(PrepareFailure::Cancelled);
        }
        let size = [resized.width() as usize, resized.height() as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, resized.as_raw());
        drop(resized);
        if cancel.load(Ordering::Relaxed) {
            return Err(PrepareFailure::Cancelled);
        }
        Ok(Self {
            source,
            image,
            png,
            size_pt,
        })
    }

    /// Returns whether the prepared display image exceeds the active renderer texture limit.
    pub(super) fn needs_reprepare(&self, current_limit: u32) -> bool {
        let current = current_limit.max(1);
        self.image.size[0].max(self.image.size[1]) > current as usize
    }

    /// Extracts the retained original PNG bytes and metadata for off-thread re-preparation.
    pub(super) fn into_reprepare_inputs(self) -> (Arc<[u8]>, TikzSourceMetadata) {
        (self.png, self.source)
    }

    /// Exposes prepared pixels for unit tests verifying alpha and clamping before upload.
    #[cfg(test)]
    pub(super) fn image(&self) -> &egui::ColorImage {
        &self.image
    }

    /// Exposes natural physical size in points for unit tests.
    #[cfg(test)]
    pub(super) fn size_pt(&self) -> egui::Vec2 {
        self.size_pt
    }

    /// Exposes retained original tagged PNG bytes for unit tests.
    #[cfg(test)]
    pub(super) fn png(&self) -> &Arc<[u8]> {
        &self.png
    }

    /// Uploads the already prepared display pixels to the renderer.
    pub(super) fn upload(self, ctx: &egui::Context) -> Preview {
        let _upload = super::metrics::Stage::start("tikz-upload");
        Preview {
            source: self.source,
            texture: ctx.load_texture("tikz-preview", self.image, egui::TextureOptions::LINEAR),
            png: self.png,
            size_pt: self.size_pt,
        }
    }
}

/// Test compatibility wrapper for isolated benchmark fixture assertions.
#[cfg(test)]
pub(super) struct Raster {
    png: Vec<u8>,
    source: TikzSourceMetadata,
}

#[cfg(test)]
impl Raster {
    /// Validates and retains PNG bytes for test upload.
    pub(super) fn decode(png: Vec<u8>, source: TikzSourceMetadata) -> Result<Self, StatusMessage> {
        let _ = tikz::read_png_dimensions(&png).map_err(preview_error_status)?;
        Ok(Self { png, source })
    }

    /// Prepares and uploads the preview against `ctx` in tests.
    pub(super) fn upload(self, ctx: &egui::Context) -> Preview {
        let limit = ctx
            .input(|input| input.max_texture_side)
            .clamp(1, u32::MAX as usize) as u32;
        PreparedPreview::prepare(
            Arc::from(self.png),
            self.source,
            limit,
            &AtomicBool::new(false),
        )
        .map_or_else(
            |_| unreachable!("validated PNG in test helper"),
            |prepared| prepared.upload(ctx),
        )
    }
}

/// Formats a localized TikZ preview decoding or metadata error.
pub(super) fn preview_error_status(error: impl std::fmt::Display) -> StatusMessage {
    StatusMessage::format(TextKey::TikzPreviewError, &[("error", &error.to_string())])
}
