//! Canvas geometry behavior.

use super::*;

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

    /// Computes the effective MathML script/displaystyle font size (pt) at node `id`.
    pub(in crate::app) fn caret_font_pt(&self, id: u64) -> f32 {
        let Some(path) = self.editor.path(id) else {
            return CANVAS_FONT_PT;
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
                    if let Some(level) = node_attr(node, "scriptlevel") {
                        style = style.apply_scriptlevel(level, ds);
                    }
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
        let constants = eqntide::render::font::fonts().constants();
        let scale_factor = match style {
            CaretMathStyle::Display | CaretMathStyle::Text => 1.0,
            CaretMathStyle::Script => constants.script_percent_scale_down,
            CaretMathStyle::ScriptScript => constants.script_script_percent_scale_down,
        };
        CANVAS_FONT_PT * scale_factor
    }

    /// Computes the screen-space caret bar rectangle for the active editor selection/cursor.
    pub(in crate::app) fn caret_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let caret = self.editor.caret();
        let node = self.editor.node(caret.node)?;
        let region = self.hit_region(caret.node)?;
        let is_placeholder = self.is_placeholder_node(caret.node);
        if is_placeholder {
            let slot_region = self.placeholder_region(caret.node).unwrap_or(region);
            let inset_x = (slot_region.width * 0.5).min(2.5 / scale);
            let inset_y = (2.0 / scale).min(slot_region.height * 0.25);
            let top = slot_region.y + inset_y;
            let height = (slot_region.height - 2.0 * inset_y).max(4.0 / scale);
            return Some(Rect::from_min_size(
                origin + Vec2::new((slot_region.x + inset_x) * scale, top * scale),
                Vec2::new(1.0, height * scale),
            ));
        }
        let raw_x = self.resolve_caret_x(caret, node, &region);
        let x = self.selection_caret_x(origin, scale).unwrap_or(raw_x);
        let em_pt = self.caret_font_pt(caret.node);
        let default_top = region.baseline - CARET_ASCENDER_RATIO * em_pt;
        let default_bottom = region.baseline + CARET_DESCENDER_RATIO * em_pt;
        let (top, height) = if let Some(emb) = self.active_embellishment_base() {
            let (mut allowed_top, mut allowed_bottom) = self.clamp_vertical_to_embellishment(
                &emb,
                region.baseline,
                scale,
                default_top,
                default_bottom,
            );
            if allowed_bottom <= allowed_top {
                allowed_top = default_top;
                allowed_bottom = default_bottom;
            }
            let bottom_pad = if emb.under.is_some() {
                0.03 * em_pt
            } else {
                0.06 * em_pt
            };
            let mut fitted_top = (region.y - 0.04 * em_pt).clamp(allowed_top, allowed_bottom);
            let mut fitted_bottom =
                (region.y + region.height + bottom_pad).clamp(allowed_top, allowed_bottom);
            let min_height = (0.35 * em_pt).min((allowed_bottom - allowed_top).max(0.0));
            if fitted_bottom - fitted_top < min_height {
                let center = (fitted_top + fitted_bottom) * 0.5;
                fitted_top = (center - min_height * 0.5)
                    .clamp(allowed_top, (allowed_bottom - min_height).max(allowed_top));
                fitted_bottom = (fitted_top + min_height).min(allowed_bottom);
            }
            (fitted_top, fitted_bottom - fitted_top)
        } else if let Some((emb_top, emb_bottom)) =
            self.adjacent_embellishment_vertical_bounds(caret, node)
        {
            let top = default_top.min(emb_top);
            let bottom = default_bottom.max(emb_bottom);
            (top, bottom - top)
        } else {
            (default_top, default_bottom - default_top)
        };
        Some(Rect::from_min_size(
            origin + Vec2::new(x * scale, top * scale),
            Vec2::new(1.0, (height * scale).max(6.0)),
        ))
    }
}
