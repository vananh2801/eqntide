//! Relationships conversion stages.

use super::*;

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

/// Internal conversion stage helper.
pub(super) fn read_part_relationships(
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
