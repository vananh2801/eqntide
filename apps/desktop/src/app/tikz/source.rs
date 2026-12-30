//! Office TikZ sources and decoded preview texture uploads.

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
use image::{ImageFormat, ImageReader, RgbaImage};
use serde_json::Value;
use std::io::Cursor;

impl App {
    /// Selects the TikZ workspace and initializes a blank figure on first use.
    pub(in crate::app) fn activate_tikz_tab(&mut self) {
        self.tikz.initialize(&self.persisted);
        self.navigation.tab = AppTab::Tikz;
    }

    /// Uses a window request or session snapshot to open a TikZ figure.
    pub(in crate::app) fn load_tikz_source(&mut self, ctx: &egui::Context, value: &Value) {
        self.reset_tikz_completion();
        self.activate_tikz_tab();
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
            let result = eqntide::base64_decode(encoded)
                .ok_or_else(|| StatusMessage::from(TextKey::TikzInvalidPreview))
                .and_then(|png| {
                    let embedded =
                        tikz::extract_tikz_metadata_from_png(&png).map_err(preview_error)?;
                    let (metadata, png) = match embedded {
                        Some(metadata) => (metadata, png),
                        None => {
                            let tagged = tikz::embed_tikz_metadata_in_png(&png, &source)
                                .map_err(preview_error)?;
                            (source, tagged)
                        }
                    };
                    let raster = Raster::decode(png, metadata)?;
                    Ok(raster.upload(ctx))
                });
            match result {
                Ok(preview) => self.tikz.preview = Some(preview),
                Err(error) => self.tikz.set_notice(error),
            }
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

/// A decoded PNG awaiting upload on the UI thread.
pub(super) struct Raster {
    png: Vec<u8>,
    pixels: RgbaImage,
    source: TikzSourceMetadata,
}

impl Raster {
    /// Decode PNG pixels while preserving the original encoded PNG.
    pub(super) fn decode(png: Vec<u8>, source: TikzSourceMetadata) -> Result<Self, StatusMessage> {
        let pixels = ImageReader::with_format(Cursor::new(&png), ImageFormat::Png)
            .decode()
            .map_err(preview_error)?
            .into_rgba8();
        Ok(Self {
            png,
            pixels,
            source,
        })
    }

    /// Upload the preview within the renderer's texture-size limit.
    pub(super) fn upload(self, ctx: &egui::Context) -> Preview {
        let (width, height) = self.pixels.dimensions();
        let size_pt =
            egui::vec2(width as f32, height as f32) * 72.0 / self.source.dpi.max(1) as f32;
        let limit = ctx.input(|input| input.max_texture_side) as u32;
        let pixels = if width.max(height) > limit {
            image::DynamicImage::ImageRgba8(self.pixels)
                .thumbnail(limit, limit)
                .into_rgba8()
        } else {
            self.pixels
        };
        let size = [pixels.width() as usize, pixels.height() as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, pixels.as_raw());
        Preview {
            source: self.source,
            texture: ctx.load_texture("tikz-preview", image, egui::TextureOptions::LINEAR),
            png: self.png.into(),
            size_pt,
        }
    }
}

fn preview_error(error: impl std::fmt::Display) -> StatusMessage {
    StatusMessage::format(TextKey::TikzPreviewError, &[("error", &error.to_string())])
}
