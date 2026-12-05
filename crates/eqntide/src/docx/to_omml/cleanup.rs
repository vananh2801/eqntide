//! Cleanup conversion stages.

use super::*;

// ── Namespace & Orphan Cleanup ───────────────────────────────────────────────

/// Internal conversion stage helper.
pub(super) fn ensure_math_namespace(root: &mut Element) {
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

/// Internal conversion stage helper.
pub(super) fn obsolete_relationship_ids(
    root: &Element,
    converted: HashSet<String>,
) -> HashSet<String> {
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
