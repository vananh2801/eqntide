//! Decode each source to MathML and share modern OLE encoding and preview rendering.

use super::super::consts::*;
use super::super::options::*;
use super::super::package::PartLookup;
use super::super::to_omml::{
    collect_imagedata_rids, find_mathtype_ole_in_subtree, get_r_attr, preferred_metafile_decoded,
};
use super::sources::{WorkItem, WorkKind};
use super::Picture;
use crate::error::{Error, Result};
use crate::mtef::decode::{try_mtef_to_decoded, try_ole_to_decoded, DecodedMtef};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::omml::decode::{omml_to_mathml, NS_M};
use crate::xml::Element;
use crate::MathNode;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// CPU-only result, assembled sequentially after each parallel chunk.
pub(super) enum PreparedOutcome {
    /// An ordinary image or an explicitly excluded modern object.
    NotAnEquation,
    /// Unsupported equation left untouched.
    Skipped(&'static str),
    /// Isolated failure with its original XML or binary source.
    Failed(Box<EquationDiagnostic>),
    /// Complete modern payload and the source relationships it replaces.
    Converted {
        ole_bin: Vec<u8>,
        preview: Option<Picture>,
        fallback: Option<Box<Element>>,
        rids: Vec<String>,
    },
}

/// Prepare an equation without mutating the package or document tree.
pub(super) fn prepare_item(
    item: &WorkItem,
    element: &Element,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    options: Options,
    cancel: Option<&AtomicBool>,
) -> Result<PreparedOutcome> {
    check_cancel(cancel)?;
    if item.multiple_omml {
        return Ok(PreparedOutcome::Skipped(
            "oMathPara contains several equations; left as OMML",
        ));
    }
    let image_ids = collect_imagedata_rids(element);
    let mut rids = image_ids.clone();
    let mut diagnostic = EquationDiagnostic {
        equation_index: 0,
        part_name: String::new(),
        stage: String::new(),
        message: String::new(),
        payload_kind: Some("xml".into()),
        text_payload: Some(crate::xml::to_string(element)),
        binary_payload: None,
    };
    let fallback = if matches!(item.kind, WorkKind::Omml) {
        diagnostic.payload_kind = Some("omml".into());
        Some(element)
    } else {
        element
            .find(NS_MC, "Fallback")
            .and_then(|branch| branch.find(NS_M, "oMath"))
    };
    let (decoded, decode_stage) = match item.kind {
        WorkKind::Omml => (
            omml_to_mathml(element).map(|math| DecodedMtef {
                math,
                verified_source: None,
            }),
            "omml_to_mathml",
        ),
        WorkKind::AlternateContent | WorkKind::OleRun => {
            let oles = find_mathtype_ole_in_subtree(element);
            let ole = oles[0];
            if !options.retypeset_modern
                && ole
                    .attr(None, "ProgID")
                    .is_some_and(|prog_id| prog_id.starts_with("Equation.DSMT"))
            {
                return Ok(PreparedOutcome::NotAnEquation);
            }
            let decoded = if let Some(rid) = get_r_attr(ole, "id") {
                rids.push(rid.to_owned());
                capture_binary(&mut diagnostic, rid, lookup, rel_map);
                decode_ole_decoded(rid, &image_ids, lookup, rel_map)
            } else {
                Err(Error::InvalidOle("OLEObject missing r:id".into()))
            };
            let decoded = decoded.or_else(|error| {
                if let Some(omath) = fallback {
                    omml_to_mathml(omath).map(|math| DecodedMtef {
                        math,
                        verified_source: None,
                    })
                } else {
                    Err(error)
                }
            });
            (decoded, "ole_decode")
        }
        WorkKind::MetafileRun => {
            let mut decoded = None;
            for rid in &image_ids {
                let Some(path) = rel_map.get(rid) else {
                    continue;
                };
                let Some(bytes) = lookup.get(path) else {
                    continue;
                };
                let Some(mtef) = metafile_mtef(path, bytes) else {
                    continue;
                };
                capture_binary(&mut diagnostic, rid, lookup, rel_map);
                decoded = Some(try_mtef_to_decoded(&mtef).and_then(|decoded| {
                    decoded.ok_or_else(|| {
                        Error::InvalidMtef(format!("failed to decode MTEF from {path}"))
                    })
                }));
                break;
            }
            let Some(decoded) = decoded else {
                return Ok(PreparedOutcome::NotAnEquation);
            };
            (decoded, "metafile_decode")
        }
    };
    let DecodedMtef {
        math: mathml,
        verified_source,
    } = match decoded {
        Ok(decoded) => decoded,
        Err(error) => return failure(diagnostic, decode_stage, error),
    };
    check_cancel(cancel)?;
    if let Some(reason) = crate::mtef::check_mathtype_unsupported(&mathml) {
        return Ok(PreparedOutcome::Skipped(reason));
    }
    let eq_bytes = match crate::mtef::encode::mathml_to_mtef_bytes(&mathml) {
        Ok(bytes) => bytes,
        Err(error) => return failure(diagnostic, "mtef_encode", error),
    };
    if eq_bytes.is_empty() {
        return Ok(PreparedOutcome::Skipped("empty content"));
    }
    let selected_source = crate::mtef::select_tex_source(verified_source.as_deref(), &mathml);
    // One MTEF stream feeds both the OLE object and the EMF preview.
    let complete_mtef = crate::mtef::build_mtef_with_source(
        &eq_bytes,
        options.symbol_notation,
        selected_source.as_deref(),
    );
    let ole_bin = match crate::ole::make_ole(&crate::mtef::wrap_equation_native(&complete_mtef)) {
        Ok(bytes) => bytes,
        Err(error) => return failure(diagnostic, "ole_build", error),
    };
    check_cancel(cancel)?;
    let effective_font_pt = options.font_pt.unwrap_or(item.context_font_pt);
    let effective_font_pt = if effective_font_pt.is_finite() && effective_font_pt > 0.0 {
        effective_font_pt.clamp(4.0, 72.0)
    } else {
        DEFAULT_FONT_PT
    };
    let preview = if options.mode == EmbedMode::Preview {
        let display_math = crate::apply_symbol_notation(&mathml, options.symbol_notation);
        match render_picture(&display_math, &complete_mtef, options, effective_font_pt) {
            Ok(picture) => Some(picture),
            Err(error) => return failure(diagnostic, "render_preview", error),
        }
    } else {
        None
    };
    let fallback = if options.mode == EmbedMode::OmmlFallback {
        match fallback {
            Some(omath) => Some(Box::new(omath.clone())),
            None => match crate::omml::encode::mathml_to_omml(&mathml) {
                Ok(omath) => Some(Box::new(omath)),
                Err(error) => return failure(diagnostic, "omml_encode", error),
            },
        }
    } else {
        None
    };
    check_cancel(cancel)?;
    Ok(PreparedOutcome::Converted {
        ole_bin,
        preview,
        fallback,
        rids,
    })
}

fn failure(
    mut diagnostic: EquationDiagnostic,
    stage: &str,
    error: Error,
) -> Result<PreparedOutcome> {
    if matches!(error, Error::Cancelled) {
        return Err(error);
    }
    diagnostic.stage = stage.into();
    diagnostic.message = error.to_string();
    Ok(PreparedOutcome::Failed(Box::new(diagnostic)))
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<()> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn capture_binary(
    diagnostic: &mut EquationDiagnostic,
    rid: &str,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) {
    if let Some(path) = rel_map.get(rid) {
        if let Some(bytes) = lookup.get(path) {
            diagnostic.binary_payload = Some((
                path.rsplit('/').next().unwrap_or("equation.bin").into(),
                bytes.to_vec(),
            ));
        }
    }
}

fn decode_ole_decoded(
    rid: &str,
    images: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Result<DecodedMtef> {
    if let Some(decoded) = preferred_metafile_decoded(images, rid, lookup, rel_map)? {
        return Ok(decoded);
    }
    let path = rel_map
        .get(rid)
        .ok_or_else(|| Error::InvalidOle(format!("missing relationship for {rid}")))?;
    let bytes = lookup
        .get(path)
        .ok_or_else(|| Error::MissingPart(path.clone()))?;
    try_ole_to_decoded(bytes)?
        .ok_or_else(|| Error::InvalidMtef(format!("failed to decode MTEF from {path}")))
}

fn metafile_mtef(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".wmf") {
        extract_mtef_from_wmf(bytes).or_else(|| extract_mtef_from_emf(bytes))
    } else if lower.ends_with(".emf") {
        extract_mtef_from_emf(bytes).or_else(|| extract_mtef_from_wmf(bytes))
    } else {
        None
    }
}

fn render_picture(
    mathml: &MathNode,
    complete_mtef: &[u8],
    options: Options,
    font_pt: f32,
) -> Result<Picture> {
    match options.preview {
        PreviewFormat::Png => {
            let preview = crate::render::render_preview(mathml, font_pt)?;
            Ok(Picture {
                data: preview.png,
                ext: "png",
                content_type: "image/png",
                width_pt: preview.width_pt,
                height_pt: preview.height_pt,
                depth_pt: preview.depth_pt,
            })
        }
        PreviewFormat::Emf => {
            let preview =
                crate::render::emf::render_emf_with_mtef(mathml, font_pt, Some(complete_mtef))?;
            Ok(Picture {
                data: preview.emf,
                ext: "emf",
                content_type: "image/x-emf",
                width_pt: preview.width_pt,
                height_pt: preview.height_pt,
                depth_pt: preview.depth_pt,
            })
        }
    }
}
