//! Canvas hit test behavior.

use super::*;

impl App {
    /// Maps a screen-space pointer coordinate to the deepest matching structural [`Caret`].
    pub(in crate::app) fn hit_test_caret(
        &self,
        pos: Pos2,
        origin: Pos2,
        scale: f32,
    ) -> Option<Caret> {
        let rendered = self.canvas_render.rendered.as_ref()?;
        let point = ((pos - origin) / scale).to_pos2();
        let contains = |region: &eqntide::render::HitRegion, margin: f32| {
            point.x >= region.x - margin
                && point.x <= region.x + region.width + margin
                && point.y >= region.y - margin
                && point.y <= region.y + region.height + margin
        };
        let matched = rendered
            .preview
            .regions
            .iter()
            .filter(|region| contains(region, 0.0))
            .max_by_key(|region| region.path.len())
            .or_else(|| {
                rendered
                    .preview
                    .regions
                    .iter()
                    .filter(|region| contains(region, 1.0))
                    .max_by_key(|region| region.path.len())
            });
        let Some(matched) = matched else {
            let root_id = self.document.editor.root().id;
            let root_region = self.hit_region(root_id).or_else(|| {
                rendered
                    .preview
                    .regions
                    .iter()
                    .find(|region| region.path.is_empty())
                    .cloned()
            });
            if root_region.is_some_and(|root| point.x < root.x) {
                return self.document.editor.canonical_stops().into_iter().next();
            }
            return self
                .document
                .editor
                .trailing_caret_in(root_id)
                .and_then(|caret| self.document.editor.canonicalize_caret(caret))
                .or_else(|| self.document.editor.canonical_stops().into_iter().last());
        };
        let mut path = matched.path.clone();
        let id = loop {
            if let Some(id) = self.document.editor.id_at_path(&path) {
                break id;
            }
            path.pop()?;
        };
        let mut id = id;
        for depth in 0..=path.len() {
            if let Some(ancestor) = self.document.editor.id_at_path(&path[..depth]) {
                if self
                    .document
                    .editor
                    .node(ancestor)
                    .is_some_and(|node| node.is_opaque())
                {
                    id = ancestor;
                    path.truncate(depth);
                    break;
                }
            }
        }
        let node = self.document.editor.node(id)?;
        // Unknown elements are selected atomically, never flattened into text.
        if node.is_opaque() {
            return Some(Caret {
                node: id,
                offset: 0,
            });
        }
        if node.is_fence_delimiter() {
            return self.fence_delimiter_click_caret(id, &path, matched, point.x);
        }
        if node.is_token() {
            let stops = self.document.editor.canonical_stops();
            if !stops.iter().any(|stop| stop.node == id) {
                return self
                    .nearest_canonical_stop(&stops, Some(&path), point)
                    .or_else(|| {
                        self.document.editor.canonicalize_caret(Caret {
                            node: id,
                            offset: 0,
                        })
                    });
            }
            let char_count = node.text.chars().count();
            let offset = if matched.carets.len() == char_count + 1 {
                matched
                    .carets
                    .iter()
                    .enumerate()
                    .min_by(|(_, left_x), (_, right_x)| {
                        (**left_x - point.x)
                            .abs()
                            .total_cmp(&(**right_x - point.x).abs())
                    })
                    .map_or(0, |(idx, _)| idx)
            } else {
                ((point.x - matched.x) / matched.width.max(1.0) * char_count as f32)
                    .round()
                    .clamp(0.0, char_count as f32) as usize
            };
            return Some(Caret { node: id, offset });
        }
        if node.is_row() {
            if node.children.is_empty() {
                let candidate = Caret {
                    node: id,
                    offset: 0,
                };
                return self
                    .document
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            let offset = node
                .children
                .iter()
                .position(|child| {
                    self.hit_region(child.id)
                        .is_some_and(|region| point.x < region.x + region.width / 2.0)
                })
                .unwrap_or(node.children.len());
            if offset == 0 {
                let candidate = Caret {
                    node: id,
                    offset: 0,
                };
                return self
                    .document
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            if let Some(next_child) = node.children.get(offset) {
                if let (Some((prev_child, prev_region)), Some(next_region)) = (
                    node.children[..offset]
                        .iter()
                        .rev()
                        .find_map(|child| self.hit_region(child.id).map(|region| (child, region))),
                    self.hit_region(next_child.id),
                ) {
                    let gap_midpoint = (prev_region.x + prev_region.width + next_region.x) * 0.5;
                    if point.x < gap_midpoint
                        && prev_child.is_token()
                        && !prev_child.is_fence_delimiter()
                    {
                        let candidate = Caret {
                            node: prev_child.id,
                            offset: prev_child.text.chars().count(),
                        };
                        return self
                            .document
                            .editor
                            .canonicalize_caret(candidate)
                            .or(Some(candidate));
                    }
                }
            }
            if offset == node.children.len() {
                let trailing = self
                    .document
                    .editor
                    .trailing_caret_in(id)
                    .unwrap_or(Caret { node: id, offset });
                return self
                    .document
                    .editor
                    .canonicalize_caret(trailing)
                    .or(Some(trailing));
            }
            let candidate = Caret { node: id, offset };
            let next_child = &node.children[offset];
            if next_child.is_fence_delimiter() || self.hit_region(next_child.id).is_none() {
                return self
                    .document
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            return Some(candidate);
        }
        let stops = self.document.editor.canonical_stops();
        self.nearest_canonical_stop(&stops, Some(&path), point)
            .or_else(|| {
                self.document.editor.canonicalize_caret(Caret {
                    node: id,
                    offset: 0,
                })
            })
    }
}
