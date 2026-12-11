//! Canvas geometry behavior.

use super::*;

const PLACEHOLDER_CARET_VERTICAL_INSET_RATIO: f32 = 0.12;
const ACCENT_CARET_VERTICAL_INSET_RATIO: f32 = 0.06;

impl App {
    /// Resolves the merged layout bounding box for node `id` in rendered equation coordinates.
    pub(in crate::app) fn hit_region(&self, id: u64) -> Option<eqntide::render::HitRegion> {
        let path = self.editor.path(id)?;
        let rendered = self.rendered.as_ref()?;
        if let Some(region) = rendered
            .preview
            .regions
            .iter()
            .find(|region| region.path == path)
        {
            return Some(region.clone());
        }
        let mut result: Option<eqntide::render::HitRegion> = None;
        let mut best_path: Option<&[usize]> = None;
        for region in rendered
            .preview
            .regions
            .iter()
            .filter(|region| region.path.starts_with(&path))
        {
            if let Some(out) = &mut result {
                let right = (out.x + out.width).max(region.x + region.width);
                let bottom = (out.y + out.height).max(region.y + region.height);
                out.x = out.x.min(region.x);
                out.y = out.y.min(region.y);
                out.width = right - out.x;
                out.height = bottom - out.y;
                if best_path.is_none_or(|best| {
                    (region.path.len(), region.path.as_slice()) < (best.len(), best)
                }) {
                    best_path = Some(&region.path);
                    out.baseline = region.baseline;
                }
            } else {
                best_path = Some(&region.path);
                let mut merged = region.clone();
                merged.path = path.clone();
                merged.carets.clear();
                result = Some(merged);
            }
        }
        result
    }

