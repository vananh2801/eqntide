//! Template slot grouping, sub/superscript base relocation, and AST-to-MathML conversion.

mod helpers;
mod relocation;
mod slots;
use helpers::*;
pub(super) use relocation::apply_mover_to_list;
use slots::*;

mod arrows;
mod basic;
mod decorations;
mod fences;
mod operators;

use crate::mathml::MathNode;

use super::super::typeface::{TF_FUNCTION, TF_SPACE};
use super::characters::{convert_char_to_mathnode, mover_stretchy_accent, munder_stretchy_accent};
use super::embellishment::menclose;
use super::parse::is_math_obj;
use super::MtefObj;

#[derive(Debug, Clone)]
struct ParsedSlot {
    is_empty_option: bool,
    is_pile: bool,
    pile_halign: &'static str,
    pile_lines: Vec<Vec<MtefObj>>,
    objects: Vec<MtefObj>,
}

/// Convert a slice of sibling `MtefObj` records into MathML nodes, coalescing
/// runs of `TF_FUNCTION` letters into named operator identifiers.
pub(super) fn convert_objs(objs: &[MtefObj]) -> Vec<MathNode> {
    let mut nodes = Vec::new();
    let mut idx = 0;
    while idx < objs.len() {
        if function_char(&objs[idx]).is_some() {
            let mut end = idx;
            let mut word = String::new();
            while end < objs.len() {
                if let Some(ch) = function_char(&objs[end]) {
                    word.push(ch);
                    end += 1;
                } else {
                    break;
                }
            }
            if word == "lim"
                && end + 3 < objs.len()
                && matches!(
                    &objs[end],
                    MtefObj::Char {
                        mt_code: 0xEB01 | 0x0020,
                        is_textmode: false,
                        embells,
                        ..
                    } if embells.is_empty()
                )
            {
                let next_word: String = objs[end + 1..objs.len().min(end + 4)]
                    .iter()
                    .filter_map(function_char)
                    .collect();
                if matches!(next_word.as_str(), "sup" | "inf")
                    && objs.get(end + 4).and_then(function_char).is_none()
                {
                    nodes.push(normal_mi(&format!("lim {next_word}")));
                    idx = end + 4;
                    continue;
                }
            }
            if word.len() >= 2 {
                let mut pos = 0;
                while pos < word.len() {
                    let matched_end = (pos + 2..=word.len())
                        .rev()
                        .find(|&cand| crate::symbols::is_function(&word[pos..cand]));
                    if let Some(next_pos) = matched_end {
                        nodes.push(normal_mi(&word[pos..next_pos]));
                        pos = next_pos;
                    } else if pos == 0 {
                        nodes.push(normal_mi(&word));
                        break;
                    } else {
                        nodes.push(normal_mi(&word[pos..]));
                        break;
                    }
                }
                idx = end;
                continue;
            }
        }
        if let Some(node) =
            isolated_ordinary_punctuation(objs, idx).or_else(|| convert_obj(&objs[idx]))
        {
            nodes.push(node);
        }
        idx += 1;
    }
    nodes
}

fn convert_obj(obj: &MtefObj) -> Option<MathNode> {
    match obj {
        MtefObj::Char {
            typeface,
            mt_code,
            is_textmode,
            embells,
        } => convert_char_to_mathnode(*typeface, *mt_code, *is_textmode, embells),
        MtefObj::Line { objects, .. } => {
            Some(MathNode::with_children("mrow", convert_objs(objects)))
        }
        MtefObj::Pile { halign, lines } => {
            let mut pile_lines = Vec::new();
            for line in lines {
                if let MtefObj::Line { objects, .. } = line {
                    pile_lines.push(objects.clone());
                } else if is_math_obj(line) {
                    pile_lines.push(vec![line.clone()]);
                }
            }
            Some(build_pile_node(halign, &pile_lines))
        }
        MtefObj::Matrix {
            rows,
            cols,
            h_just,
            cells,
        } => Some(convert_matrix(*rows, *cols, h_just, cells)),
        MtefObj::Tmpl {
            selector,
            variations,
            subobjects,
        } => convert_tmpl(selector, variations, subobjects),
        MtefObj::SizeMarker | MtefObj::Meta => None,
    }
}

