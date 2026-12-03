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

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::mtef::decode::{mtef_to_mathml, ole_to_mathml};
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

// ── Part & Relationship Discovery ────────────────────────────────────────────

/// List XML story parts in a `.docx` that may contain equations.
pub(crate) fn discover_content_parts(package: &Package) -> Vec<String> {
    let mut parts = Vec::new();
    for name in package.part_names() {
        if name == "word/document.xml"
            || name == "word/footnotes.xml"
            || name == "word/endnotes.xml"
            || (name.starts_with("word/header") && name.ends_with(".xml"))
            || (name.starts_with("word/footer") && name.ends_with(".xml"))
        {
            parts.push(name);
        }
    }
    parts
}

/// Return the `.rels` path corresponding to an XML part path inside the package.
pub(crate) fn rels_path_for_part(xml_path: &str) -> String {
    match xml_path.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{xml_path}.rels"),
    }
}

/// Resolve a potentially relative relationship `target` against `part_dir`.
pub(crate) fn resolve_target_path(part_dir: &str, target: &str) -> String {
    if let Some(stripped) = target.strip_prefix('/') {
        return stripped.to_owned();
    }
    let combined = if part_dir.is_empty() {
        target.to_owned()
    } else {
        format!("{part_dir}/{target}")
    };
    // Normalize `..` segments
    let mut segments = Vec::new();
    for segment in combined.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            part => segments.push(part),
        }
    }
    segments.join("/")
}

/// Build an internal `rId -> resolved package path` map for a `.rels` XML tree.
pub(crate) fn build_rel_map(rels_root: &Element, xml_path: &str) -> HashMap<String, String> {
    let part_dir = xml_path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let mut map = HashMap::new();
    for element in rels_root.elements() {
        if element.local == "Relationship" {
            if let (Some(id), Some(target)) =
                (element.attr(None, "Id"), element.attr(None, "Target"))
            {
                if element.attr(None, "TargetMode") == Some("External") {
                    continue;
                }
                map.insert(id.to_owned(), resolve_target_path(part_dir, target));
            }
        }
    }
    map
}

fn read_part_relationships(
    package: &mut Package,
    xml_path: &str,
    rels_path: &str,
) -> Result<(Option<Element>, HashMap<String, String>)> {
    let rels = package.load_xml(rels_path)?;
    let map = rels
        .as_ref()
        .map(|root| build_rel_map(root, xml_path))
        .unwrap_or_default();
    Ok((rels, map))
}

