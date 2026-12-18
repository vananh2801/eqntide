//! Shared placeholder layout decoration and raster cleanup for canvas and saved previews.

use super::PLACEHOLDER_ATTR;
use eqntide::{
    mathml::MathNode,
    render::{HitRegion, InteractivePreview},
};

/// Decorates a render-only tree with layout markers without mutating saved or editable math.
pub(super) fn inject_placeholders(node: &mut MathNode) {
    if eqntide_editor::is_opaque_tag(&node.tag) {
        node.text = format!("[{}]", node.tag);
        node.tag = "mtext".into();
        node.children.clear();
        node.attrs.clear();
        return;
    }
    if node.children.is_empty() && matches!(node.tag.as_str(), "math" | "mtd" | "msqrt") {
        let mut slot = MathNode::leaf("mi", "□");
        slot.attrs.push((PLACEHOLDER_ATTR.into(), "true".into()));
        node.children.push(slot);
        return;
    }
    if node.text.is_empty()
        && node.children.is_empty()
        && matches!(
            node.tag.as_str(),
            "math" | "mrow" | "mtd" | "mi" | "mn" | "mtext"
        )
    {
        node.tag = "mi".into();
        node.text = "□".into();
        node.attrs.push((PLACEHOLDER_ATTR.into(), "true".into()));
    }
    for child in &mut node.children {
        inject_placeholders(child);
    }
}

/// Finds placeholder geometry in the same layout used for rasterization.
pub(super) fn placeholder_regions(math: &MathNode, preview: &InteractivePreview) -> Vec<HitRegion> {
    preview
        .regions
        .iter()
        .filter(|region| {
            region
                .path
                .iter()
                .try_fold(math, |node, &index| node.children.get(index))
                .is_some_and(|node| node.attrs.iter().any(|(key, _)| key == PLACEHOLDER_ATTR))
        })
        .cloned()
        .collect()
}

/// Clears placeholder ink before the UI overlays its themed dashed outline.
pub(super) fn clear_placeholder_alpha(
    mask: &mut eqntide::render::AlphaMask,
    preview: &eqntide::render::Preview,
    placeholders: &[eqntide::render::HitRegion],
) {
    let width = mask.width as usize;
    let height = mask.height as usize;
    if width == 0 || height == 0 || preview.width_pt <= 0.0 || preview.height_pt <= 0.0 {
        return;
    }
    let scale_x = width as f32 / preview.width_pt;
    let scale_y = height as f32 / preview.height_pt;
    for slot in placeholders {
        let min_x = ((slot.x * scale_x).floor().max(0.0) as usize).min(width);
        let max_x = ((slot.x + slot.width) * scale_x)
            .ceil()
            .clamp(0.0, width as f32) as usize;
        let min_y = ((slot.y * scale_y).floor().max(0.0) as usize).min(height);
        let max_y = ((slot.y + slot.height) * scale_y)
            .ceil()
            .clamp(0.0, height as f32) as usize;
        if min_x < max_x && min_y < max_y {
            for y in min_y..max_y {
                let row_start = y * width;
                mask.alpha[row_start + min_x..row_start + max_x].fill(0);
            }
        }
    }
}
