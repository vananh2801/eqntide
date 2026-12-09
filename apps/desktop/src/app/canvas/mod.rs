//! Visual equation canvas painting, placeholder hit-testing, caret geometry, and LaTeX source box.

use super::{App, CANVAS_FONT_PT, CONTENT_PADDING, LATEX_INPUT_HEIGHT, LATEX_PANEL_HEIGHT};
use crate::{
    settings::StartupFocus,
    theme::{self, CanvasPalette},
    ui::scroll::{ctrl_wheel_steps, step_snapped_value},
};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use eqntide_editor::Caret;
use std::time::{Duration, Instant};

const CARET_ASCENDER_RATIO: f32 = 0.85;
const CARET_DESCENDER_RATIO: f32 = 0.20;

mod boundaries;
mod focus;
mod geometry;
mod hit_test;
mod mode_popup;
mod navigation;
mod painting;
mod selection;
mod structural;

pub(in crate::app) use mode_popup::ModePopupState;

struct ActiveEmbellishment<'a> {
    over: Option<&'a eqntide_editor::Node>,
    under: Option<&'a eqntide_editor::Node>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaretMathStyle {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl CaretMathStyle {
    fn is_script(self) -> bool {
        matches!(self, Self::Script | Self::ScriptScript)
    }

    fn for_fraction(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Text,
            Self::Script | Self::ScriptScript => self,
        }
    }

    fn for_script(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Script,
            Self::Script | Self::ScriptScript => Self::ScriptScript,
        }
    }

    fn apply_scriptlevel(self, raw: &str, displaystyle: Option<&str>) -> Self {
        let trimmed = raw.trim();
        let current_level: i32 = match self {
            Self::Display | Self::Text => 0,
            Self::Script => 1,
            Self::ScriptScript => 2,
        };
        let next_level = if trimmed.starts_with('+') || trimmed.starts_with('-') {
            trimmed
                .parse::<i32>()
                .map_or(current_level, |delta| (current_level + delta).max(0))
        } else {
            trimmed
                .parse::<i32>()
                .map_or(current_level, |abs| abs.max(0))
        };
        match next_level {
            0 => {
                if displaystyle == Some("true") || matches!(self, Self::Display) {
                    Self::Display
                } else {
                    Self::Text
                }
            }
            1 => Self::Script,
            _ => Self::ScriptScript,
        }
    }
}

fn anchored_canvas_scroll_offset(
    old_zoom: f32,
    new_zoom: f32,
    old_offset: Vec2,
    cursor_in_viewport: Vec2,
    content_size: Vec2,
    viewport_size: Vec2,
) -> Vec2 {
    let pad = Vec2::new(4.0, 8.0);
    let ratio = new_zoom / old_zoom.max(f32::EPSILON);
    let raw_offset = pad + (old_offset + cursor_in_viewport - pad) * ratio - cursor_in_viewport;
    let max_offset = (content_size - viewport_size).max(Vec2::ZERO);
    raw_offset.clamp(Vec2::ZERO, max_offset)
}

fn is_decorative_embellishment(node: &eqntide_editor::Node) -> bool {
    matches!(node.tag.as_str(), "mover" | "munder" | "munderover")
        && !node.is_decorative_under_over_child(0)
        && (1..node.children.len()).any(|idx| node.is_decorative_under_over_child(idx))
}

fn node_attr<'a>(node: &'a eqntide_editor::Node, name: &str) -> Option<&'a str> {
    node.attrs
        .iter()
        .find(|(attr_name, _)| attr_name == name)
        .map(|(_, attr_val)| attr_val.as_str())
}

fn mmultiscripts_vertical_target(
    parent: &eqntide_editor::Node,
    index: usize,
    down: bool,
) -> Option<usize> {
    if index == 0 {
        return None;
    }
    let mp_idx = parent
        .children
        .iter()
        .position(|child| child.tag == "mprescripts");
    let (group_start, group_end) = match mp_idx {
        Some(mp) if index > mp => (mp + 1, parent.children.len()),
        Some(mp) => (1, mp),
        None => (1, parent.children.len()),
    };
    let rel = index - group_start;
    let target = if rel.is_multiple_of(2) && !down {
        index + 1
    } else if !rel.is_multiple_of(2) && down {
        index - 1
    } else {
        return None;
    };
    (target >= group_start
        && target < group_end
        && parent
            .children
            .get(target)
            .is_some_and(|child| !matches!(child.tag.as_str(), "mprescripts" | "none")))
    .then_some(target)
}

fn is_vertical_target_node(node: &eqntide_editor::Node, stops: &[Caret]) -> bool {
    if node.is_fence_delimiter() {
        return false;
    }
    if node.is_row() && node.children.is_empty() {
        return true;
    }
    node.is_token() && stops.iter().any(|stop| stop.node == node.id)
}

fn nearest_offset_and_x(
    node: &eqntide_editor::Node,
    region: &eqntide::render::HitRegion,
    target_x: f32,
) -> (usize, f32) {
    if !node.is_token() {
        return (0, region.x + region.width * 0.5);
    }
    let char_count = node.text.chars().count();
    if region.carets.len() == char_count + 1 {
        let (offset, caret_x) = region
            .carets
            .iter()
            .enumerate()
            .min_by(|(_, left_x), (_, right_x)| {
                (**left_x - target_x)
                    .abs()
                    .total_cmp(&(**right_x - target_x).abs())
            })
            .map_or((0, region.x), |(idx, caret_x)| (idx, *caret_x));
        return (offset.min(char_count), caret_x);
    }
    if char_count == 0 {
        return (0, region.x + region.width * 0.5);
    }
    let offset = ((target_x - region.x) / region.width.max(1.0) * char_count as f32)
        .round()
        .clamp(0.0, char_count as f32) as usize;
    let caret_x = region.x + region.width * offset as f32 / char_count as f32;
    (offset, caret_x)
}

fn dx_to_region(region: &eqntide::render::HitRegion, x: f32) -> f32 {
    if x < region.x {
        region.x - x
    } else if x > region.x + region.width {
        x - (region.x + region.width)
    } else {
        0.0
    }
}

fn visual_child_order(parent: &eqntide_editor::Node, child_idx: usize) -> (u8, usize) {
    match parent.tag.as_str() {
        "mroot" => (0, usize::MAX - child_idx),
        "mmultiscripts" => {
            let mp_idx = parent
                .children
                .iter()
                .position(|child| child.tag == "mprescripts");
            if mp_idx.is_some_and(|mp| child_idx > mp) {
                (0, child_idx)
            } else if child_idx == 0 {
                (1, 0)
            } else {
                (2, child_idx)
            }
        }
        _ => (0, child_idx),
    }
}