// ── Parallel Preparation & XML Tree Rewriting ────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn rewrite_part_parallel(
    doc_root: &mut Element,
    package: &mut Package,
    xml_path: &str,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
    styles: &DocumentFontStyles,
    summary: &mut ConversionSummary,
    diagnostics: &mut Vec<EquationDiagnostic>,
    converted_rids: &mut HashSet<String>,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let mut items = Vec::new();
    collect_to_omml_items(doc_root, &mut Vec::new(), &mut items);
    for work in &mut items {
        work.context_font_pt = styles.resolve(doc_root, &work.path);
    }
    if items.is_empty() {
        return Ok(());
    }

    // Paths are in original document order. Only multi-object runs can
    // insert siblings, shifting later paths through that same parent.
    let mut extra_children: HashMap<Vec<usize>, usize> = HashMap::new();

    for chunk in items.chunks(TO_OMML_CHUNK_SIZE) {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }

        let paths: Vec<Vec<usize>> = chunk
            .iter()
            .map(|item| {
                item.path
                    .iter()
                    .enumerate()
                    .map(|(depth, index)| {
                        index
                            + extra_children
                                .get(&item.path[..depth])
                                .copied()
                                .unwrap_or(0)
                    })
                    .collect()
            })
            .collect();
        let chunk_refs = chunk
            .iter()
            .zip(&paths)
            .map(|(item, path)| {
                let element = element_at(doc_root, path)
                    .ok_or_else(|| Error::Xml("missing equation at its recorded path".into()))?;
                Ok((item, element))
            })
            .collect::<Result<Vec<_>>>()?;

        let part_paths = collect_chunk_part_paths(&chunk_refs, rel_map);
        let chunk_cache = package.load_transient_batch(part_paths)?;

        let prepared: Vec<Result<ToOmmlPrepared>> = {
            let lookup = PartLookup {
                pkg: package,
                cache: &chunk_cache,
            };
            if chunk_refs.len() <= 1 {
                chunk_refs
                    .iter()
                    .map(|(work, element)| {
                        prepare_to_omml_item(work, element, &lookup, rel_map, options, cancel)
                    })
                    .collect()
            } else {
                chunk_refs
                    .par_iter()
                    .map(|(work, element)| {
                        prepare_to_omml_item(work, element, &lookup, rel_map, options, cancel)
                    })
                    .collect()
            }
        };

        drop(chunk_cache);

        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }

        let mut splices = Vec::new();
        for ((item, path), result) in chunk.iter().zip(paths).zip(prepared) {
            let prepared_item = result?;
            match prepared_item {
                ToOmmlPrepared::NoOp => {}
                ToOmmlPrepared::AlternateContent {
                    ole_rid,
                    img_rids,
                    outcome,
                    fallback_omml,
                    failure_detail,
                } => {
                    summary.found += 1;
                    let eq_num = summary.found;
                    match outcome {
                        Ok(OmmlConvertOutcome::Converted(omml)) => {
                            if let Some(rid) = ole_rid {
                                converted_rids.insert(rid);
                            }
                            converted_rids.extend(img_rids);
                            summary.converted += 1;
                            log::info!("Equation {eq_num}: converted AlternateContent → m:oMath");
                            splices.push((path, vec![omml]));
                        }
                        Ok(OmmlConvertOutcome::Skipped(reason)) => {
                            summary.skipped += 1;
                            log::warn!(
                                "Equation {eq_num}: {reason} is not supported in OMML, skipping"
                            );
                        }
                        Err(_) => {
                            if let Some(omml) = fallback_omml {
                                if let Some(rid) = ole_rid {
                                    converted_rids.insert(rid);
                                }
                                converted_rids.extend(img_rids);
                                summary.converted += 1;
                                log::info!(
                                    "Equation {eq_num}: converted AlternateContent → m:oMath"
                                );
                                splices.push((path, vec![omml]));
                            } else {
                                summary.errors += 1;
                                log::error!(
                                    "Equation {eq_num}: failed to convert AlternateContent MathType object"
                                );
                                if let Some(detail) = failure_detail {
                                    push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                                }
                            }
                        }
                    }
                }
                ToOmmlPrepared::OleRun(entries) => {
                    let mut replacements = Vec::with_capacity(entries.len());
                    let mut any_changed = false;
                    for entry in entries {
                        match entry {
                            OleRunEntryOutcome::Keep(kept) => replacements.push(kept),
                            OleRunEntryOutcome::Converted {
                                rid,
                                img_rids,
                                omml,
                            } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                converted_rids.insert(rid.clone());
                                converted_rids.extend(img_rids);
                                summary.converted += 1;
                                any_changed = true;
                                log::info!("Equation {eq_num}: converted OLE ({rid}) → m:oMath");
                                replacements.push(omml);
                            }
                            OleRunEntryOutcome::Skipped { rid, reason, kept } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                summary.skipped += 1;
                                log::warn!(
                                    "Equation {eq_num}: {reason} is not supported in OMML (OLE {rid}), skipping"
                                );
                                replacements.push(kept);
                            }
                            OleRunEntryOutcome::Failed { detail, kept } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                summary.errors += 1;
                                log::error!("Equation {eq_num}: {}", detail.error);
                                push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                                replacements.push(kept);
                            }
                        }
                    }
                    if any_changed {
                        if replacements.len() > 1 {
                            let parent = &item.path[..item.path.len() - 1];
                            *extra_children.entry(parent.to_vec()).or_default() +=
                                replacements.len() - 1;
                        }
                        splices.push((path, replacements));
                    }
                }
                ToOmmlPrepared::MetafileRun {
                    rid,
                    kind_str,
                    outcome,
                } => {
                    summary.found += 1;
                    let eq_num = summary.found;
                    match outcome {
                        Ok(OmmlConvertOutcome::Converted(omml)) => {
                            converted_rids.insert(rid.clone());
                            summary.converted += 1;
                            log::info!("Equation {eq_num}: converted {kind_str} ({rid}) → m:oMath");
                            splices.push((path, vec![omml]));
                        }
                        Ok(OmmlConvertOutcome::Skipped(reason)) => {
                            summary.skipped += 1;
                            log::warn!(
                                "Equation {eq_num}: {reason} is not supported in OMML ({kind_str} {rid}), skipping"
                            );
                        }
                        Err(detail) => {
                            summary.errors += 1;
                            log::error!("Equation {eq_num}: {}", detail.error);
                            push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                        }
                    }
                }
            }
        }
        // Current paths include shifts from earlier chunks only.
        for (path, replacements) in splices.into_iter().rev() {
            splice_at_path(doc_root, &path, replacements);
        }
    }

    Ok(())
}

