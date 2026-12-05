//! Rewrite conversion stages.

use super::*;

// ── Parallel Preparation & XML Tree Rewriting ────────────────────────────────

#[allow(clippy::too_many_arguments)]
/// Internal conversion stage helper.
pub(super) fn rewrite_part_parallel(
    doc_root: &mut Element,
    package: &mut Package,
    xml_path: &str,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
    styles: &DocumentFontStyles,
    summary: &mut ConversionSummary,
    diagnostics: &mut Vec<EquationDiagnostic>,
    converted_rids: &mut HashSet<String>,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let mut items = Vec::new();
    collect_to_omml_items(doc_root, &mut Vec::new(), &mut items);
    for work in &mut items {
        work.context_font_pt = styles.resolve(doc_root, &work.path);
    }
    if items.is_empty() {
        return Ok(());
    }

    // Paths are in original document order. Only multi-object runs can
    // insert siblings, shifting later paths through that same parent.
    let mut extra_children: HashMap<Vec<usize>, usize> = HashMap::new();

    for chunk in items.chunks(TO_OMML_CHUNK_SIZE) {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }

        let paths: Vec<Vec<usize>> = chunk
            .iter()
            .map(|item| {
                item.path
                    .iter()
                    .enumerate()
                    .map(|(depth, index)| {
                        index
                            + extra_children
                                .get(&item.path[..depth])
                                .copied()
                                .unwrap_or(0)
                    })
                    .collect()
            })
            .collect();
        let chunk_refs = chunk
            .iter()
            .zip(&paths)
            .map(|(item, path)| {
                let element = element_at(doc_root, path)
                    .ok_or_else(|| Error::Xml("missing equation at its recorded path".into()))?;
                Ok((item, element))
            })
            .collect::<Result<Vec<_>>>()?;

        let part_paths = collect_chunk_part_paths(&chunk_refs, rel_map);
        let chunk_cache = package.load_transient_batch(part_paths)?;

        let prepared: Vec<Result<ToOmmlPrepared>> = {
            let lookup = PartLookup {
                pkg: package,
                cache: &chunk_cache,
            };
            if chunk_refs.len() <= 1 {
                chunk_refs
                    .iter()
                    .map(|(work, element)| {
                        prepare_to_omml_item(work, element, &lookup, rel_map, options, cancel)
                    })
                    .collect()
            } else {
                chunk_refs
                    .par_iter()
                    .map(|(work, element)| {
                        prepare_to_omml_item(work, element, &lookup, rel_map, options, cancel)
                    })
                    .collect()
            }
        };

        drop(chunk_cache);

        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }

        let mut splices = Vec::new();
        for ((item, path), result) in chunk.iter().zip(paths).zip(prepared) {
            let prepared_item = result?;
            match prepared_item {
                ToOmmlPrepared::NoOp => {}
                ToOmmlPrepared::AlternateContent {
                    ole_rid,
                    img_rids,
                    outcome,
                    fallback_omml,
                    failure_detail,
                } => {
                    summary.found += 1;
                    let eq_num = summary.found;
                    match outcome {
                        Ok(OmmlConvertOutcome::Converted(omml)) => {
                            if let Some(rid) = ole_rid {
                                converted_rids.insert(rid);
                            }
                            converted_rids.extend(img_rids);
                            summary.converted += 1;
                            log::info!("Equation {eq_num}: converted AlternateContent → m:oMath");
                            splices.push((path, vec![omml]));
                        }
                        Ok(OmmlConvertOutcome::Skipped(reason)) => {
                            summary.skipped += 1;
                            log::warn!(
                                "Equation {eq_num}: {reason} is not supported in OMML, skipping"
                            );
                        }
                        Err(_) => {
                            if let Some(omml) = fallback_omml {
                                if let Some(rid) = ole_rid {
                                    converted_rids.insert(rid);
                                }
                                converted_rids.extend(img_rids);
                                summary.converted += 1;
                                log::info!(
                                    "Equation {eq_num}: converted AlternateContent → m:oMath"
                                );
                                splices.push((path, vec![omml]));
                            } else {
                                summary.errors += 1;
                                log::error!(
                                    "Equation {eq_num}: failed to convert AlternateContent MathType object"
                                );
                                if let Some(detail) = failure_detail {
                                    push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                                }
                            }
                        }
                    }
                }
                ToOmmlPrepared::OleRun(entries) => {
                    let mut replacements = Vec::with_capacity(entries.len());
                    let mut any_changed = false;
                    for entry in entries {
                        match entry {
                            OleRunEntryOutcome::Keep(kept) => replacements.push(kept),
                            OleRunEntryOutcome::Converted {
                                rid,
                                img_rids,
                                omml,
                            } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                converted_rids.insert(rid.clone());
                                converted_rids.extend(img_rids);
                                summary.converted += 1;
                                any_changed = true;
                                log::info!("Equation {eq_num}: converted OLE ({rid}) → m:oMath");
                                replacements.push(omml);
                            }
                            OleRunEntryOutcome::Skipped { rid, reason, kept } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                summary.skipped += 1;
                                log::warn!(
                                    "Equation {eq_num}: {reason} is not supported in OMML (OLE {rid}), skipping"
                                );
                                replacements.push(kept);
                            }
                            OleRunEntryOutcome::Failed { detail, kept } => {
                                summary.found += 1;
                                let eq_num = summary.found;
                                summary.errors += 1;
                                log::error!("Equation {eq_num}: {}", detail.error);
                                push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                                replacements.push(kept);
                            }
                        }
                    }
                    if any_changed {
                        if replacements.len() > 1 {
                            let parent = &item.path[..item.path.len() - 1];
                            *extra_children.entry(parent.to_vec()).or_default() +=
                                replacements.len() - 1;
                        }
                        splices.push((path, replacements));
                    }
                }
                ToOmmlPrepared::MetafileRun {
                    rid,
                    kind_str,
                    outcome,
                } => {
                    summary.found += 1;
                    let eq_num = summary.found;
                    match outcome {
                        Ok(OmmlConvertOutcome::Converted(omml)) => {
                            converted_rids.insert(rid.clone());
                            summary.converted += 1;
                            log::info!("Equation {eq_num}: converted {kind_str} ({rid}) → m:oMath");
                            splices.push((path, vec![omml]));
                        }
                        Ok(OmmlConvertOutcome::Skipped(reason)) => {
                            summary.skipped += 1;
                            log::warn!(
                                "Equation {eq_num}: {reason} is not supported in OMML ({kind_str} {rid}), skipping"
                            );
                        }
                        Err(detail) => {
                            summary.errors += 1;
                            log::error!("Equation {eq_num}: {}", detail.error);
                            push_failure_diagnostic(diagnostics, eq_num, xml_path, *detail);
                        }
                    }
                }
            }
        }
        // Current paths include shifts from earlier chunks only.
        for (path, replacements) in splices.into_iter().rev() {
            splice_at_path(doc_root, &path, replacements);
        }
    }

    Ok(())
}
