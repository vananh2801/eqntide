//! Prepare conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn collect_to_omml_items(
    element: &Element,
    path: &mut Vec<usize>,
    out: &mut Vec<ToOmmlWorkRef>,
) {
    for (index, child) in element.children.iter().enumerate() {
        let Node::Element(child_el) = child else {
            continue;
        };
        path.push(index);
        if (child_el.is(NS_MC, "AlternateContent") || child_el.local == "AlternateContent")
            && !find_mathtype_ole_in_subtree(child_el).is_empty()
        {
            out.push(ToOmmlWorkRef {
                path: path.clone(),
                context_font_pt: 12.0,
                kind: ToOmmlWorkKind::AlternateContent,
            });
            path.pop();
            continue;
        }
        if child_el.is(NS_W, "r") {
            if !find_mathtype_ole_in_subtree(child_el).is_empty() {
                out.push(ToOmmlWorkRef {
                    path: path.clone(),
                    context_font_pt: 12.0,
                    kind: ToOmmlWorkKind::OleRun,
                });
                path.pop();
                continue;
            }
            if !collect_imagedata_rids(child_el).is_empty() {
                out.push(ToOmmlWorkRef {
                    path: path.clone(),
                    context_font_pt: 12.0,
                    kind: ToOmmlWorkKind::MetafileRun,
                });
                path.pop();
                continue;
            }
        }
        collect_to_omml_items(child_el, path, out);
        path.pop();
    }
}

/// Internal conversion stage helper.
pub(super) fn collect_chunk_part_paths<'a>(
    items: &[(&ToOmmlWorkRef, &Element)],
    rel_map: &'a HashMap<String, String>,
) -> Vec<&'a str> {
    let mut paths = Vec::new();
    for (work, element) in items {
        match work.kind {
            ToOmmlWorkKind::AlternateContent | ToOmmlWorkKind::OleRun => {
                for ole in find_mathtype_ole_in_subtree(element) {
                    if let Some(rid) = get_r_attr(ole, "id") {
                        if let Some(part_path) = rel_map.get(rid) {
                            paths.push(part_path.as_str());
                        }
                    }
                }
                for rid in collect_imagedata_rids(element) {
                    if let Some(part_path) = rel_map.get(&rid) {
                        paths.push(part_path.as_str());
                    }
                }
            }
            ToOmmlWorkKind::MetafileRun => {
                for rid in collect_imagedata_rids(element) {
                    if let Some(part_path) = rel_map.get(&rid) {
                        let lower = part_path.to_ascii_lowercase();
                        if lower.ends_with(".wmf") || lower.ends_with(".emf") {
                            paths.push(part_path.as_str());
                        }
                    }
                }
            }
        }
    }
    paths
}