fn collect_to_omml_items(element: &Element, path: &mut Vec<usize>, out: &mut Vec<ToOmmlWorkRef>) {
    for (index, child) in element.children.iter().enumerate() {
        let Node::Element(child_el) = child else {
            continue;
        };
        path.push(index);
        if (child_el.is(NS_MC, "AlternateContent") || child_el.local == "AlternateContent")
            && !find_mathtype_ole_in_subtree(child_el).is_empty()
        {
            out.push(ToOmmlWorkRef {
                path: path.clone(),
                context_font_pt: 12.0,
                kind: ToOmmlWorkKind::AlternateContent,
            });
            path.pop();
            continue;
        }
        if child_el.is(NS_W, "r") {
            if !find_mathtype_ole_in_subtree(child_el).is_empty() {
                out.push(ToOmmlWorkRef {
                    path: path.clone(),
                    context_font_pt: 12.0,
                    kind: ToOmmlWorkKind::OleRun,
                });
                path.pop();
                continue;
            }
            if !collect_imagedata_rids(child_el).is_empty() {
                out.push(ToOmmlWorkRef {
                    path: path.clone(),
                    context_font_pt: 12.0,
                    kind: ToOmmlWorkKind::MetafileRun,
                });
                path.pop();
                continue;
            }
        }
        collect_to_omml_items(child_el, path, out);
        path.pop();
    }
}

fn collect_chunk_part_paths<'a>(
    items: &[(&ToOmmlWorkRef, &Element)],
    rel_map: &'a HashMap<String, String>,
) -> Vec<&'a str> {
    let mut paths = Vec::new();
    for (work, element) in items {
        match work.kind {
            ToOmmlWorkKind::AlternateContent | ToOmmlWorkKind::OleRun => {
                for ole in find_mathtype_ole_in_subtree(element) {
                    if let Some(rid) = get_r_attr(ole, "id") {
                        if let Some(part_path) = rel_map.get(rid) {
                            paths.push(part_path.as_str());
                        }
                    }
                }
                for rid in collect_imagedata_rids(element) {
                    if let Some(part_path) = rel_map.get(&rid) {
                        paths.push(part_path.as_str());
                    }
                }
            }
            ToOmmlWorkKind::MetafileRun => {
                for rid in collect_imagedata_rids(element) {
                    if let Some(part_path) = rel_map.get(&rid) {
                        let lower = part_path.to_ascii_lowercase();
                        if lower.ends_with(".wmf") || lower.ends_with(".emf") {
                            paths.push(part_path.as_str());
                        }
                    }
                }
            }
        }
    }
    paths
}

