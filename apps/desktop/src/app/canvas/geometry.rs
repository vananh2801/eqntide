//! Canvas geometry behavior.

use super::*;

const PLACEHOLDER_CARET_VERTICAL_INSET_RATIO: f32 = 0.12;
const REGION_MIN_ASCENT_EM: f32 = 0.45;

impl App {
    /// Resolves the merged layout bounding box for node `id` in rendered equation coordinates.
    pub(in crate::app) fn hit_region(&self, id: u64) -> Option<eqntide::render::HitRegion> {
        let path = self.document.editor.path(id)?;
        let rendered = self.canvas_render.rendered.as_ref()?;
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
        let (container_id, start, end) = self.document.editor.selection_span()?;
        let node = self.document.editor.node(container_id)?;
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
            let (top_y, bottom_y) = self.region_vertical_band(container_id, &region);
            Some((left_x, top_y, right_x.max(left_x + 2.0), bottom_y))
        } else {
            let mut bounds: Option<(f32, f32, f32, f32)> = None;
            for child_id in self.document.editor.selected_ids() {
                let Some(region) = self.hit_region(child_id) else {
                    continue;
                };
                let (child_top, child_bottom) = self.region_vertical_band(child_id, &region);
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

    /// Checks selected visual regions without treating gaps between them as selected ink.
    pub(in crate::app) fn is_position_on_selection(
        &self,
        position: Pos2,
        origin: Pos2,
        scale: f32,
    ) -> bool {
        let Some((container, _, _)) = self.document.editor.selection_span() else {
            return false;
        };
        if self
            .document
            .editor
            .node(container)
            .is_some_and(|node| node.is_token())
        {
            return self
                .selection_rect(origin, scale)
                .is_some_and(|rect| rect.contains(position));
        }
        self.document
            .editor
            .selected_ids()
            .into_iter()
            .any(|node_id| {
                self.hit_region(node_id).is_some_and(|region| {
                    let (top, bottom) = self.region_vertical_band(node_id, &region);
                    Rect::from_min_max(
                        origin + Vec2::new(region.x, top) * scale,
                        origin + Vec2::new(region.x + region.width.max(2.0), bottom) * scale,
                    )
                    .contains(position)
                })
            })
    }

    /// Computes the ink-fitted vertical span `(top_pt, bottom_pt)` for `region` at `node_id`.
    pub(in crate::app) fn region_vertical_band(
        &self,
        node_id: u64,
        region: &eqntide::render::HitRegion,
    ) -> (f32, f32) {
        let em_pt = self.caret_font_pt(node_id);
        let top = region.y.min(region.baseline - REGION_MIN_ASCENT_EM * em_pt);
        let bottom = (region.y + region.height).max(region.baseline);
        (top, bottom)
    }

    /// Resolves the renderer math style at the insertion node.
    pub(in crate::app::canvas) fn caret_math_style(&self, id: u64) -> CaretMathStyle {
        let Some(path) = self.document.editor.path(id) else {
            return CaretMathStyle::Display;
        };
        let mut node = self.document.editor.root();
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
        let side = height.min(width);
        let square_left = (width - side) * 0.5;
        let square_top = (height - side) * 0.5;
        let caret_width = side.min(1.0);
        let stroke_w = (side * 0.055).clamp(0.85, 1.5);
        let inner_inset = ((side - caret_width) * 0.5).min(stroke_w + (side * 0.14).max(0.8));
        let inset_x = square_left + inner_inset;
        let inset_y = side * PLACEHOLDER_CARET_VERTICAL_INSET_RATIO;
        Rect::from_min_size(
            origin
                + Vec2::new(
                    slot.x * scale + inset_x,
                    slot.y * scale + square_top + inset_y,
                ),
            Vec2::new(caret_width, side - 2.0 * inset_y),
        )
    }

    /// Computes the screen-space caret bar rectangle for the active editor selection/cursor.
    pub(in crate::app) fn caret_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let caret = self.document.editor.caret();
        let node = self.document.editor.node(caret.node)?;
        if let Some(slot_region) = self.placeholder_region(caret.node) {
            return Some(Self::placeholder_caret_rect(&slot_region, origin, scale));
        }
        let region = self.hit_region(caret.node)?;
        let raw_x = self.resolve_caret_x(caret, node, &region);
        let x = self.selection_caret_x(origin, scale).unwrap_or(raw_x);
        let (top, bottom) = self
            .caret_vertical_band(caret.node)
            .unwrap_or_else(|| self.region_vertical_band(caret.node, &region));
        Some(Rect::from_min_size(
            origin + Vec2::new(x * scale, top * scale),
            Vec2::new(1.0, (bottom - top).max(0.0) * scale),
        ))
    }

    /// Computes the screen-space `[left_x, right_x]` underline span joined to `caret_x` when enabled.
    pub(in crate::app) fn caret_underline_span(
        &self,
        origin: Pos2,
        scale: f32,
        caret_x: f32,
    ) -> Option<(f32, f32)> {
        if !self.persisted.caret_underline || self.document.editor.selection_span().is_some() {
            return None;
        }
        let (left_pt, right_pt) = self.caret_active_horizontal_band()?;
        let left = (origin.x + left_pt * scale).min(caret_x);
        let right = (origin.x + right_pt * scale).max(caret_x);
        Some((left, right))
    }

    /// Resolves the node ID defining the active insertion region's vertical bounds for `caret_node_id`.
    fn active_caret_region_id(&self, caret_node_id: u64) -> Option<u64> {
        let mut path = self.document.editor.path(caret_node_id)?;
        let node = self.document.editor.node(caret_node_id)?;
        let mut active_id = if node.is_token() {
            let mut resolved = caret_node_id;
            while path.pop().is_some() {
                let ancestor_id = self.document.editor.id_at_path(&path)?;
                let ancestor = self.document.editor.node(ancestor_id)?;
                if matches!(ancestor.tag.as_str(), "mstyle" | "mpadded" | "mphantom") {
                    continue;
                }
                if ancestor.is_row() {
                    resolved = ancestor_id;
                }
                break;
            }
            resolved
        } else {
            let mut current_id = caret_node_id;
            while let Some(current) = self.document.editor.node(current_id) {
                if !matches!(current.tag.as_str(), "mstyle" | "mpadded" | "mphantom") {
                    break;
                }
                if path.pop().is_none() {
                    break;
                }
                current_id = self.document.editor.id_at_path(&path)?;
            }
            current_id
        };

        // Climb through transparent non-fence `<mrow>` wrappers inside an enclosing baseline row
        // (such as trailing body slots created by `\sum`/`\bigcup`/`\int` templates).
        while let Some(current) = self.document.editor.node(active_id) {
            if !is_transparent_row_wrapper(current) {
                break;
            }
            let mut next_path = path.clone();
            let mut climbed = None;
            while next_path.pop().is_some() {
                let ancestor_id = self.document.editor.id_at_path(&next_path)?;
                let ancestor = self.document.editor.node(ancestor_id)?;
                if matches!(ancestor.tag.as_str(), "mstyle" | "mpadded" | "mphantom") {
                    continue;
                }
                if is_transparent_baseline_parent(ancestor) {
                    climbed = Some((ancestor_id, next_path));
                }
                break;
            }
            let Some((parent_id, parent_path)) = climbed else {
                break;
            };
            active_id = parent_id;
            path = parent_path;
        }
        Some(active_id)
    }

    /// Computes the vertical `(top_pt, bottom_pt)` band for a non-placeholder caret at `caret_node_id`.
    fn caret_vertical_band(&self, caret_node_id: u64) -> Option<(f32, f32)> {
        let target_id = self.active_caret_region_id(caret_node_id)?;
        let target_node = self.document.editor.node(target_id)?;
        if target_node.tag == "msqrt" && !target_node.children.is_empty() {
            let mut band: Option<(f32, f32)> = None;
            for child in &target_node.children {
                let Some(region) = self.hit_region(child.id) else {
                    continue;
                };
                let (child_top, child_bottom) = self.region_vertical_band(child.id, &region);
                band = Some(match band {
                    Some((min_y, max_y)) => (min_y.min(child_top), max_y.max(child_bottom)),
                    None => (child_top, child_bottom),
                });
            }
            if let Some(children_band) = band {
                return Some(children_band);
            }
        }
        let region = self.hit_region(target_id)?;
        Some(self.region_vertical_band(target_id, &region))
    }

    /// Resolves the horizontal `(left_pt, right_pt)` bounds of the active insertion region.
    fn caret_active_horizontal_band(&self) -> Option<(f32, f32)> {
        let caret = self.document.editor.caret();
        if self.placeholder_region(caret.node).is_some() {
            return None;
        }
        let target_id = self.active_caret_region_id(caret.node)?;
        let target_node = self.document.editor.node(target_id)?;
        if target_node.tag == "msqrt" && !target_node.children.is_empty() {
            let mut span: Option<(f32, f32)> = None;
            for child in &target_node.children {
                let Some(region) = self.hit_region(child.id) else {
                    continue;
                };
                let child_right = region.x + region.width;
                span = Some(match span {
                    Some((min_x, max_x)) => (min_x.min(region.x), max_x.max(child_right)),
                    None => (region.x, child_right),
                });
            }
            if let Some(children_span) = span {
                return Some(children_span);
            }
        }
        let region = self.hit_region(target_id)?;
        Some((region.x, region.x + region.width))
    }
}

fn is_transparent_row_wrapper(node: &eqntide_editor::Node) -> bool {
    node.tag == "mrow"
        && !node.children.first().is_some_and(|child| {
            child.is_fence_delimiter() && node_attr(child, "form") != Some("postfix")
        })
}

fn is_transparent_baseline_parent(node: &eqntide_editor::Node) -> bool {
    matches!(node.tag.as_str(), "math" | "mtd") || is_transparent_row_wrapper(node)
}
