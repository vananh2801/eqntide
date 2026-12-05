//! Relocation conversion stages.

use super::*;

/// Relocate adjacent base objects into MTEF `tmSUB` / `tmSUP` / `tmSUBSUP` templates
/// recursively across `objects` (and strip MTEF zero-width space `0xEF01` markers).
pub(in crate::mtef::decode) fn apply_mover_to_list(objects: &mut Vec<MtefObj>) {
    // Strip 0xEF01 (MT Zero Space) and recurse into children first.
    objects.retain(|obj| {
        !matches!(
            obj,
            MtefObj::Char {
                mt_code: 0xEF01,
                ..
            }
        )
    });

    for obj in objects.iter_mut() {
        match obj {
            MtefObj::Tmpl { subobjects, .. } => apply_mover_to_list(subobjects),
            MtefObj::Line { objects: inner, .. } => apply_mover_to_list(inner),
            MtefObj::Pile { lines, .. } => apply_mover_to_list(lines),
            MtefObj::Matrix { cells, .. } => apply_mover_to_list(cells),
            _ => {}
        }
    }

    // Pass 1: tmSUP / tmSUB / tmSUBSUP without tvSU_PRECEDES take their preceding base.
    let mut idx = 0;
    while idx < objects.len() {
        let is_following_subsup = matches!(
            &objects[idx],
            MtefObj::Tmpl {
                selector: "tmSUP" | "tmSUB" | "tmSUBSUP",
                variations,
                ..
            } if !variations.contains(&"tvSU_PRECEDES")
        );
        if !is_following_subsup {
            idx += 1;
            continue;
        }

        let prev_cand = (0..idx).rev().find(|&pos| is_suitable_base(&objects[pos]));
        if let Some(base_idx) = prev_cand {
            let close_code = match &objects[base_idx] {
                MtefObj::Char { mt_code, .. } => close_open_pair(*mt_code),
                _ => None,
            };
            let base_objs: Vec<MtefObj> = if let Some(open_code) = close_code {
                let open_pos = (0..base_idx).rev().find(|&pos| {
                    matches!(&objects[pos], MtefObj::Char { mt_code, .. } if *mt_code == open_code)
                });
                if let Some(start) = open_pos {
                    let drained: Vec<MtefObj> = objects.drain(start..=base_idx).collect();
                    idx -= drained.len();
                    drained
                } else {
                    let base = objects.remove(base_idx);
                    idx -= 1;
                    vec![base]
                }
            } else if function_char(&objects[base_idx]).is_some() {
                let mut start = base_idx;
                while start > 0 && function_char(&objects[start - 1]).is_some() {
                    start -= 1;
                }
                let drained: Vec<MtefObj> = objects.drain(start..=base_idx).collect();
                idx -= drained.len();
                drained
            } else {
                let base = objects.remove(base_idx);
                idx -= 1;
                vec![base]
            };

            if let MtefObj::Tmpl { subobjects, .. } = &mut objects[idx] {
                subobjects.insert(
                    0,
                    MtefObj::Line {
                        is_null: false,
                        objects: base_objs,
                    },
                );
            }
            idx += 1;
        } else {
            // No preceding candidate: mark tvSU_PRECEDES and consume the following sibling.
            let next_cand =
                ((idx + 1)..objects.len()).find(|&pos| is_suitable_prescript_base(&objects[pos]));
            if let MtefObj::Tmpl { variations, .. } = &mut objects[idx] {
                if !variations.contains(&"tvSU_PRECEDES") {
                    variations.push("tvSU_PRECEDES");
                }
            }
            if let Some(following_idx) = next_cand {
                let base = objects.remove(following_idx);
                if let MtefObj::Tmpl { subobjects, .. } = &mut objects[idx] {
                    subobjects.insert(
                        0,
                        MtefObj::Line {
                            is_null: false,
                            objects: vec![base],
                        },
                    );
                }
            }
            idx += 1;
        }
    }

    // Pass 2: tmSUP / tmSUB / tmSUBSUP with tvSU_PRECEDES that still lack a base slot.
    let mut idx = 0;
    while idx < objects.len() {
        let needs_precedes_base = match &objects[idx] {
            MtefObj::Tmpl {
                selector: "tmSUP" | "tmSUB" | "tmSUBSUP",
                variations,
                subobjects,
            } if variations.contains(&"tvSU_PRECEDES") => !matches!(
                subobjects.first(),
                Some(MtefObj::Line {
                    is_null: false,
                    objects: base_objs
                }) if !base_objs.is_empty()
            ),
            _ => false,
        };
        if !needs_precedes_base {
            idx += 1;
            continue;
        }

        let next_cand =
            ((idx + 1)..objects.len()).find(|&pos| is_suitable_prescript_base(&objects[pos]));
        if let Some(following_idx) = next_cand {
            let open_code = match &objects[following_idx] {
                MtefObj::Char { mt_code, .. } => open_close_pair(*mt_code),
                _ => None,
            };
            let base_objs: Vec<MtefObj> = if let Some(close_code) = open_code {
                let close_pos = (following_idx + 1..objects.len()).find(|&pos| {
                    matches!(&objects[pos], MtefObj::Char { mt_code, .. } if *mt_code == close_code)
                });
                if let Some(end) = close_pos {
                    objects.drain(following_idx..=end).collect()
                } else {
                    vec![objects.remove(following_idx)]
                }
            } else {
                vec![objects.remove(following_idx)]
            };
            if let MtefObj::Tmpl { subobjects, .. } = &mut objects[idx] {
                subobjects.insert(
                    0,
                    MtefObj::Line {
                        is_null: false,
                        objects: base_objs,
                    },
                );
            }
        } else if let MtefObj::Tmpl { subobjects, .. } = &mut objects[idx] {
            subobjects.insert(
                0,
                MtefObj::Line {
                    is_null: true,
                    objects: Vec::new(),
                },
            );
        }
        idx += 1;
    }
}