fn prepare_to_omml_item(
    work: &ToOmmlWorkRef,
    element: &Element,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<ToOmmlPrepared> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(Error::Cancelled);
    }

    let effective_font_pt = options.font_pt.unwrap_or(work.context_font_pt);
    let sized_options = ToOmmlOptions {
        font_pt: Some(effective_font_pt),
        ..options.clone()
    };
    let original_options = options;
    let options = &sized_options;
    match work.kind {
        ToOmmlWorkKind::AlternateContent => {
            let ole_nodes = find_mathtype_ole_in_subtree(element);
            let ole_rid = ole_nodes[0]
                .attr(Some(NS_R), "id")
                .or_else(|| ole_nodes[0].attr(None, "id"))
                .map(str::to_owned);
            let img_rids = collect_imagedata_rids(element);
            let outcome = match ole_rid.as_deref() {
                Some(rid) => {
                    convert_ole_rid_to_omml_checked(rid, &img_rids, lookup, rel_map, options)
                }
                None => Err(Error::InvalidOle("OLEObject missing r:id".into())),
            };
            let fallback_omml = if outcome.is_err() {
                element
                    .find(NS_MC, "Fallback")
                    .and_then(|fallback| fallback.find(NS_M, "oMath"))
                    .cloned()
                    .map(|mut omml| {
                        if let Some(ref font) = options.math_font {
                            apply_math_font(&mut omml, font);
                        }
                        if original_options.font_pt.is_some()
                            || !omml
                                .iter()
                                .into_iter()
                                .any(|element| element.is(NS_W, "sz"))
                        {
                            apply_math_font_size(&mut omml, effective_font_pt);
                        }
                        omml
                    })
            } else {
                None
            };
            let failure_detail = match (&outcome, &fallback_omml) {
                (Err(err), None) => Some(Box::new(build_ole_failure_detail(
                    ole_rid.as_deref(),
                    &img_rids,
                    lookup,
                    rel_map,
                    element,
                    Error::InvalidOle(err.to_string()),
                    stage_for_ole_error(err),
                ))),
                _ => None,
            };
            Ok(ToOmmlPrepared::AlternateContent {
                ole_rid,
                img_rids,
                outcome,
                fallback_omml,
                failure_detail,
            })
        }
        ToOmmlWorkKind::OleRun => {
            let run_el = element;
            let obj_children: Vec<&Element> = run_el
                .elements()
                .filter(|child| child.is(NS_W, "object") || child.local == "object")
                .collect();

            if obj_children.len() > 1 {
                let run_props = run_el.find(NS_W, "rPr").cloned();
                let mut entries = Vec::with_capacity(obj_children.len());
                for obj in obj_children {
                    let oles = find_mathtype_ole_in_subtree(obj);
                    let make_kept = || {
                        let mut kept_run = Element::new(Some(NS_W), Some("w"), "r");
                        if let Some(ref props) = run_props {
                            kept_run.push(props.clone());
                        }
                        kept_run.push(obj.clone());
                        kept_run
                    };
                    if oles.is_empty() {
                        entries.push(OleRunEntryOutcome::Keep(make_kept()));
                        continue;
                    }
                    let ole_rid = get_r_attr(oles[0], "id");
                    let img_rids = collect_imagedata_rids(obj);
                    match ole_rid
                        .ok_or_else(|| Error::InvalidOle("OLEObject missing r:id".into()))
                        .and_then(|rid| {
                            let outcome = convert_ole_rid_to_omml_checked(
                                rid, &img_rids, lookup, rel_map, options,
                            )?;
                            Ok((rid, outcome))
                        }) {
                        Ok((rid, OmmlConvertOutcome::Converted(omml))) => {
                            entries.push(OleRunEntryOutcome::Converted {
                                rid: rid.to_owned(),
                                img_rids,
                                omml,
                            });
                        }
                        Ok((rid, OmmlConvertOutcome::Skipped(reason))) => {
                            entries.push(OleRunEntryOutcome::Skipped {
                                rid: rid.to_owned(),
                                reason,
                                kept: make_kept(),
                            });
                        }
                        Err(err) => {
                            let stage = stage_for_ole_error(&err);
                            let detail = Box::new(build_ole_failure_detail(
                                ole_rid, &img_rids, lookup, rel_map, obj, err, stage,
                            ));
                            entries.push(OleRunEntryOutcome::Failed {
                                detail,
                                kept: make_kept(),
                            });
                        }
                    }
                }
                Ok(ToOmmlPrepared::OleRun(entries))
            } else {
                let oles = find_mathtype_ole_in_subtree(run_el);
                let ole_rid = oles.first().and_then(|ole| get_r_attr(ole, "id"));
                let img_rids = collect_imagedata_rids(run_el);
                let entry = match ole_rid
                    .ok_or_else(|| Error::InvalidOle("OLEObject missing r:id".into()))
                    .and_then(|rid| {
                        let outcome = convert_ole_rid_to_omml_checked(
                            rid, &img_rids, lookup, rel_map, options,
                        )?;
                        Ok((rid, outcome))
                    }) {
                    Ok((rid, OmmlConvertOutcome::Converted(omml))) => {
                        OleRunEntryOutcome::Converted {
                            rid: rid.to_owned(),
                            img_rids,
                            omml,
                        }
                    }
                    Ok((rid, OmmlConvertOutcome::Skipped(reason))) => OleRunEntryOutcome::Skipped {
                        rid: rid.to_owned(),
                        reason,
                        kept: run_el.clone(),
                    },
                    Err(err) => {
                        let stage = stage_for_ole_error(&err);
                        let detail = Box::new(build_ole_failure_detail(
                            ole_rid, &img_rids, lookup, rel_map, run_el, err, stage,
                        ));
                        OleRunEntryOutcome::Failed {
                            detail,
                            kept: run_el.clone(),
                        }
                    }
                };
                Ok(ToOmmlPrepared::OleRun(vec![entry]))
            }
        }
        ToOmmlWorkKind::MetafileRun => {
            let img_rids = collect_imagedata_rids(element);
            for rid in img_rids {
                let Some(target_path) = rel_map.get(&rid) else {
                    continue;
                };
                let lower = target_path.to_ascii_lowercase();
                let is_wmf = lower.ends_with(".wmf");
                let is_emf = lower.ends_with(".emf");
                if !is_wmf && !is_emf {
                    continue;
                }
                let Some(img_bytes) = lookup.get(target_path) else {
                    continue;
                };
                let Some(mtef_bytes) = mtef_from_metafile(target_path, img_bytes) else {
                    continue;
                };
                let kind_str = if is_wmf { "WMF" } else { "EMF" };
                let outcome = match mtef_to_mathml(&mtef_bytes) {
                    Some(mathml) => {
                        convert_mathml_to_omml_checked(&mathml, options).map_err(|err| {
                            Box::new(build_metafile_failure_detail(
                                "omml_encode",
                                target_path,
                                img_bytes,
                                err,
                            ))
                        })
                    }
                    None => Err(Box::new(build_metafile_failure_detail(
                        "metafile_decode",
                        target_path,
                        img_bytes,
                        Error::InvalidMtef(format!(
                            "failed to decode {kind_str} MTEF in {target_path}"
                        )),
                    ))),
                };
                return Ok(ToOmmlPrepared::MetafileRun {
                    rid,
                    kind_str,
                    outcome,
                });
            }
            Ok(ToOmmlPrepared::NoOp)
        }
    }
}