fn convert_matrix(rows: usize, cols: usize, h_just: &str, cells: &[MtefObj]) -> MathNode {
    let mut cell_nodes = Vec::new();
    for cell in cells {
        match cell {
            MtefObj::Line { objects, .. } => {
                cell_nodes.push(convert_objs(objects));
            }
            MtefObj::Pile { .. } => {
                if let Some(pile_node) = convert_obj(cell) {
                    cell_nodes.push(vec![pile_node]);
                }
            }
            _ => {}
        }
    }

    let mut mtable = MathNode::new("mtable");
    let align = match h_just {
        "left" => Some("left"),
        "right" => Some("right"),
        _ => None,
    };
    if let Some(align_val) = align {
        mtable.set_attr("columnalign", align_val);
    }

    let actual_cols = if cols > 0 {
        cols
    } else if rows > 0 && !cell_nodes.is_empty() {
        cell_nodes.len().div_ceil(rows)
    } else {
        1
    };

    for row_chunk in cell_nodes.chunks(actual_cols.max(1)) {
        let mut mtr = MathNode::new("mtr");
        if let Some(align_val) = align {
            mtr.set_attr("columnalign", align_val);
        }
        for cell_children in row_chunk {
            let mut mtd = MathNode::with_children("mtd", cell_children.clone());
            if let Some(align_val) = align {
                mtd.set_attr("columnalign", align_val);
            }
            mtr.children.push(mtd);
        }
        mtable.children.push(mtr);
    }
    mtable
}
fn convert_tmpl(selector: &str, variations: &[&str], subobjects: &[MtefObj]) -> Option<MathNode> {
    let slots = extract_template_slots(selector, variations, subobjects);
    match selector {
        "tmFRACT" | "tmROOT" | "tmSUP" | "tmSUB" | "tmSUBSUP" => {
            basic::convert(selector, variations, &slots)
        }
        "tmPAREN" | "tmBRACK" | "tmBRACE" | "tmANGLE" | "tmBAR" | "tmDBAR" | "tmFLOOR"
        | "tmCEILING" | "tmOBRACK" | "tmINTERVAL" | "tmDIRAC" => {
            fences::convert(selector, variations, &slots)
        }
        "tmHBRACE" | "tmHBRACK" | "tmTILDE" | "tmARC" | "tmHAT" | "tmJSTATUS" | "tmOBAR"
        | "tmUBAR" | "tmVEC" | "tmSTRIKE" | "tmBOX" | "tmLDIV" => {
            decorations::convert(selector, variations, &slots)
        }
        "tmLIM" | "tmSUM" | "tmPROD" | "tmCOPROD" | "tmUNION" | "tmINTER" | "tmSUMOP"
        | "tmINTOP" | "tmINTEG" => operators::convert(selector, variations, &slots),
        "tmARROW" => arrows::convert(selector, variations, &slots),
        _ => {
            let children: Vec<MathNode> =
                slots.iter().map(|slot| slot_to_node(Some(slot))).collect();
            Some(MathNode::with_children("mrow", children))
        }
    }
}

/// Recover an isolated text-mode `,`, `;`, `:`, or `.` (with no adjacent text-mode character)
/// as an ordinary-class `<mo>` token instead of `<mtext>`.
fn isolated_ordinary_punctuation(objs: &[MtefObj], idx: usize) -> Option<MathNode> {
    let MtefObj::Char {
        mt_code,
        is_textmode: true,
        embells,
        ..
    } = &objs[idx]
    else {
        return None;
    };
    if !embells.is_empty() || !matches!(*mt_code, 0x002C | 0x003B | 0x003A | 0x002E) {
        return None;
    }
    let prev = objs[..idx]
        .iter()
        .rev()
        .find(|obj| !matches!(obj, MtefObj::SizeMarker | MtefObj::Meta));
    let next = objs[idx + 1..]
        .iter()
        .find(|obj| !matches!(obj, MtefObj::SizeMarker | MtefObj::Meta));
    if matches!(
        prev,
        Some(MtefObj::Char {
            is_textmode: true,
            ..
        })
    ) || matches!(
        next,
        Some(MtefObj::Char {
            is_textmode: true,
            ..
        })
    ) {
        return None;
    }
    let ch = char::from_u32(*mt_code as u32)?;
    Some(MathNode::ordinary_mo(&ch.to_string()))
}
