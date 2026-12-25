//! MathType (OLE `.bin` / standalone `.wmf` & `.emf`) → OMML conversion pipeline for `.docx` files.
//!
//! ```text
//! input `.docx`
//!   │
//!   ▼
//! discover_content_parts (document.xml, footnotes, endnotes, headers, footers)
//!   │
//!   ▼
//! for each XML part:
//!   ├── collect_to_omml_items  (AlternateContent | OleRun | MetafileRun)
//!   ├── load_transient_batch   (pre-fetch referenced .bin / .wmf / .emf parts)
//!   ├── prepare_to_omml_item   (parallel decode MTEF ─▶ MathML ─▶ <m:oMath>)
//!   └── splice_at_path (rev)   + prune obsolete relationship IDs
//!   │
//!   ▼
//! cleanup_unreferenced_files (remove orphaned .bin / image parts & CT overrides)
//! ```

mod cleanup;
mod decode;
mod diagnostics;
mod prepare;
mod relationships;
mod rewrite;
use cleanup::*;
pub(crate) use cleanup::{cleanup_unreferenced_files, collect_referenced_rids};
use decode::*;
pub(crate) use decode::{
    collect_imagedata_rids, find_mathtype_ole_in_subtree, get_r_attr, preferred_metafile_decoded,
};
use diagnostics::*;
use prepare::*;
use relationships::*;
pub(crate) use relationships::{
    build_rel_map, discover_content_parts, rels_path_for_part, resolve_target_path,
};
use rewrite::*;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::mtef::decode::{
    try_mtef_to_decoded, try_mtef_to_mathml, try_ole_to_mathml, DecodedMtef,
};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::omml::decode::NS_M;
use crate::omml::encode::{apply_math_font, apply_math_font_size, mathml_to_omml};
use crate::xml::{self, Element, Node};
use crate::MathNode;

use super::consts::*;
use super::font_size::DocumentFontStyles;
use super::job::element_at;
use super::options::{ConversionSummary, EquationDiagnostic, ToOmmlOptions};
use super::package::{Package, PartLookup};

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const TO_OMML_CHUNK_SIZE: usize = 128;

// ── Internal Work & Outcome Types ────────────────────────────────────────────

#[derive(Clone, Copy)]
enum ToOmmlWorkKind {
    AlternateContent,
    OleRun,
    MetafileRun,
}

struct ToOmmlWorkRef {
    path: Vec<usize>,
    kind: ToOmmlWorkKind,
    context_font_pt: f32,
}