fn push_failure_diagnostic(
    diagnostics: &mut Vec<EquationDiagnostic>,
    eq_num: usize,
    xml_path: &str,
    detail: FailureDetail,
) {
    diagnostics.push(EquationDiagnostic {
        equation_index: eq_num,
        part_name: xml_path.to_owned(),
        stage: detail.stage.to_owned(),
        message: detail.error.to_string(),
        payload_kind: detail.payload_kind,
        text_payload: detail.text_payload,
        binary_payload: detail.binary_payload,
    });
}

fn stage_for_ole_error(error: &Error) -> &'static str {
    match error {
        Error::InvalidOle(_) | Error::MissingPart(_) => "ole_lookup",
        Error::InvalidMtef(_) => "mtef_decode",
        Error::Xml(_) | Error::TooDeep => "omml_encode",
        _ => "ole_to_omml",
    }
}

fn build_ole_failure_detail(
    ole_rid: Option<&str>,
    img_rids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    fallback_element: &Element,
    error: Error,
    stage: &'static str,
) -> FailureDetail {
    let ole_payload = ole_rid.and_then(|rid| {
        let part_path = rel_map.get(rid)?;
        let bytes = lookup.get(part_path)?;
        Some((part_basename(part_path, "ole.bin"), bytes.to_vec()))
    });
    let binary_payload = ole_payload.or_else(|| {
        img_rids.iter().find_map(|rid| {
            let part_path = rel_map.get(rid)?;
            let bytes = lookup.get(part_path)?;
            Some((part_basename(part_path, "equation.emf"), bytes.to_vec()))
        })
    });
    let (payload_kind, text_payload) = if binary_payload.is_none() {
        (
            Some("xml".to_owned()),
            Some(crate::xml::to_string(fallback_element)),
        )
    } else {
        (None, None)
    };
    FailureDetail {
        stage,
        error,
        payload_kind,
        text_payload,
        binary_payload,
    }
}

