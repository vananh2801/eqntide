//! Canonical caret stop collection and boundary deduplication.
//!
//! Nested `<mrow>` wrappers and adjacent tokens share logical cursor positions.
//! `collect_stops` tags raw positions with a monotonically advancing `group`
//! counter, and `canonical_stops` selects the highest-preference stop per group
//! while maintaining a reverse map from any valid [`Caret`] to its stop index.

use unicode_segmentation::UnicodeSegmentation;

use crate::navigation::Caret;
use crate::node::{is_effectively_empty, is_fence_mrow, Node, NodeId};

impl Node {
    /// Returns `true` if `children[child_idx]` is a procedurally drawn decorative `<mo>`
    /// (accent, bar, underbrace, or labeled arrow) inside `<mover>`, `<munder>`, or `<munderover>`.
    pub fn is_decorative_under_over_child(&self, child_idx: usize) -> bool {
        is_decorative_under_over_child(self, child_idx)
    }

    /// Populates `stops_out` with the ordered canonical caret stops inside this subtree.
    pub(crate) fn stops(&self, stops_out: &mut Vec<Caret>) {
        let (canonical, _) = self.canonical_stops();
        *stops_out = canonical;
    }

    /// Computes deduplicated caret stops and a lookup mapping every raw caret in the subtree
    /// to its canonical index.
    pub(crate) fn canonical_stops(&self) -> (Vec<Caret>, Vec<(Caret, usize)>) {
        let mut raw_stops = Vec::new();
        let mut group = 0;
        self.collect_stops(0, &mut group, &mut raw_stops);
        let mut canonical = Vec::new();
        let mut caret_to_idx = Vec::with_capacity(raw_stops.len());
        let mut start_idx = 0;
        while start_idx < raw_stops.len() {
            let group_id = raw_stops[start_idx].group;
            let mut end_idx = start_idx + 1;
            while end_idx < raw_stops.len() && raw_stops[end_idx].group == group_id {
                end_idx += 1;
            }
            let Some(preferred) = raw_stops[start_idx..end_idx]
                .iter()
                .max_by_key(|entry| entry.preference())
            else {
                start_idx = end_idx;
                continue;
            };
            let canonical_idx = canonical.len();
            canonical.push(preferred.caret);
            for entry in &raw_stops[start_idx..end_idx] {
                caret_to_idx.push((entry.caret, canonical_idx));
            }
            start_idx = end_idx;
        }
        (canonical, caret_to_idx)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopKind {
    FenceDelimiter,
    FenceRow,
    Row,
    TextBoundary,
    TokenStart,
    EmptyPlaceholder,
    TokenRest,
}

#[derive(Clone, Copy)]
struct StopEntry {
    caret: Caret,
    group: usize,
    depth: usize,
    kind: StopKind,
}

impl StopEntry {
    /// Priority key used to pick a single canonical caret when multiple tree positions share a visual boundary.
    fn preference(&self) -> (u8, isize) {
        match self.kind {
            StopKind::TextBoundary => (6, self.depth as isize),
            StopKind::TokenRest => (5, self.depth as isize),
            StopKind::EmptyPlaceholder => (4, self.depth as isize),
            StopKind::TokenStart => (3, self.depth as isize),
            StopKind::Row => (2, self.depth as isize),
            StopKind::FenceRow => (1, -(self.depth as isize)),
            StopKind::FenceDelimiter => (0, 0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArrowMatch {
    Right,
    Other,
}

impl Node {
    /// Recursively emits raw [`StopEntry`] records in visual left-to-right order,
    /// advancing `group` whenever crossing a visible character, delimiter, or slot boundary.
    fn collect_stops(&self, depth: usize, group: &mut usize, stops_out: &mut Vec<StopEntry>) {
        if self.is_opaque() {
            if last_in_group_is_token_or_placeholder(stops_out, *group) {
                *group += 1;
            }
            *group += 1;
            return;
        }
        if matches!(self.tag.as_str(), "mprescripts" | "none") {
            return;
        }
        if is_invisible_or_empty_mo(self) {
            return;
        }
        if self.is_token() {
            let char_len = self.text.chars().count();
            if self.tag == "mtext" {
                *group += 1;
                let mut offset = 0;
                for grapheme in self.text.graphemes(true) {
                    stops_out.push(StopEntry {
                        caret: Caret {
                            node: self.id,
                            offset,
                        },
                        group: *group,
                        depth,
                        kind: StopKind::TokenRest,
                    });
                    let next_offset = offset + grapheme.chars().count();
                    for inner_offset in offset + 1..next_offset {
                        stops_out.push(StopEntry {
                            caret: Caret {
                                node: self.id,
                                offset: inner_offset,
                            },
                            group: *group,
                            depth,
                            kind: StopKind::TokenStart,
                        });
                    }
                    offset = next_offset;
                    *group += 1;
                }
                stops_out.push(StopEntry {
                    caret: Caret {
                        node: self.id,
                        offset,
                    },
                    group: *group,
                    depth,
                    kind: if char_len == 0 {
                        StopKind::EmptyPlaceholder
                    } else {
                        StopKind::TokenRest
                    },
                });
                *group += 1;
            } else if self.is_fence_delimiter() {
                stops_out.push(StopEntry {
                    caret: Caret {
                        node: self.id,
                        offset: 0,
                    },
                    group: *group,
                    depth,
                    kind: StopKind::FenceDelimiter,
                });
                if !self.text.trim().is_empty() {
                    for offset in 1..=char_len {
                        *group += 1;
                        stops_out.push(StopEntry {
                            caret: Caret {
                                node: self.id,
                                offset,
                            },
                            group: *group,
                            depth,
                            kind: StopKind::FenceDelimiter,
                        });
                    }
                }
            } else if char_len == 0 {
                if last_in_group_is_token_or_placeholder(stops_out, *group) {
                    *group += 1;
                }
                stops_out.push(StopEntry {
                    caret: Caret {
                        node: self.id,
                        offset: 0,
                    },
                    group: *group,
                    depth,
                    kind: StopKind::EmptyPlaceholder,
                });
            } else {
                if stops_out.last().is_some_and(|entry| {
                    entry.group == *group && entry.kind == StopKind::EmptyPlaceholder
                }) {
                    *group += 1;
                }
                stops_out.push(StopEntry {
                    caret: Caret {
                        node: self.id,
                        offset: 0,
                    },
                    group: *group,
                    depth,
                    kind: StopKind::TokenStart,
                });
                for offset in 1..=char_len {
                    *group += 1;
                    stops_out.push(StopEntry {
                        caret: Caret {
                            node: self.id,
                            offset,
                        },
                        group: *group,
                        depth,
                        kind: StopKind::TokenRest,
                    });
                }
            }
            return;
        }
        if self.is_row() {
            self.collect_row_stops(depth, group, stops_out, false);
            return;
        }
        if matches!(self.tag.as_str(), "mstyle" | "mpadded" | "mphantom") {
            for child in &self.children {
                child.collect_stops(depth + 1, group, stops_out);
            }
            return;
        }
        if self.tag == "mspace" {
            if last_in_group_is_token_or_placeholder(stops_out, *group) {
                *group += 1;
            }
            *group += 1;
            return;
        }
        if self.tag == "mroot" {
            *group += 1;
            // Visual left-to-right order places degree (`children[1]`) before radicand (`children[0]`).
            if let Some(degree) = self.children.get(1) {
                degree.collect_stops(depth + 1, group, stops_out);
                *group += 1;
            }
            if let Some(radicand) = self.children.first() {
                radicand.collect_stops(depth + 1, group, stops_out);
                *group += 1;
            }
            for extra in self.children.iter().skip(2) {
                extra.collect_stops(depth + 1, group, stops_out);
                *group += 1;
            }
            return;
        }
        if self.tag == "mmultiscripts" {
            *group += 1;
            if !self.children.is_empty() {
                let scripts = &self.children[1..];
                let (postscripts, prescripts) =
                    match scripts.iter().position(|child| child.tag == "mprescripts") {
                        Some(mp_idx) => (&scripts[..mp_idx], &scripts[mp_idx + 1..]),
                        None => (scripts, &[][..]),
                    };
                for child in prescripts {
                    if !matches!(child.tag.as_str(), "none" | "mprescripts") {
                        child.collect_stops(depth + 1, group, stops_out);
                        *group += 1;
                    }
                }
                let base = &self.children[0];
                if !matches!(base.tag.as_str(), "none" | "mprescripts") {
                    base.collect_stops(depth + 1, group, stops_out);
                    *group += 1;
                }
                for child in postscripts {
                    if !matches!(child.tag.as_str(), "none" | "mprescripts") {
                        child.collect_stops(depth + 1, group, stops_out);
                        *group += 1;
                    }
                }
            }
            return;
        }
        if matches!(self.tag.as_str(), "mover" | "munder" | "munderover") {
            *group += 1;
            for (index, child) in self.children.iter().enumerate() {
                if is_decorative_under_over_child(self, index) {
                    continue;
                }
                child.collect_stops(depth + 1, group, stops_out);
                *group += 1;
            }
            return;
        }
        if matches!(self.tag.as_str(), "msub" | "msup" | "msubsup") {
            *group += 1;
            for (index, child) in self.children.iter().enumerate() {
                if index == 0 && is_eval_bar_base(child) {
                    continue;
                }
                if index == 0 && is_fenced_eval_bar_base(child) {
                    child.collect_row_stops(depth + 1, group, stops_out, true);
                    *group += 1;
                    continue;
                }
                child.collect_stops(depth + 1, group, stops_out);
                *group += 1;
            }
            return;
        }
        // Structural containers (`mfrac`, `mtable`, `menclose`, etc.)
        // have visible boundaries around and between their child slots.
        *group += 1;
        for child in &self.children {
            child.collect_stops(depth + 1, group, stops_out);
            *group += 1;
        }
    }

    /// Collects stops for a row-like container (`math`, `mrow`, `mtd`, `msqrt`),
    /// optionally skipping a trailing evaluation-bar `<mo>|</mo>` inside an `<msub>`/`<msup>`/`<msubsup>` base.
    fn collect_row_stops(
        &self,
        depth: usize,
        group: &mut usize,
        stops_out: &mut Vec<StopEntry>,
        skip_trailing_eval_bar: bool,
    ) {
        let is_radical = self.tag == "msqrt";
        if !skip_trailing_eval_bar
            && self.children.len() <= 1
            && is_effectively_empty(self)
            && self
                .children
                .first()
                .is_none_or(|child| !matches!(child.tag.as_str(), "mtext" | "mo"))
        {
            if is_radical || last_in_group_is_token_or_placeholder(stops_out, *group) {
                *group += 1;
            }
            let placeholder_id = deepest_empty_id(self);
            stops_out.push(StopEntry {
                caret: Caret {
                    node: placeholder_id,
                    offset: 0,
                },
                group: *group,
                depth,
                kind: StopKind::EmptyPlaceholder,
            });
            if is_radical {
                *group += 1;
            }
            return;
        }
        if is_radical {
            *group += 1;
        }
        let row_kind = if is_fence_mrow(self) {
            StopKind::FenceRow
        } else {
            StopKind::Row
        };
        stops_out.push(StopEntry {
            caret: Caret {
                node: self.id,
                offset: 0,
            },
            group: *group,
            depth,
            kind: if self
                .children
                .first()
                .is_some_and(|node| node.tag == "mtext")
            {
                StopKind::TextBoundary
            } else {
                row_kind
            },
        });
        let last_idx = self.children.len().saturating_sub(1);
        for (index, child) in self.children.iter().enumerate() {
            if skip_trailing_eval_bar && index == last_idx {
                continue;
            }
            child.collect_stops(depth + 1, group, stops_out);
            let next_visible_is_text = !(skip_trailing_eval_bar && index + 1 == last_idx)
                && self
                    .children
                    .get(index + 1)
                    .is_some_and(|node| node.tag == "mtext");
            stops_out.push(StopEntry {
                caret: Caret {
                    node: self.id,
                    offset: index + 1,
                },
                group: *group,
                depth,
                kind: if child.tag == "mtext" || next_visible_is_text {
                    StopKind::TextBoundary
                } else {
                    row_kind
                },
            });
        }
        if is_radical {
            *group += 1;
        }
    }
}

/// Returns `true` if `stops_out` ends with a token-rest or empty-placeholder stop in `group_id`.
fn last_in_group_is_token_or_placeholder(stops_out: &[StopEntry], group_id: usize) -> bool {
    stops_out.last().is_some_and(|entry| {
        entry.group == group_id
            && matches!(entry.kind, StopKind::TokenRest | StopKind::EmptyPlaceholder)
    })
}

/// Descends through single-child empty wrappers to find the innermost placeholder [`NodeId`],
/// avoiding `<mo>` nodes that emit no layout hit region.
fn deepest_empty_id(node: &Node) -> NodeId {
    let mut current = node;
    while let Some(first) = current.children.first() {
        if first.tag == "mo" {
            break;
        }
        current = first;
    }
    current.id
}

/// Returns `true` for non-fence `<mo>` operators whose content produces no visible glyph or width.
fn is_invisible_or_empty_mo(node: &Node) -> bool {
    node.tag == "mo"
        && !node.is_fence_delimiter()
        && node.text.chars().all(|ch| {
            ch.is_whitespace() || matches!(ch, '\u{00A0}' | '\u{200B}' | '\u{2061}'..='\u{2064}')
        })
}

/// Returns `true` if `parent.children[child_idx]` is a procedurally drawn decorative `<mo>`
/// inside `<mover>`, `<munder>`, or `<munderover>` (matching `bigop.rs` and `arrow.rs`).
fn is_decorative_under_over_child(parent: &Node, child_idx: usize) -> bool {
    let first = parent.children.first();
    let base_char = first
        .filter(|base| base.tag == "mo")
        .and_then(|base| base.text.trim().chars().next());
    if base_char.is_some_and(eqntide::symbols::is_integral) {
        return false;
    }
    if labeled_arrow_op_index(parent) == Some(child_idx) {
        return true;
    }
    let is_math_big_op = base_char.is_some_and(eqntide::symbols::is_big_op);
    let is_big = is_math_big_op
        || first.is_some_and(|base_node| {
            base_node.tag == "mi" && eqntide::symbols::is_function(base_node.text.trim())
        });
    let (under_idx, over_idx) = match parent.tag.as_str() {
        "munder" => (Some(1), None),
        "mover" => (None, Some(1)),
        "munderover" => (Some(1), Some(2)),
        _ => (None, None),
    };
    if Some(child_idx) == over_idx {
        let Some(over) = parent.children.get(child_idx) else {
            return false;
        };
        return over.tag == "mo"
            && !is_big
            && over
                .text
                .trim()
                .chars()
                .next()
                .is_some_and(eqntide::symbols::is_accent);
    }
    if Some(child_idx) == under_idx {
        let Some(under) = parent.children.get(child_idx) else {
            return false;
        };
        if under.tag != "mo" {
            return false;
        }
        let under_accent = !is_big
            && parent.attr("accentunder") == Some("true")
            && under
                .text
                .trim()
                .chars()
                .next()
                .is_some_and(eqntide::symbols::is_accent);
        let is_brace_under = under.text.trim() == "\u{23DF}";
        let is_bar_under = !is_big
            && under
                .text
                .trim()
                .chars()
                .next()
                .is_some_and(|ch| matches!(ch, '_' | '\u{0332}' | '\u{00AF}' | '\u{203E}'));
        return under_accent || is_brace_under || is_bar_under;
    }
    false
}

/// Returns the child index of the procedural arrow `<mo>` when `node` matches `arrow::template_of`.
fn labeled_arrow_op_index(node: &Node) -> Option<usize> {
    if node.attr("accent") == Some("true") || node.attr("accentunder") == Some("true") {
        return None;
    }
    let base = node.children.first()?;
    let (under_idx, over_idx) = match node.tag.as_str() {
        "munder" => (Some(1), None),
        "mover" => (None, Some(1)),
        "munderover" => (Some(1), Some(2)),
        _ => return None,
    };
    let under = under_idx.and_then(|idx| node.children.get(idx));
    let over = over_idx.and_then(|idx| node.children.get(idx));
    let is_label =
        |label_node: Option<&Node>| label_node.is_none_or(|inner| mo_arrow_kind(inner).is_none());
    if mo_arrow_kind(base).is_some()
        && (under.is_some() || over.is_some())
        && is_label(under)
        && is_label(over)
    {
        return Some(0);
    }
    if over
        .and_then(mo_arrow_kind)
        .is_some_and(|kind| kind != ArrowMatch::Right)
    {
        return over_idx;
    }
    if under.and_then(mo_arrow_kind).is_some() && !base.text.contains("lim") {
        return under_idx;
    }
    None
}

/// Matches the horizontal arrow characters recognized by `render::layout::arrow::arrow_dir`.
fn mo_arrow_kind(node: &Node) -> Option<ArrowMatch> {
    if node.tag != "mo" {
        return None;
    }
    let ch = node.text.trim().chars().next()?;
    match ch {
        '\u{2192}' | '\u{27F6}' | '\u{20D7}' => Some(ArrowMatch::Right),
        '\u{2190}' | '\u{27F5}' | '\u{20D6}' | '\u{2194}' | '\u{27F7}' | '\u{20E1}' | '⇒' | '⟹'
        | '⇐' | '⟸' | '⇔' | '⟺' | '⇀' | '\u{20D1}' | '↼' | '\u{20D0}' | '⇁' | '↽' | '⇌' | '⇋'
        | '↦' | '⟼' | '↤' | '⟻' | '⇄' | '⇆' => Some(ArrowMatch::Other),
        _ => None,
    }
}

/// Matches `render::layout::delimiter::is_eval_bar_base` for standalone `|` bases.
fn is_eval_bar_base(node: &Node) -> bool {
    let text = node.text.trim();
    if (node.tag == "mo" || node.tag == "mi") && (text == "|" || text == "\u{2223}") {
        return true;
    }
    if node.tag == "mrow" && node.children.len() == 1 {
        let child = &node.children[0];
        let child_text = child.text.trim();
        return (child.tag == "mo" || child.tag == "mi")
            && (child_text == "|" || child_text == "\u{2223}");
    }
    false
}

/// Matches `<mrow><mo empty/>...<mo>|</mo></mrow>` evaluation-bar bases (e.g. `\left. x \right|_{0}^{1}`).
fn is_fenced_eval_bar_base(node: &Node) -> bool {
    if node.tag != "mrow" || node.children.len() < 2 {
        return false;
    }
    let first = &node.children[0];
    let last = &node.children[node.children.len() - 1];
    first.tag == "mo" && first.text.trim().is_empty() && is_eval_bar_base(last)
}