/// Internal conversion stage helper.
pub(super) fn prepare_to_omml_item(
    work: &ToOmmlWorkRef,
    element: &Element,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
    cancel: Option<&AtomicBool>,
) -> Result<ToOmmlPrepared> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(Error::Cancelled);
    }

    let effective_font_pt = options.font_pt.unwrap_or(work.context_font_pt);
    let sized_options = ToOmmlOptions {
        font_pt: Some(effective_font_pt),
        ..options.clone()
    };
    let original_options = options;
    let options = &sized_options;
    match work.kind {
        ToOmmlWorkKind::AlternateContent => {
            let ole_nodes = find_mathtype_ole_in_subtree(element);
            let ole_rid = ole_nodes[0]
                .attr(Some(NS_R), "id")
                .or_else(|| ole_nodes[0].attr(None, "id"))
                .map(str::to_owned);
            let img_rids = collect_imagedata_rids(element);
            let outcome = match ole_rid.as_deref() {
                Some(rid) => {
                    convert_ole_rid_to_omml_checked(rid, &img_rids, lookup, rel_map, options)
                }
                None => Err(Error::InvalidOle("OLEObject missing r:id".into())),
            };
            let fallback_omml = if outcome.is_err() {
                element
                    .find(NS_MC, "Fallback")
                    .and_then(|fallback| fallback.find(NS_M, "oMath"))
                    .cloned()
                    .map(|mut omml| {
                        if let Some(ref font) = options.math_font {
                            apply_math_font(&mut omml, font);
                        }
                        if original_options.font_pt.is_some()
                            || !omml
                                .iter()
                                .into_iter()
                                .any(|element| element.is(NS_W, "sz"))
                        {
                            apply_math_font_size(&mut omml, effective_font_pt);
                        }
                        omml
                    })
            } else {
                None
            };
            let failure_detail = match (&outcome, &fallback_omml) {
                (Err(err), None) => Some(Box::new(build_ole_failure_detail(
                    ole_rid.as_deref(),
                    &img_rids,
                    lookup,
                    rel_map,
                    element,
                    Error::InvalidOle(err.to_string()),
                    stage_for_ole_error(err),
                ))),
                _ => None,
            };
            Ok(ToOmmlPrepared::AlternateContent {
                ole_rid,
                img_rids,
                outcome,
                fallback_omml,
                failure_detail,
            })
        }
        ToOmmlWorkKind::OleRun => {
            let run_el = element;
            let obj_children: Vec<&Element> = run_el
                .elements()
                .filter(|child| child.is(NS_W, "object") || child.local == "object")
                .collect();

            if obj_children.len() > 1 {
                let run_props = run_el.find(NS_W, "rPr").cloned();
                let mut entries = Vec::with_capacity(obj_children.len());
                for obj in obj_children {
                    let oles = find_mathtype_ole_in_subtree(obj);
                    let make_kept = || {
                        let mut kept_run = Element::new(Some(NS_W), Some("w"), "r");
                        if let Some(ref props) = run_props {
                            kept_run.push(props.clone());
                        }
                        kept_run.push(obj.clone());
                        kept_run
                    };
                    if oles.is_empty() {
                        entries.push(OleRunEntryOutcome::Keep(make_kept()));
                        continue;
                    }
                    let ole_rid = get_r_attr(oles[0], "id");
                    let img_rids = collect_imagedata_rids(obj);
                    match ole_rid
                        .ok_or_else(|| Error::InvalidOle("OLEObject missing r:id".into()))
                        .and_then(|rid| {
                            let outcome = convert_ole_rid_to_omml_checked(
                                rid, &img_rids, lookup, rel_map, options,
                            )?;
                            Ok((rid, outcome))
                        }) {
                        Ok((rid, OmmlConvertOutcome::Converted(omml))) => {
                            entries.push(OleRunEntryOutcome::Converted {
                                rid: rid.to_owned(),
                                img_rids,
                                omml,
                            });
                        }
                        Ok((rid, OmmlConvertOutcome::Skipped(reason))) => {
                            entries.push(OleRunEntryOutcome::Skipped {
                                rid: rid.to_owned(),
                                reason,
                                kept: make_kept(),
                            });
                        }
                        Err(err) => {
                            let stage = stage_for_ole_error(&err);
                            let detail = Box::new(build_ole_failure_detail(
                                ole_rid, &img_rids, lookup, rel_map, obj, err, stage,
                            ));
                            entries.push(OleRunEntryOutcome::Failed {
                                detail,
                                kept: make_kept(),
                            });
                        }
                    }
                }
                Ok(ToOmmlPrepared::OleRun(entries))
            } else {
                let oles = find_mathtype_ole_in_subtree(run_el);
                let ole_rid = oles.first().and_then(|ole| get_r_attr(ole, "id"));
                let img_rids = collect_imagedata_rids(run_el);
                let entry = match ole_rid
                    .ok_or_else(|| Error::InvalidOle("OLEObject missing r:id".into()))
                    .and_then(|rid| {
                        let outcome = convert_ole_rid_to_omml_checked(
                            rid, &img_rids, lookup, rel_map, options,
                        )?;
                        Ok((rid, outcome))
                    }) {
                    Ok((rid, OmmlConvertOutcome::Converted(omml))) => {
                        OleRunEntryOutcome::Converted {
                            rid: rid.to_owned(),
                            img_rids,
                            omml,
                        }
                    }
                    Ok((rid, OmmlConvertOutcome::Skipped(reason))) => OleRunEntryOutcome::Skipped {
                        rid: rid.to_owned(),
                        reason,
                        kept: run_el.clone(),
                    },
                    Err(err) => {
                        let stage = stage_for_ole_error(&err);
                        let detail = Box::new(build_ole_failure_detail(
                            ole_rid, &img_rids, lookup, rel_map, run_el, err, stage,
                        ));
                        OleRunEntryOutcome::Failed {
                            detail,
                            kept: run_el.clone(),
                        }
                    }
                };
                Ok(ToOmmlPrepared::OleRun(vec![entry]))
            }
        }
        ToOmmlWorkKind::MetafileRun => {
            let img_rids = collect_imagedata_rids(element);
            for rid in img_rids {
                let Some(target_path) = rel_map.get(&rid) else {
                    continue;
                };
                let lower = target_path.to_ascii_lowercase();
                let is_wmf = lower.ends_with(".wmf");
                let is_emf = lower.ends_with(".emf");
                if !is_wmf && !is_emf {
                    continue;
                }
                let Some(img_bytes) = lookup.get(target_path) else {
                    continue;
                };
                let Some(mtef_bytes) = mtef_from_metafile(target_path, img_bytes) else {
                    continue;
                };
                let kind_str = if is_wmf { "WMF" } else { "EMF" };
                let outcome = match mtef_to_mathml(&mtef_bytes) {
                    Some(mathml) => {
                        convert_mathml_to_omml_checked(&mathml, options).map_err(|err| {
                            Box::new(build_metafile_failure_detail(
                                "omml_encode",
                                target_path,
                                img_bytes,
                                err,
                            ))
                        })
                    }
                    None => Err(Box::new(build_metafile_failure_detail(
                        "metafile_decode",
                        target_path,
                        img_bytes,
                        Error::InvalidMtef(format!(
                            "failed to decode {kind_str} MTEF in {target_path}"
                        )),
                    ))),
                };
                return Ok(ToOmmlPrepared::MetafileRun {
                    rid,
                    kind_str,
                    outcome,
                });
            }
            Ok(ToOmmlPrepared::NoOp)
        }
    }
}
