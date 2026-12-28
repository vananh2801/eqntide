//! Canvas boundaries behavior.

use super::*;

impl App {
    /// Maps a click on a `FenceDelimiter` token to its enclosing fence's outside or inside boundary stop.
    pub(in crate::app::canvas) fn fence_delimiter_click_caret(
        &self,
        id: u64,
        path: &[usize],
        matched: &eqntide::render::HitRegion,
        point_x: f32,
    ) -> Option<Caret> {
        let node = self.document.editor.node(id)?;
        let Some(&child_idx) = path.last() else {
            return self.document.editor.canonicalize_caret(Caret {
                node: id,
                offset: 0,
            });
        };
        let parent_path = &path[..path.len() - 1];
        let parent_id = self.document.editor.id_at_path(parent_path)?;
        let parent = self.document.editor.node(parent_id)?;
        let form = node_attr(node, "form");
        let is_left_half = point_x < matched.x + matched.width * 0.5;
        let is_prefix = form == Some("prefix") || (form.is_none() && child_idx == 0);
        let is_postfix = form == Some("postfix")
            || (form.is_none() && child_idx + 1 == parent.children.len() && child_idx > 0);
        let candidate = if is_prefix {
            if is_left_half {
                self.enclosing_boundary_caret(parent_path, parent_id, 0)
            } else {
                Caret {
                    node: parent_id,
                    offset: (child_idx + 1).min(parent.children.len()),
                }
            }
        } else if is_postfix {
            if is_left_half {
                Caret {
                    node: parent_id,
                    offset: child_idx,
                }
            } else {
                self.enclosing_boundary_caret(parent_path, parent_id, parent.children.len())
            }
        } else if is_left_half {
            Caret {
                node: parent_id,
                offset: child_idx,
            }
        } else {
            Caret {
                node: parent_id,
                offset: (child_idx + 1).min(parent.children.len()),
            }
        };
        self.document
            .editor
            .canonicalize_caret(candidate)
            .or_else(|| {
                self.nearest_canonical_stop(
                    &self.document.editor.canonical_stops(),
                    Some(parent_path),
                    Pos2::new(point_x, matched.baseline),
                )
            })
    }

    pub(in crate::app::canvas) fn enclosing_boundary_caret(
        &self,
        row_path: &[usize],
        row_id: u64,
        fallback_offset: usize,
    ) -> Caret {
        if let Some(&row_idx) = row_path.last() {
            if let Some(grandparent_id) = self
                .document
                .editor
                .id_at_path(&row_path[..row_path.len() - 1])
            {
                let offset = if fallback_offset == 0 {
                    row_idx
                } else {
                    row_idx + 1
                };
                return Caret {
                    node: grandparent_id,
                    offset,
                };
            }
        }
        Caret {
            node: row_id,
            offset: fallback_offset,
        }
    }

    /// Picks the canonical stop nearest `point` in `(vertical_distance, horizontal_distance)` order.
    pub(in crate::app::canvas) fn nearest_canonical_stop(
        &self,
        stops: &[Caret],
        prefix_path: Option<&[usize]>,
        point: Pos2,
    ) -> Option<Caret> {
        let mut scoped: Vec<Caret> = if let Some(prefix) = prefix_path {
            stops
                .iter()
                .copied()
                .filter(|stop| {
                    self.document
                        .editor
                        .path(stop.node)
                        .is_some_and(|stop_path| stop_path.starts_with(prefix))
                })
                .collect()
        } else {
            Vec::new()
        };
        if scoped.is_empty() {
            if let Some(prefix) = prefix_path {
                if let Some(&child_idx) = prefix.last() {
                    if let Some(parent_id) =
                        self.document.editor.id_at_path(&prefix[..prefix.len() - 1])
                    {
                        for offset in [child_idx, child_idx + 1] {
                            if let Some(stop) = self.document.editor.canonicalize_caret(Caret {
                                node: parent_id,
                                offset,
                            }) {
                                if !scoped.contains(&stop) {
                                    scoped.push(stop);
                                }
                            }
                        }
                    }
                }
            }
        }
        let candidates = if scoped.is_empty() { stops } else { &scoped };
        candidates
            .iter()
            .copied()
            .filter_map(|stop| {
                let node = self.document.editor.node(stop.node)?;
                let region = self
                    .placeholder_region(stop.node)
                    .or_else(|| self.hit_region(stop.node))?;
                let stop_x = self.resolve_caret_x(stop, node, &region);
                let em_pt = self.caret_font_pt(stop.node);
                let top_y = region.y.min(region.baseline - 0.72 * em_pt);
                let bottom_y = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
                let dy = if point.y < top_y {
                    top_y - point.y
                } else if point.y > bottom_y {
                    point.y - bottom_y
                } else {
                    0.0
                };
                let dx = (stop_x - point.x).abs();
                Some(((dy, dx), stop))
            })
            .min_by(|(first_dist, _), (second_dist, _)| {
                first_dist
                    .0
                    .total_cmp(&second_dist.0)
                    .then_with(|| first_dist.1.total_cmp(&second_dist.1))
            })
            .map(|(_, stop)| stop)
            .or_else(|| candidates.first().copied())
    }
}