enum OmmlConvertOutcome {
    Converted(Element),
    Skipped(&'static str),
}

struct FailureDetail {
    stage: &'static str,
    error: Error,
    payload_kind: Option<String>,
    text_payload: Option<String>,
    binary_payload: Option<(String, Vec<u8>)>,
}

enum ToOmmlPrepared {
    NoOp,
    AlternateContent {
        ole_rid: Option<String>,
        img_rids: Vec<String>,
        outcome: Result<OmmlConvertOutcome>,
        fallback_omml: Option<Element>,
        failure_detail: Option<Box<FailureDetail>>,
    },
    OleRun(Vec<OleRunEntryOutcome>),
    MetafileRun {
        rid: String,
        kind_str: &'static str,
        outcome: std::result::Result<OmmlConvertOutcome, Box<FailureDetail>>,
    },
}

enum OleRunEntryOutcome {
    Keep(Element),
    Converted {
        rid: String,
        img_rids: Vec<String>,
        omml: Element,
    },
    Skipped {
        rid: String,
        reason: &'static str,
        kept: Element,
    },
    Failed {
        detail: Box<FailureDetail>,
        kept: Element,
    },
}

// ── Public Entry Points ──────────────────────────────────────────────────────

/// Convert every MathType equation in `input_path` to OMML and write `output_path`.
pub fn convert_to_omml(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
) -> Result<ConversionSummary> {
    convert_to_omml_with(input_path, output_path, &ToOmmlOptions::default())
}

/// Like [`convert_to_omml`], with explicit [`ToOmmlOptions`].
pub fn convert_to_omml_with(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    options: &ToOmmlOptions,
) -> Result<ConversionSummary> {
    convert_to_omml_with_cancel(input_path, output_path, options, None)
}

/// Like [`convert_to_omml_with`], supporting cooperative cancellation before writing output.
pub fn convert_to_omml_with_cancel(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<ConversionSummary> {
    let (summary, _) = convert_to_omml_with_diagnostics(input_path, output_path, options, cancel)?;
    Ok(summary)
}

/// Like [`convert_to_omml_with_cancel`], returning structured per-equation failure diagnostics.
pub fn convert_to_omml_with_diagnostics(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<(ConversionSummary, Vec<EquationDiagnostic>)> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(Error::Cancelled);
    }
    let package = Package::open(input_path.as_ref())?;
    let (mut package, summary, diagnostics) =
        convert_package_to_omml_with_cancel_and_diagnostics(package, options, cancel)?;
    package.write_to_file_atomic(output_path.as_ref(), cancel)?;
    log::info!("Saved → {}", output_path.as_ref().display());
    Ok((summary, diagnostics))
}

/// Convert every MathType equation (OLE or WMF) in a `.docx` held in memory to OMML.
pub fn convert_bytes_to_omml(input: &[u8]) -> Result<(Vec<u8>, ConversionSummary)> {
    convert_bytes_to_omml_with(input, &ToOmmlOptions::default())
}

/// Like [`convert_bytes_to_omml`], with explicit [`ToOmmlOptions`].
pub fn convert_bytes_to_omml_with(
    input: &[u8],
    options: &ToOmmlOptions,
) -> Result<(Vec<u8>, ConversionSummary)> {
    convert_bytes_to_omml_with_cancel(input, options, None)
}

/// Like [`convert_bytes_to_omml_with`], supporting cooperative cancellation.
pub fn convert_bytes_to_omml_with_cancel(
    input: &[u8],
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<(Vec<u8>, ConversionSummary)> {
    let (bytes, summary, _) = convert_bytes_to_omml_with_diagnostics(input, options, cancel)?;
    Ok((bytes, summary))
}

/// Like [`convert_bytes_to_omml_with_cancel`], returning structured per-equation failure diagnostics.
pub fn convert_bytes_to_omml_with_diagnostics(
    input: &[u8],
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<(Vec<u8>, ConversionSummary, Vec<EquationDiagnostic>)> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(Error::Cancelled);
    }
    let package = Package::read(input)?;
    let (package, summary, diagnostics) =
        convert_package_to_omml_with_cancel_and_diagnostics(package, options, cancel)?;
    Ok((package.write()?, summary, diagnostics))
}

// ── Package & Part Orchestration ─────────────────────────────────────────────

#[allow(dead_code)]
fn convert_package_to_omml_with_cancel(
    package: Package,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<(Package, ConversionSummary)> {
    let (package, summary, _) =
        convert_package_to_omml_with_cancel_and_diagnostics(package, options, cancel)?;
    Ok((package, summary))
}

fn convert_package_to_omml_with_cancel_and_diagnostics(
    mut package: Package,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<(Package, ConversionSummary, Vec<EquationDiagnostic>)> {
    if !package.contains(DOC_XML_PATH) {
        return Err(Error::MissingPart(DOC_XML_PATH.into()));
    }

    let effective_opts = if options.math_font.as_deref() == Some("Cambria Math") {
        ToOmmlOptions {
            font_pt: options.font_pt,
            math_font: Some(
                read_document_math_font(&mut package).unwrap_or_else(|| "Cambria Math".into()),
            ),
        }
    } else {
        options.clone()
    };

    let styles = DocumentFontStyles::from_root(package.load_xml("word/styles.xml")?.as_ref());
    let content_parts = discover_content_parts(&package);
    let mut summary = ConversionSummary::default();
    let mut diagnostics = Vec::new();
    let mut candidate_files_to_remove: HashSet<String> = HashSet::new();

    for xml_path in content_parts {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }
        convert_content_part(
            &mut package,
            &xml_path,
            &effective_opts,
            &styles,
            &mut summary,
            &mut diagnostics,
            &mut candidate_files_to_remove,
            cancel,
        )?;
    }

    if !candidate_files_to_remove.is_empty() {
        cleanup_unreferenced_files(&mut package, &candidate_files_to_remove)?;
    }

    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(Error::Cancelled);
    }
    Ok((package, summary, diagnostics))
}

fn read_document_math_font(package: &mut Package) -> Option<String> {
    let settings = package.load_xml("word/settings.xml").ok().flatten()?;
    let math_pr = settings.find(NS_M, "mathPr")?;
    let math_font = math_pr.find(NS_M, "mathFont")?;
    let font_name = math_font
        .attr(Some(NS_M), "val")
        .or_else(|| math_font.attr(None, "val"))?
        .trim();
    (!font_name.is_empty()).then(|| font_name.to_owned())
}

#[allow(clippy::too_many_arguments)]
fn convert_content_part(
    package: &mut Package,
    xml_path: &str,
    options: &ToOmmlOptions,
    styles: &DocumentFontStyles,
    summary: &mut ConversionSummary,
    diagnostics: &mut Vec<EquationDiagnostic>,
    candidate_files_to_remove: &mut HashSet<String>,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let Some(mut doc_root) = package.load_xml(xml_path)? else {
        return Ok(());
    };
    let rels_path = rels_path_for_part(xml_path);
    let (rels_opt, rel_map) = read_part_relationships(package, xml_path, &rels_path)?;
    let mut converted_rids = HashSet::new();
    let before_converted = summary.converted;

    rewrite_part_parallel(
        &mut doc_root,
        package,
        xml_path,
        &rel_map,
        options,
        styles,
        summary,
        diagnostics,
        &mut converted_rids,
        cancel,
    )?;
    if summary.converted == before_converted {
        return Ok(());
    }

    ensure_math_namespace(&mut doc_root);
    package.set(xml_path, xml::to_bytes(&doc_root));
    if let Some(mut rels_root) = rels_opt {
        let dead_rids = obsolete_relationship_ids(&doc_root, converted_rids);
        if !dead_rids.is_empty() {
            for rid in &dead_rids {
                if let Some(target_zip_path) = rel_map.get(rid) {
                    candidate_files_to_remove.insert(target_zip_path.clone());
                }
            }
            rels_root.children.retain(|node| match node {
                Node::Element(element) if element.local == "Relationship" => element
                    .attr(None, "Id")
                    .is_none_or(|id| !dead_rids.contains(id)),
                _ => true,
            });
            package.set(&rels_path, xml::to_bytes(&rels_root));
        }
    }
    Ok(())
}

fn splice_at_path(root: &mut Element, path: &[usize], replacements: Vec<Element>) {
    let Some((&slot, parent_path)) = path.split_last() else {
        return;
    };
    let mut current = root;
    for &idx in parent_path {
        match current.children.get_mut(idx) {
            Some(Node::Element(child)) => current = child,
            _ => return,
        }
    }
    current
        .children
        .splice(slot..=slot, replacements.into_iter().map(Node::Element));
}

#[cfg(test)]
mod tests;
