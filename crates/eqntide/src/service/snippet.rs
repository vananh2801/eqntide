//! Selective snippet encoding and returned artifact bytes.

use super::*;
use crate::docx::pptx_omml::build_omml_pptx;
use crate::{mathml_to_mtef_bytes, mathml_to_omml_xml, render_emf_with_mtef, render_preview};

/// Convert a single equation snippet between supported formats (`omml`, `mathtype`,
/// `flat_opc_*`, `mathml`, `latex`, `emf`, `png`, `picture`, `pptx_omml`).
pub fn convert_snippet(
    req: &ConvertSnippetRequest,
) -> std::result::Result<ConvertSnippetResponse, ServiceError> {
    if !req.font_pt.is_finite() || !(1.0..=200.0).contains(&req.font_pt) {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "font_pt must be a finite number between 1.0 and 200.0",
        ));
    }
    let decoded = decode_input_with_source(&req.data, req.from.as_str()).map_err(|err| {
        ServiceError::new(
            ServiceErrorKind::Unsupported,
            format!("failed to parse input equation: {err}"),
        )
    })?;
    let math = decoded.math;
    let verified_source = decoded.verified_source;
    let display_math = crate::apply_symbol_notation(&math, req.symbol_notation);
    let mut response = ConvertSnippetResponse {
        result: String::new(),
        target_mode: None,
        artifacts: Vec::new(),
        omml: None,
        mathml: None,
        latex: None,
        width_pt: None,
        height_pt: None,
        depth_pt: None,
    };
    response.result = match req.to.as_str() {
        "flat_opc_omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, req.font_pt)
        }
        "flat_opc_mathtype" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            mathml_to_flat_opc_with_source(
                &math,
                FlatOpcMode::ModernMathtypeOleEmf,
                req.font_pt,
                req.symbol_notation,
                verified_source.as_deref(),
            )
            .map(|packaged| {
                response.width_pt = packaged.width_pt;
                response.height_pt = packaged.height_pt;
                response.depth_pt = packaged.depth_pt;
                packaged.xml
            })
        }
        "mathtype" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            mathml_to_flat_opc_with_source(
                &math,
                FlatOpcMode::ModernMathtypeOleEmf,
                req.font_pt,
                req.symbol_notation,
                verified_source.as_deref(),
            )
            .map(|packaged| {
                if let Some(emf) = packaged.emf {
                    response.artifacts.push(GeneratedArtifact {
                        kind: ArtifactKind::Emf,
                        bytes: emf,
                        best_effort: true,
                    });
                }
                response.width_pt = packaged.width_pt;
                response.height_pt = packaged.height_pt;
                response.depth_pt = packaged.depth_pt;
                packaged.xml
            })
        }
        "picture" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            let mtef = build_optional_mtef(&math, req.symbol_notation, verified_source.as_deref());
            let pic = render_emf_with_mtef(&display_math, req.font_pt, mtef.as_deref()).map_err(
                |err| {
                    ServiceError::new(
                        ServiceErrorKind::Execution,
                        format!("EMF render failed: {err}"),
                    )
                },
            )?;
            let png = render_preview(&display_math, req.font_pt).map_err(|err| {
                ServiceError::new(
                    ServiceErrorKind::Execution,
                    format!("PNG render failed: {err}"),
                )
            })?;
            response.artifacts = vec![
                GeneratedArtifact {
                    kind: ArtifactKind::Emf,
                    bytes: pic.emf,
                    best_effort: false,
                },
                GeneratedArtifact {
                    kind: ArtifactKind::Png,
                    bytes: png.png,
                    best_effort: false,
                },
            ];
            response.target_mode = Some("mathtype".into());
            response.width_pt = Some(pic.width_pt);
            response.height_pt = Some(pic.height_pt);
            response.depth_pt = Some(pic.depth_pt);
            response.mathml = Some(math.to_xml());
            response.latex = Some(verified_source.clone().unwrap_or_else(|| math.to_latex()));
            Ok(String::new())
        }
        "pptx_omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            let omml = mathml_to_omml_xml(&math).map_err(|err| {
                ServiceError::new(
                    ServiceErrorKind::Execution,
                    format!("OMML conversion failed: {err}"),
                )
            })?;
            let pptx_bytes = build_omml_pptx(&math, req.font_pt).map_err(|err| {
                ServiceError::new(
                    ServiceErrorKind::Execution,
                    format!("PPTX build failed: {err}"),
                )
            })?;
            response.artifacts.push(GeneratedArtifact {
                kind: ArtifactKind::Pptx,
                bytes: pptx_bytes,
                best_effort: false,
            });
            response.target_mode = Some("omml".into());
            response.omml = Some(omml.clone());
            response.mathml = Some(math.to_xml());
            response.latex = Some(verified_source.clone().unwrap_or_else(|| math.to_latex()));
            Ok(omml)
        }
        "omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    ServiceErrorKind::Unsupported,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            mathml_to_omml_xml(&math)
        }
        "mathml" => Ok(math.to_xml()),
        "latex" => Ok(verified_source.unwrap_or_else(|| math.to_latex())),
        "emf" | "emf_base64" => {
            let mtef = build_optional_mtef(&math, req.symbol_notation, verified_source.as_deref());
            render_emf_with_mtef(&display_math, req.font_pt, mtef.as_deref())
                .map(|pic| base64_encode(&pic.emf))
        }
        "png" | "png_base64" => {
            render_preview(&display_math, req.font_pt).map(|pic| base64_encode(&pic.png))
        }
        other => {
            return Err(ServiceError::new(
                ServiceErrorKind::InvalidInput,
                format!("unknown target format '{other}'"),
            ))
        }
    }
    .map_err(|err| {
        ServiceError::new(
            ServiceErrorKind::Execution,
            format!("conversion failed: {err}"),
        )
    })?;
    Ok(response)
}

fn build_optional_mtef(
    math: &crate::MathNode,
    notation: crate::SymbolNotation,
    committed_source: Option<&str>,
) -> Option<Vec<u8>> {
    let selected = crate::mtef::select_tex_source(committed_source, math);
    mathml_to_mtef_bytes(math)
        .ok()
        .filter(|records| !records.is_empty())
        .map(|records| crate::mtef::build_mtef_with_source(&records, notation, selected.as_deref()))
}