fn build_metafile_failure_detail(
    stage: &'static str,
    target_path: &str,
    img_bytes: &[u8],
    error: Error,
) -> FailureDetail {
    FailureDetail {
        stage,
        error,
        payload_kind: None,
        text_payload: None,
        binary_payload: Some((
            part_basename(target_path, "equation.emf"),
            img_bytes.to_vec(),
        )),
    }
}

fn part_basename(part_path: &str, fallback: &str) -> String {
    part_path
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_owned()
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

// ── Decoding & Conversion Helpers ────────────────────────────────────────────

/// Return whether `prog_id` identifies a MathType or legacy Equation Editor OLE object.
pub(crate) fn is_mathtype_prog_id(prog_id: &str) -> bool {
    matches!(prog_id, "Equation.DSMT4" | "Equation.3" | "Equation.2")
        || prog_id.starts_with("Equation.DSMT")
}

/// Return whether an XML element is an `o:OLEObject` with a MathType `ProgID`.
pub(crate) fn is_mathtype_ole_element(element: &Element) -> bool {
    (element.is(NS_O, "OLEObject") || element.local == "OLEObject")
        && element
            .attr(None, "ProgID")
            .is_some_and(is_mathtype_prog_id)
}

/// Read an attribute in the OOXML relationships namespace (`r:`) or without namespace.
pub(crate) fn get_r_attr<'a>(element: &'a Element, local: &str) -> Option<&'a str> {
    element
        .attr(Some(NS_R), local)
        .or_else(|| element.attr(None, local))
}

/// Find every MathType `o:OLEObject` descendant within `element`.
pub(crate) fn find_mathtype_ole_in_subtree(element: &Element) -> Vec<&Element> {
    element
        .iter()
        .into_iter()
        .filter(|child| is_mathtype_ole_element(child))
        .collect()
}

/// Collect relationship IDs referenced by VML `<v:imagedata>` or DrawingML `<a:blip>` elements.
pub(crate) fn collect_imagedata_rids(element: &Element) -> Vec<String> {
    let mut out = Vec::new();
    for descendant in element.iter() {
        if descendant.is(NS_V, "imagedata") || descendant.local == "imagedata" {
            if let Some(rid) = get_r_attr(descendant, "id") {
                out.push(rid.to_owned());
            }
        } else if descendant.is(NS_A, "blip") || descendant.local == "blip" {
            if let Some(rid) = get_r_attr(descendant, "embed") {
                out.push(rid.to_owned());
            }
        }
    }
    out
}

