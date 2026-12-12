//! Containers conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn alternate_content_branch(alt: &Element) -> Option<&Element> {
    alt.elements()
        .find(|child| {
            (child.is(NS_MC, "Choice") || child.local == "Choice") && choice_is_supported(child)
        })
        .or_else(|| {
            alt.elements()
                .find(|child| child.is(NS_MC, "Fallback") || child.local == "Fallback")
        })
}

/// Internal conversion stage helper.
pub(super) fn drawing_has_inline(drawing: &Element) -> bool {
    for child in drawing.elements() {
        if child.is(NS_WP, "inline") || child.local == "inline" {
            return true;
        }
        if child.is(NS_MC, "AlternateContent") || child.local == "AlternateContent" {
            if let Some(branch) = alternate_content_branch(child) {
                if drawing_has_inline(branch) {
                    return true;
                }
            }
        }
    }
    false
}

/// Internal conversion stage helper.
pub(super) fn is_equation_ole_prog_id(prog_id: &str) -> bool {
    let trimmed = prog_id.trim();
    trimmed
        .get(..9)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("equation."))
        || trimmed
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("mathtype"))
}

/// Internal conversion stage helper.
pub(super) fn has_eqntide_alt_text(container: &Element) -> bool {
    container.iter().into_iter().any(|element| {
        element.attrs.iter().any(|attr| {
            matches!(attr.local.as_str(), "alt" | "descr" | "title")
                && attr.value.to_ascii_lowercase().contains("eqntide equation")
        })
    })
}

/// Internal conversion stage helper.
pub(super) fn related_part<'a>(
    parts: &'a HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
    relationship_id: &str,
) -> Option<(&'a str, &'a PartData)> {
    let target = relationships.get(relationship_id)?;
    let name = normalize_part_name(target).to_ascii_lowercase();
    parts
        .get_key_value(&name)
        .map(|(part_name, part)| (part_name.as_str(), part))
}

/// Internal conversion stage helper.
pub(super) fn is_raster_only_image(part_name: &str, content_type: &str) -> bool {
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_ct.contains("emf") || lower_ct.contains("wmf") {
        return false;
    }
    let lower_name = part_name.to_ascii_lowercase();
    lower_name.ends_with(".png")
        || lower_name.ends_with(".jpg")
        || lower_name.ends_with(".jpeg")
        || lower_name.ends_with(".gif")
        || lower_name.ends_with(".bmp")
        || lower_name.ends_with(".webp")
        || lower_name.ends_with(".tif")
        || lower_name.ends_with(".tiff")
}

/// Internal conversion stage helper.
pub(super) fn extract_metafile_mtef(
    part_name: &str,
    content_type: &str,
    bytes: &[u8],
) -> Option<Vec<u8>> {
    let lower_name = part_name.to_ascii_lowercase();
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_name.ends_with(".wmf") || lower_ct.contains("wmf") {
        extract_mtef_from_wmf(bytes).or_else(|| extract_mtef_from_emf(bytes))
    } else {
        extract_mtef_from_emf(bytes).or_else(|| extract_mtef_from_wmf(bytes))
    }
}

/// Internal conversion stage helper.
pub(super) fn metafile_filename(part_name: &str, content_type: &str, bytes: &[u8]) -> String {
    let lower_name = part_name.to_ascii_lowercase();
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_name.ends_with(".wmf")
        || lower_ct.contains("wmf")
        || bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A])
    {
        "equation.wmf".to_owned()
    } else {
        "equation.emf".to_owned()
    }
}

/// Return `true` when an `<mc:Choice>` branch does not require an unsupported
/// custom namespace such as `mtype`.
fn choice_is_supported(choice: &Element) -> bool {
    let Some(requires) = part_attr(choice, "requires") else {
        return true;
    };
    !requires
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("mtype"))
}