    /// Computes a single contiguous screen-space rectangle covering the active selection span.
    pub(in crate::app) fn selection_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let (container_id, start, end) = self.editor.selection_span()?;
        let node = self.editor.node(container_id)?;
        let span_pt = if node.is_token() {
            let region = self.hit_region(container_id)?;
            let char_count = node.text.chars().count();
            let start_idx = start.min(char_count);
            let end_idx = end.min(char_count);
            let (left_x, right_x) = if region.carets.len() == char_count + 1 {
                let first_x = region.carets[start_idx];
                let second_x = region.carets[end_idx];
                (first_x.min(second_x), first_x.max(second_x))
            } else {
                let total = char_count.max(1) as f32;
                let first_x = region.x + region.width * start_idx as f32 / total;
                let second_x = region.x + region.width * end_idx as f32 / total;
                (first_x.min(second_x), first_x.max(second_x))
            };
            let em_pt = self.caret_font_pt(container_id);
            let top_y = region.y.min(region.baseline - 0.72 * em_pt);
            let bottom_y = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
            Some((left_x, top_y, right_x.max(left_x + 2.0), bottom_y))
        } else {
            let start_idx = start.min(node.children.len());
            let end_idx = end.min(node.children.len());
            if start_idx >= end_idx {
                return None;
            }
            let mut bounds: Option<(f32, f32, f32, f32)> = None;
            for child in &node.children[start_idx..end_idx] {
                let Some(region) = self.hit_region(child.id) else {
                    continue;
                };
                let em_pt = self.caret_font_pt(child.id);
                let child_top = region.y.min(region.baseline - 0.72 * em_pt);
                let child_bottom = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
                let child_right = region.x + region.width.max(2.0);
                bounds = Some(match bounds {
                    Some((min_x, min_y, max_x, max_y)) => (
                        min_x.min(region.x),
                        min_y.min(child_top),
                        max_x.max(child_right),
                        max_y.max(child_bottom),
                    ),
                    None => (region.x, child_top, child_right, child_bottom),
                });
            }
            bounds
        }?;
        let (min_x, min_y, max_x, max_y) = span_pt;
        Some(Rect::from_min_max(
            origin + Vec2::new(min_x * scale, min_y * scale),
            origin + Vec2::new(max_x * scale, max_y * scale),
        ))
    }

    /// Resolves the renderer math style at the insertion node.
    pub(in crate::app::canvas) fn caret_math_style(&self, id: u64) -> CaretMathStyle {
        let Some(path) = self.editor.path(id) else {
            return CaretMathStyle::Display;
        };
        let mut node = self.editor.root();
        let mut style = CaretMathStyle::Display;
        for &child_idx in &path {
            let ds = node_attr(node, "displaystyle");
            match node.tag.as_str() {
                "mstyle" => {
                    style = match ds {
                        Some("false") => CaretMathStyle::Text,
                        Some("true") => CaretMathStyle::Display,
                        _ => style,
                    };
                    // The renderer currently ignores explicit scriptlevel attributes.
                }
                "mfrac" => {
                    let frac_style = match ds {
                        Some("false") => CaretMathStyle::Text,
                        Some("true") => CaretMathStyle::Display,
                        _ => style,
                    };
                    style = if ds == Some("false") {
                        frac_style.for_script()
                    } else {
                        frac_style.for_fraction()
                    };
                }
                "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover"
                    if child_idx >= 1 =>
                {
                    style = style.for_script();
                }
                "mmultiscripts" if child_idx >= 1 => {
                    let is_script_slot = node
                        .children
                        .get(child_idx)
                        .is_some_and(|child| !matches!(child.tag.as_str(), "mprescripts" | "none"));
                    if is_script_slot {
                        style = style.for_script();
                    }
                }
                "mroot" if child_idx == 1 => {
                    style = CaretMathStyle::ScriptScript;
                }
                "mtable" if !style.is_script() => {
                    style = CaretMathStyle::Text;
                }
                _ => {}
            }
            let Some(next) = node.children.get(child_idx) else {
                break;
            };
            node = next;
        }
        style
    }

    /// Computes the effective MathML script/displaystyle font size (pt) at node `id`.
    pub(in crate::app) fn caret_font_pt(&self, id: u64) -> f32 {
        let style = self.caret_math_style(id);
        let constants = eqntide::render::font::fonts().constants();
        let scale_factor = match style {
            CaretMathStyle::Display | CaretMathStyle::Text => 1.0,
            CaretMathStyle::Script => constants.script_percent_scale_down,
            CaretMathStyle::ScriptScript => constants.script_script_percent_scale_down,
        };
        CANVAS_FONT_PT * scale_factor
    }

    /// Fits the caret inside a rendered slot, with insets in screen points.
    pub(in crate::app::canvas) fn placeholder_caret_rect(
        slot: &eqntide::render::HitRegion,
        origin: Pos2,
        scale: f32,
    ) -> Rect {
        let width = slot.width * scale;
        let height = slot.height * scale;
        let caret_width = width.min(1.0);
        let inset_x = ((width - caret_width) * 0.5).clamp(0.0, 3.5);
        let inset_y = height * PLACEHOLDER_CARET_VERTICAL_INSET_RATIO;
        Rect::from_min_size(
            origin + Vec2::new(slot.x * scale + inset_x, slot.y * scale + inset_y),
            Vec2::new(caret_width, height - 2.0 * inset_y),
        )
    }

    /// Computes the screen-space caret bar rectangle for the active editor selection/cursor.
    pub(in crate::app) fn caret_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let caret = self.editor.caret();
        let node = self.editor.node(caret.node)?;
        if let Some(slot_region) = self.placeholder_region(caret.node) {
            return Some(Self::placeholder_caret_rect(&slot_region, origin, scale));
        }
        let region = self.hit_region(caret.node)?;
        let raw_x = self.resolve_caret_x(caret, node, &region);
        let x = self.selection_caret_x(origin, scale).unwrap_or(raw_x);
        let em_pt = self.caret_font_pt(caret.node);
        let (ascent, descent) = if self.is_caret_in_text() {
            (0.85 * em_pt, 0.20 * em_pt)
        } else {
            super::placeholder_metrics::measure_placeholder(
                self.caret_math_style(caret.node),
                node_attr(node, "mathvariant"),
            )
        };
        let default_top = region.baseline - ascent;
        let default_bottom = region.baseline + descent;
        let (top, height) = if let Some(emb) = self.active_embellishment_base() {
            let base_region = self.hit_region(emb.base.id)?;
            let inset = base_region.height * ACCENT_CARET_VERTICAL_INSET_RATIO;
            let (top, bottom) = self.clamp_vertical_to_embellishment(
                &emb,
                base_region.baseline,
                scale,
                base_region.y + inset,
                base_region.y + base_region.height - inset,
            );
            (top, (bottom - top).max(0.0))
        } else {
            (default_top, default_bottom - default_top)
        };
        Some(Rect::from_min_size(
            origin + Vec2::new(x * scale, top * scale),
            Vec2::new(1.0, height * scale),
        ))
    }
}
