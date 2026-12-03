//! Document-order source discovery and transient package dependencies.

use super::super::consts::*;
use super::super::to_omml::{collect_imagedata_rids, find_mathtype_ole_in_subtree};
use super::element_at;
use crate::omml::decode::NS_M;
use crate::xml::{Element, Node};
use std::collections::{HashMap, HashSet};

/// Source representation of a single equation.
#[derive(Clone, Copy)]
pub(super) enum WorkKind {
    /// MathType wrapper whose fallback must not be visited separately.
    AlternateContent,
    /// MathType or legacy Equation Editor object.
    OleRun,
    /// Standalone image that may contain MTEF.
    MetafileRun,
    /// Native Word equation.
    Omml,
}

/// Stable source and replacement paths within a story part.
pub(in super::super) struct WorkItem {
    pub(super) path: Vec<usize>,
    pub(super) target_path: Vec<usize>,
    pub(super) kind: WorkKind,
    pub(super) multiple_omml: bool,
    /// Resolved document context in points.
    pub(super) context_font_pt: f32,
}

/// Discover all supported equation sources without visiting wrapper fallbacks.
pub(in super::super) fn collect_items(
    element: &Element,
    path: &mut Vec<usize>,
    out: &mut Vec<WorkItem>,
    styles: &super::super::font_size::DocumentFontStyles,
) {
    collect_source(element, path, out, false);
    for item in out {
        item.context_font_pt = styles.resolve(element, &item.path);
    }
}

/// Lift converted child runs while preserving every untouched run and sibling.
pub(in super::super) fn lift_converted_runs(
    root: &mut Element,
    replacements: &HashSet<Vec<usize>>,
) {
    lift_runs(root, &mut Vec::new(), replacements);
}

/// Collect referenced source binaries for just the current chunk.
pub(super) fn chunk_part_paths<'a>(
    items: &[WorkItem],
    root: &Element,
    rel_map: &'a HashMap<String, String>,
) -> Vec<&'a str> {
    let mut paths = Vec::new();
    for item in items {
        let Some(element) = element_at(root, &item.path) else {
            continue;
        };
        let mut rids = collect_imagedata_rids(element);
        for ole in find_mathtype_ole_in_subtree(element) {
            if let Some(rid) = super::super::to_omml::get_r_attr(ole, "id") {
                rids.push(rid.to_owned());
            }
        }
        for rid in rids {
            if let Some(path) = rel_map.get(&rid) {
                paths.push(path.as_str());
            }
        }
    }
    paths
}

fn collect_source(
    element: &Element,
    path: &mut Vec<usize>,
    out: &mut Vec<WorkItem>,
    is_run_child: bool,
) {
    let kind = if (element.is(NS_MC, "AlternateContent") || element.local == "AlternateContent")
        && !find_mathtype_ole_in_subtree(element).is_empty()
    {
        Some(WorkKind::AlternateContent)
    } else if (is_run_child || element.is(NS_W, "object"))
        && !find_mathtype_ole_in_subtree(element).is_empty()
    {
        Some(WorkKind::OleRun)
    } else if (is_run_child || element.is(NS_W, "pict") || element.is(NS_W, "drawing"))
        && !collect_imagedata_rids(element).is_empty()
    {
        Some(WorkKind::MetafileRun)
    } else if element.is(NS_M, "oMath") {
        Some(WorkKind::Omml)
    } else {
        None
    };
    if let Some(kind) = kind {
        out.push(WorkItem {
            path: path.clone(),
            target_path: path.clone(),
            kind,
            multiple_omml: false,
            context_font_pt: super::super::options::DEFAULT_FONT_PT,
        });
        return;
    }
    for (index, child) in element.children.iter().enumerate() {
        let Node::Element(child_el) = child else {
            continue;
        };
        path.push(index);
        let start = out.len();
        collect_source(child_el, path, out, element.is(NS_W, "r"));
        if element.is(NS_M, "oMathPara") {
            for item in &mut out[start..] {
                if matches!(item.kind, WorkKind::Omml) {
                    item.multiple_omml = element.find_all(NS_M, "oMath").len() > 1;
                    item.target_path = path[..path.len() - 1].to_vec();
                }
            }
        }
        path.pop();
    }
}

fn lift_runs(root: &mut Element, path: &mut Vec<usize>, replacements: &HashSet<Vec<usize>>) {
    let mut children = Vec::new();
    for (index, mut child) in std::mem::take(&mut root.children).into_iter().enumerate() {
        path.push(index);
        if let Node::Element(element) = &mut child {
            lift_runs(element, path, replacements);
            if element.is(NS_W, "r")
                && element.children.iter().enumerate().any(|(child_index, _)| {
                    let mut child_path = path.clone();
                    child_path.push(child_index);
                    replacements.contains(&child_path)
                })
            {
                let properties = element.find(NS_W, "rPr").cloned();
                let mut kept = element.clone();
                kept.children.clear();
                if let Some(properties) = &properties {
                    kept.children.push(Node::Element(properties.clone()));
                }
                let prefix_count = kept.children.len();
                for (child_index, content) in element.children.iter().enumerate() {
                    if matches!(content, Node::Element(part) if part.is(NS_W, "rPr")) {
                        continue;
                    }
                    let mut child_path = path.clone();
                    child_path.push(child_index);
                    if replacements.contains(&child_path) {
                        if kept.children.len() > prefix_count {
                            children.push(Node::Element(kept.clone()));
                            kept.children.truncate(prefix_count);
                        }
                        children.push(content.clone());
                    } else {
                        kept.children.push(content.clone());
                    }
                }
                if kept.children.len() > prefix_count {
                    children.push(Node::Element(kept));
                }
                path.pop();
                continue;
            }
        }
        path.pop();
        children.push(child);
    }
    root.children = children;
}
