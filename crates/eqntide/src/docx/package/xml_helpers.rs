//! Relationship and content-type XML helpers for OOXML packages.

use std::collections::HashSet;

use crate::xml::{Element, Node};

use crate::docx::consts::{NS_CT, NS_PKG_REL};

/// Register a package extension and its content type if absent.
pub(crate) fn ensure_default_extension(ct_root: &mut Element, ext: &str, content_type: &str) {
    if ct_root.elements().any(|child| {
        child.local == "Default"
            && child
                .attr(None, "Extension")
                .is_some_and(|extension| extension.eq_ignore_ascii_case(ext))
    }) {
        return;
    }
    let mut default = Element::new(Some(NS_CT), ct_root.prefix.as_deref(), "Default");
    default.set_attr(None, None, "Extension", ext);
    default.set_attr(None, None, "ContentType", content_type);
    let pos = ct_root
        .children
        .iter()
        .position(|node| matches!(node, Node::Element(element) if element.local == "Override"))
        .unwrap_or(ct_root.children.len());
    ct_root.children.insert(pos, Node::Element(default));
}

// ── Package part helpers ──────────────────────────────────────────────────────

/// Append a `Relationship` to a package-relationships root.
pub(crate) fn add_relationship(
    rels_root: &mut Element,
    rel_id: &str,
    rel_type: &str,
    target: &str,
) {
    let mut rel = Element::new(
        Some(NS_PKG_REL),
        rels_root.prefix.as_deref(),
        "Relationship",
    );
    rel.set_attr(None, None, "Id", rel_id);
    rel.set_attr(None, None, "Type", rel_type);
    rel.set_attr(None, None, "Target", target);
    rels_root.push(rel);
}

/// Collect existing `Override` `PartName`s from `[Content_Types].xml` for O(1) membership checks.
pub(in crate::docx) fn collect_override_part_names(ct_root: &Element) -> HashSet<String> {
    ct_root
        .elements()
        .filter(|child| child.local == "Override")
        .filter_map(|child| child.attr(None, "PartName").map(str::to_owned))
        .collect()
}

/// Add an override unless the index already contains its part name.
pub(in crate::docx) fn ensure_content_type_indexed(
    ct_root: &mut Element,
    known_overrides: &mut HashSet<String>,
    part_name: &str,
    content_type: &str,
) {
    if !known_overrides.insert(part_name.to_owned()) {
        return;
    }
    let mut ov = Element::new(Some(NS_CT), ct_root.prefix.as_deref(), "Override");
    ov.set_attr(None, None, "PartName", part_name);
    ov.set_attr(None, None, "ContentType", content_type);
    ct_root.push(ov);
}