/// Decode MTEF embedded inside an equation's preview metafile, repairing legacy streams if needed.
pub(crate) fn preferred_metafile_math(
    image_ids: &[String],
    ole_id: &str,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Option<MathNode> {
    image_ids.iter().find_map(|id| {
        let path = rel_map.get(id)?;
        let ole = rel_map
            .get(ole_id)
            .and_then(|ole_path| lookup.get(ole_path));
        let mtef = crate::ole::repair_legacy_metafile_mtef(
            mtef_from_metafile(path, lookup.get(path)?)?,
            ole,
        );
        mtef_to_mathml(&mtef)
    })
}

fn convert_ole_rid_to_omml_checked(
    rid: &str,
    image_ids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
) -> Result<OmmlConvertOutcome> {
    let mathml = decode_ole_rid_to_mathml(rid, image_ids, lookup, rel_map)?;
    convert_mathml_to_omml_checked(&mathml, options)
}

fn decode_ole_rid_to_mathml(
    rid: &str,
    image_ids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Result<MathNode> {
    if let Some(math) = preferred_metafile_math(image_ids, rid, lookup, rel_map) {
        return Ok(math);
    }
    let target_path = rel_map
        .get(rid)
        .ok_or_else(|| Error::InvalidOle(format!("missing relationship target for {rid}")))?;
    let ole_bytes = lookup
        .get(target_path)
        .ok_or_else(|| Error::MissingPart(target_path.clone()))?;
    ole_to_mathml(ole_bytes)
        .ok_or_else(|| Error::InvalidMtef(format!("failed to decode MTEF from {target_path}")))
}

fn convert_mathml_to_omml_checked(
    mathml: &MathNode,
    options: &ToOmmlOptions,
) -> Result<OmmlConvertOutcome> {
    if let Some(reason) = crate::omml::check_omml_unsupported(mathml) {
        return Ok(OmmlConvertOutcome::Skipped(reason));
    }
    let mut omml = mathml_to_omml(mathml)?;
    if let Some(ref font) = options.math_font {
        apply_math_font(&mut omml, font);
    }
    if let Some(font_pt) = options.font_pt {
        apply_math_font_size(&mut omml, font_pt);
    }
    Ok(OmmlConvertOutcome::Converted(omml))
}

fn mtef_from_metafile(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    if path.to_ascii_lowercase().ends_with(".wmf") {
        extract_mtef_from_wmf(bytes).or_else(|| extract_mtef_from_emf(bytes))
    } else if path.to_ascii_lowercase().ends_with(".emf") {
        extract_mtef_from_emf(bytes).or_else(|| extract_mtef_from_wmf(bytes))
    } else {
        None
    }
}

// ── Namespace & Orphan Cleanup ───────────────────────────────────────────────

fn ensure_math_namespace(root: &mut Element) {
    if !root
        .nsdecls
        .iter()
        .any(|(prefix, uri)| prefix.as_deref() == Some("m") || uri == NS_M)
    {
        root.nsdecls.push((
            Some(std::borrow::Cow::Borrowed("m")),
            std::borrow::Cow::Borrowed(NS_M),
        ));
    }
}

fn obsolete_relationship_ids(root: &Element, converted: HashSet<String>) -> HashSet<String> {
    let remaining = collect_referenced_rids(root);
    converted
        .into_iter()
        .filter(|rid| !remaining.contains(rid))
        .collect()
}

/// Collect relationship attribute values still referenced inside an XML tree.
pub(crate) fn collect_referenced_rids(root: &Element) -> HashSet<String> {
    let mut rids = HashSet::new();
    for element in root.iter() {
        for attr in &element.attrs {
            if attr.ns.as_deref() == Some(NS_R)
                || (matches!(attr.local.as_str(), "id" | "embed" | "link")
                    && attr.value.starts_with("rId"))
            {
                rids.insert(attr.value.clone());
            }
        }
    }
    rids
}

/// Remove candidate part files that are no longer referenced by any `.rels` part in the package.
pub(crate) fn cleanup_unreferenced_files(
    package: &mut Package,
    candidates: &HashSet<String>,
) -> Result<()> {
    // Collect all targets still referenced across ALL .rels files in the package.
    let mut still_referenced: HashSet<String> = HashSet::new();
    for name in package.part_names() {
        if name.ends_with(".rels") {
            let rels_root = package
                .load_xml(&name)?
                .ok_or_else(|| Error::MissingPart(name.clone()))?;
            let owner_dir = name
                .split("/_rels/")
                .next()
                .filter(|&dir| dir != name)
                .unwrap_or("");
            for element in rels_root.elements() {
                if element.local == "Relationship" {
                    if let Some(target) = element.attr(None, "Target") {
                        if element.attr(None, "TargetMode") != Some("External") {
                            still_referenced.insert(resolve_target_path(owner_dir, target));
                        }
                    }
                }
            }
        }
    }

    let mut removed_parts: HashSet<String> = HashSet::new();
    for candidate in candidates {
        if !still_referenced.contains(candidate) && package.remove(candidate) {
            removed_parts.insert(format!("/{candidate}"));
        }
    }

    if !removed_parts.is_empty() {
        if let Some(mut ct_root) = package.load_xml(CT_PATH)? {
            ct_root.children.retain(|node| match node {
                Node::Element(element) if element.local == "Override" => element
                    .attr(None, "PartName")
                    .is_none_or(|part_name| !removed_parts.contains(part_name)),
                _ => true,
            });
            package.set(CT_PATH, xml::to_bytes(&ct_root));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
