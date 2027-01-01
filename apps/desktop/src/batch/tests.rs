use super::worker_loop::run_worker_lines;
use super::*;

/// Convert into a temporary sibling before committing, preserving inputs on failure.
fn convert_item(
    item: &BatchItem,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
) -> Result<crate::batch::ConvertDocumentResponse, StatusMessage> {
    match convert_item_with_cancel(
        item,
        target,
        font_pt,
        eqntide::SymbolNotation::Textbook,
        overwrite,
        timestamp,
        None,
    ) {
        BatchItemOutcome::Finished { result, .. } => result,
        BatchItemOutcome::Cancelled => Err(TextKey::BatchCancelled.into()),
    }
}

/// Convert a single standalone file path without folder-root grouping metadata.
fn convert_one(
    input: &Path,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
) -> Result<crate::batch::ConvertDocumentResponse, StatusMessage> {
    convert_item(
        &BatchItem::file(input.to_path_buf()),
        target,
        font_pt,
        overwrite,
        "",
    )
}
/// Spawn a background worker thread (or subprocess outside tests) to convert `items`.
fn run_items(
    items: Vec<(usize, BatchItem)>,
    target: String,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: String,
    stop: Arc<AtomicBool>,
    tx: Sender<Event>,
) {
    run_items_with_error_report_dir(
        items,
        target,
        font_pt,
        eqntide::SymbolNotation::Textbook,
        overwrite,
        timestamp,
        stop,
        tx,
        None,
    );
}

#[test]
fn unicode_output_is_distinct_and_keeps_directory() {
    let input = Path::new("folder_α/exercise_β.docx");
    assert_eq!(
        output_path(input, "omml"),
        Path::new("folder_α/exercise_β_omml.docx")
    );
}

#[test]
fn failed_conversion_never_replaces_original_or_leaves_temporary_files() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("exposé_α.docx");
    std::fs::write(&input, b"not a docx").unwrap();
    assert!(convert_one(&input, "omml", None, true).is_err());
    assert_eq!(std::fs::read(&input).unwrap(), b"not a docx");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn existing_suffix_output_is_not_overwritten() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.docx");
    let output = output_path(&input, "omml");
    std::fs::write(&output, b"keep").unwrap();
    assert!(convert_one(&input, "omml", None, false)
        .unwrap_err()
        .to_string()
        .contains("already exists"));
    assert_eq!(std::fs::read(output).unwrap(), b"keep");
}

#[test]
fn successful_batch_commit_preserves_input_then_can_replace_it() {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", opts).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>"#).unwrap();
    let original = zip.finish().unwrap().into_inner();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.docx");
    std::fs::write(&input, &original).unwrap();
    let result = convert_one(&input, "mathtype", None, false).unwrap();
    assert_eq!(result.converted, 1);
    assert_eq!(std::fs::read(&input).unwrap(), original);
    let result = convert_one(&input, "mathtype", None, true).unwrap();
    assert_eq!(result.converted, 1);
    assert_ne!(std::fs::read(&input).unwrap(), original);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 2);
}

#[test]
fn format_timestamp_produces_yyyymmdd_hhmmss() {
    // 2026-11-18 14:58:09 UTC = 1795013889 seconds since Unix epoch.
    let ts = UNIX_EPOCH + std::time::Duration::from_secs(1_795_013_889);
    assert_eq!(format_timestamp(ts), "20261118_145809");
}

#[test]
fn folder_batch_preserves_nested_hierarchy_in_sibling_timestamped_dir() {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", opts).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>"#).unwrap();
    let original = zip.finish().unwrap().into_inner();

    let temp_root = tempfile::tempdir().unwrap();
    let input_root = temp_root.path().join("docs");
    let nested = input_root.join("chapter1").join("section_a");
    std::fs::create_dir_all(&nested).unwrap();

    let root_doc = input_root.join("intro.docx");
    let nested_doc = nested.join("exercises.docx");
    std::fs::write(&root_doc, &original).unwrap();
    std::fs::write(&nested_doc, &original).unwrap();

    let items = [
        BatchItem::from_folder(root_doc.clone(), input_root.clone()),
        BatchItem::from_folder(nested_doc.clone(), input_root.clone()),
    ];
    assert_eq!(
        items[0].display_label(),
        Path::new("docs").join("intro.docx").display().to_string()
    );
    assert_eq!(
        items[1].display_label(),
        Path::new("docs")
            .join("chapter1")
            .join("section_a")
            .join("exercises.docx")
            .display()
            .to_string()
    );

    let ts = "20261118_145809";
    let expected_out_root = temp_root.path().join("docs_mathtype_20261118_145809");
    assert_eq!(
        folder_output_dir(&input_root, "mathtype", ts),
        expected_out_root
    );

    for item in &items {
        let res = convert_item(item, "mathtype", None, false, ts).unwrap();
        assert_eq!(res.converted, 1);
    }
    assert!(expected_out_root.join("intro.docx").is_file());
    assert!(expected_out_root
        .join("chapter1")
        .join("section_a")
        .join("exercises.docx")
        .is_file());
    assert_eq!(std::fs::read(&root_doc).unwrap(), original);
    assert_eq!(std::fs::read(&nested_doc).unwrap(), original);

    // Overwrite replaces original files in place without creating a sibling directory.
    let res_ow = convert_item(&items[1], "mathtype", None, true, ts).unwrap();
    assert_eq!(res_ow.output_path, nested_doc.to_string_lossy());
    assert_ne!(std::fs::read(&nested_doc).unwrap(), original);
}

#[test]
fn row_state_defaults_to_selected() {
    let mut row = BatchRowState::default();
    assert!(row.selected);
    row.selected = false;
    assert!(!row.selected);
}

#[test]
fn row_output_metadata_tracks_file_dir_and_optional_folder_root() {
    let root = PathBuf::from("/tmp/docs_a");
    let nested = root.join("ch1").join("lesson.docx");
    let folder_item = BatchItem::from_folder(nested.clone(), root.clone());
    let ts = "20261119_194500";

    let out_path = item_output_path(&folder_item, "omml", false, ts);
    let meta = BatchRowOutput::from_conversion(&folder_item, &out_path, "omml", false, ts);
    assert_eq!(
        meta.file_dir,
        PathBuf::from("/tmp/docs_a_omml_20261119_194500/ch1")
    );
    assert_eq!(
        meta.root_output_dir,
        Some(PathBuf::from("/tmp/docs_a_omml_20261119_194500"))
    );

    let overwrite_meta = BatchRowOutput::from_conversion(&folder_item, &nested, "omml", true, ts);
    assert_eq!(overwrite_meta.file_dir, root.join("ch1"));
    assert_eq!(overwrite_meta.root_output_dir, Some(root));

    let solo_input = PathBuf::from("/tmp/other/note.docx");
    let solo_item = BatchItem::file(solo_input.clone());
    let solo_out = item_output_path(&solo_item, "omml", false, ts);
    let solo_meta = BatchRowOutput::from_conversion(&solo_item, &solo_out, "omml", false, ts);
    assert_eq!(solo_meta.file_dir, PathBuf::from("/tmp/other"));
    assert_eq!(solo_meta.root_output_dir, None);
}

#[test]
fn build_tree_rows_groups_nested_folders_and_individual_files_with_collapse() {
    let root_a = PathBuf::from("/drive_a/docs_a");
    let root_b = PathBuf::from("/drive_b/docs_b");
    let items = vec![
        BatchItem::from_folder(root_a.join("ch1").join("l1.docx"), root_a.clone()),
        BatchItem::from_folder(root_a.join("intro.docx"), root_a.clone()),
        BatchItem::from_folder(root_b.join("b1.docx"), root_b.clone()),
        BatchItem::file(PathBuf::from("/tmp/solo.docx")),
    ];

    let expanded = build_tree_rows(&items, &HashSet::new());
    assert_eq!(
        expanded,
        vec![
            TreeRow::Group {
                key: "root:/drive_a/docs_a".into(),
                label: "docs_a".into(),
                hover_path: Some("/drive_a/docs_a".into()),
                depth: 0,
                collapsed: false,
                descendant_indices: vec![0, 1],
            },
            TreeRow::Group {
                key: "root:/drive_a/docs_a/ch1".into(),
                label: "ch1".into(),
                hover_path: Some(root_a.join("ch1").display().to_string()),
                depth: 1,
                collapsed: false,
                descendant_indices: vec![0],
            },
            TreeRow::File {
                item_index: 0,
                label: "l1.docx".into(),
                depth: 2,
            },
            TreeRow::File {
                item_index: 1,
                label: "intro.docx".into(),
                depth: 1,
            },
            TreeRow::Group {
                key: "root:/drive_b/docs_b".into(),
                label: "docs_b".into(),
                hover_path: Some("/drive_b/docs_b".into()),
                depth: 0,
                collapsed: false,
                descendant_indices: vec![2],
            },
            TreeRow::File {
                item_index: 2,
                label: "b1.docx".into(),
                depth: 1,
            },
            TreeRow::Group {
                key: "group:individual".into(),
                label: "Individual files".into(),
                hover_path: None,
                depth: 0,
                collapsed: false,
                descendant_indices: vec![3],
            },
            TreeRow::File {
                item_index: 3,
                label: "/tmp/solo.docx".into(),
                depth: 1,
            },
        ]
    );

    let mut collapsed = HashSet::new();
    collapsed.insert("root:/drive_a/docs_a/ch1".to_owned());
    collapsed.insert("group:individual".to_owned());
    let rows = build_tree_rows(&items, &collapsed);
    assert!(!rows.iter().any(|row| matches!(
        row,
        TreeRow::File {
            item_index: 0 | 3,
            ..
        }
    )));

    let guides = compute_tree_guides(&expanded);
    assert_eq!(guides.len(), 8);
    // docs_a/ch1 (idx 1, depth 1) has sibling intro.docx below -> not last
    assert!(!guides[1].is_last_sibling);
    // l1.docx (idx 2, depth 2) is last in ch1, and ancestor depth 1 (ch1) continues to intro.docx
    assert!(guides[2].is_last_sibling);
    assert_eq!(guides[2].ancestor_continues, vec![true]);
    // intro.docx (idx 3, depth 1) is last child of docs_a
    assert!(guides[3].is_last_sibling);
    // docs_b/b1.docx (idx 5, depth 1) is last child of docs_b
    assert!(guides[5].is_last_sibling);
}

#[test]
fn run_items_converts_multiple_files_concurrently_and_honors_stop() {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", opts).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>"#).unwrap();
    let original = zip.finish().unwrap().into_inner();

    let dir = tempfile::tempdir().unwrap();
    let mut items = Vec::new();
    for i in 0..6 {
        let doc_path = dir.path().join(format!("doc_{i}.docx"));
        std::fs::write(&doc_path, &original).unwrap();
        items.push((i, BatchItem::file(doc_path)));
    }

    // 1. Concurrent full run
    let (raw_tx, rx) = std::sync::mpsc::channel();
    let tx = crate::EventSender::new(raw_tx);
    let stop = Arc::new(AtomicBool::new(false));
    run_items(
        items.clone(),
        "mathtype".into(),
        None,
        false,
        String::new(),
        stop,
        tx,
    );

    let mut completed = Vec::new();
    let mut done_seen = false;
    for ev in rx {
        match ev {
            Event::Batch(idx, res) => {
                assert!(res.is_ok(), "item {idx} failed: {res:?}");
                completed.push(idx);
            }
            Event::BatchDone => {
                done_seen = true;
                break;
            }
            _ => {}
        }
    }
    assert!(done_seen);
    completed.sort_unstable();
    assert_eq!(completed, vec![0, 1, 2, 3, 4, 5]);
    for (_, item) in &items {
        assert!(output_path(&item.input, "mathtype").is_file());
    }

    // 2. Cooperative stop skips unstarted files and leaves no temp files
    let dir_stop = tempfile::tempdir().unwrap();
    let mut stop_items = Vec::new();
    for i in 0..4 {
        let doc_path = dir_stop.path().join(format!("stop_{i}.docx"));
        std::fs::write(&doc_path, &original).unwrap();
        stop_items.push((i, BatchItem::file(doc_path)));
    }
    let (raw_tx2, rx2) = std::sync::mpsc::channel();
    let tx2 = crate::EventSender::new(raw_tx2);
    let stop_flag = Arc::new(AtomicBool::new(true));
    run_items(
        stop_items.clone(),
        "mathtype".into(),
        None,
        false,
        String::new(),
        stop_flag,
        tx2,
    );
    let mut stopped_events = Vec::new();
    let mut done2 = false;
    for ev in rx2 {
        match ev {
            Event::Batch(idx, _) => stopped_events.push(idx),
            Event::BatchDone => {
                done2 = true;
                break;
            }
            _ => {}
        }
    }
    assert!(done2);
    assert!(stopped_events.is_empty());
    assert_eq!(std::fs::read_dir(dir_stop.path()).unwrap().count(), 4);

    // 3. Headless --batch-worker JSON stdio protocol
    let dir_worker = tempfile::tempdir().unwrap();
    let worker_doc = dir_worker.path().join("w0.docx");
    std::fs::write(&worker_doc, &original).unwrap();
    let req = WorkerRequest {
        items: vec![(7, BatchItem::file(worker_doc.clone()))],
        target: "mathtype".into(),
        font_pt: Some(12.0),
        symbol_notation: eqntide::SymbolNotation::Ams,
        overwrite: false,
        timestamp: String::new(),
    };
    let mut in_bytes = serde_json::to_vec(&req).unwrap();
    in_bytes.push(b'\n');
    let mut out_bytes = Vec::new();
    run_worker_lines(
        std::io::Cursor::new(in_bytes),
        &mut out_bytes,
        &AtomicBool::new(false),
    )
    .unwrap();
    let out_line = String::from_utf8(out_bytes).unwrap();
    let ev: WorkerEvent = serde_json::from_str(out_line.trim()).unwrap();
    match ev {
        WorkerEvent::Item {
            orig_idx, result, ..
        } => {
            assert_eq!(orig_idx, 7);
            assert_eq!(result.unwrap().converted, 1);
        }
    }
    assert!(output_path(&worker_doc, "mathtype").is_file());
}

fn make_test_docx() -> Vec<u8> {
    use std::io::{Cursor, Write as _};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
    zip.start_file("word/document.xml", opts).unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>"#).unwrap();
    zip.finish().unwrap().into_inner()
}

fn make_corrupt_ole_docx(bad_ole: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read as _, Write as _};
    let src = make_test_docx();
    let (mt_docx, _) = eqntide::convert_bytes_with(&src, &eqntide::Options::default()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(mt_docx)).unwrap();
    let mut out_buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out_buf);
        let opts = zip::write::SimpleFileOptions::default();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            let name = file.name().unwrap().into_owned();
            writer.start_file(&name, opts).unwrap();
            if name == "word/embeddings/oleObject1.bin" {
                writer.write_all(bad_ole).unwrap();
            } else if name == "word/media/equation1.emf" {
                writer.write_all(b"NO-MTEF-EMF").unwrap();
            } else {
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                writer.write_all(&bytes).unwrap();
            }
        }
        writer.finish().unwrap();
    }
    out_buf.into_inner()
}

fn list_report_bundles(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|ft| ft.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(eqntide::diagnostics::BUNDLE_PREFIX))
        })
        .collect();
    dirs.sort();
    dirs
}

#[test]
fn batch_error_report_exports_for_both_smart_targets() {
    let work_dir = tempfile::tempdir().unwrap();
    let report_root = tempfile::tempdir().unwrap();

    // 1. Clean mathtype batch run emits no BatchReportSaved and creates no bundle.
    let clean_doc = work_dir.path().join("clean.docx");
    std::fs::write(&clean_doc, make_test_docx()).unwrap();
    let (raw_tx, rx) = std::sync::mpsc::channel();
    run_items_with_error_report_dir(
        vec![(0, BatchItem::file(clean_doc))],
        "mathtype".into(),
        None,
        eqntide::SymbolNotation::Ams,
        false,
        String::new(),
        Arc::new(AtomicBool::new(false)),
        crate::EventSender::new(raw_tx),
        Some(report_root.path().to_path_buf()),
    );
    let mut saved_clean = None;
    for ev in rx {
        match ev {
            Event::BatchReportSaved(path) => saved_clean = Some(path),
            Event::BatchDone => break,
            _ => {}
        }
    }
    assert!(saved_clean.is_none());
    assert!(list_report_bundles(report_root.path()).is_empty());

    // 2. Failing multi-file OMML batch run consolidates both files into ONE convert-omml bundle.
    let doc_a = work_dir.path().join("exam_a.docx");
    let doc_b = work_dir.path().join("exam_b.docx");
    std::fs::write(&doc_a, make_corrupt_ole_docx(b"DESKTOP-OLE-A")).unwrap();
    std::fs::write(&doc_b, make_corrupt_ole_docx(b"DESKTOP-OLE-B")).unwrap();

    let (raw_tx2, rx2) = std::sync::mpsc::channel();
    run_items_with_error_report_dir(
        vec![
            (0, BatchItem::file(doc_a.clone())),
            (1, BatchItem::file(doc_b.clone())),
        ],
        "omml".into(),
        None,
        eqntide::SymbolNotation::Ams,
        false,
        String::new(),
        Arc::new(AtomicBool::new(false)),
        crate::EventSender::new(raw_tx2),
        Some(report_root.path().to_path_buf()),
    );
    let mut saved_bundle: Option<PathBuf> = None;
    for ev in rx2 {
        match ev {
            Event::BatchReportSaved(path) => saved_bundle = Some(path),
            Event::BatchDone => break,
            _ => {}
        }
    }
    let bundle_dir = saved_bundle.expect("failing OMML batch should emit BatchReportSaved");
    let bundles = list_report_bundles(report_root.path());
    assert_eq!(bundles, vec![bundle_dir.clone()]);
    let bundle_name = bundle_dir.file_name().unwrap().to_string_lossy();
    assert!(bundle_name.ends_with("_convert-omml"), "{bundle_name}");
    assert!(bundle_dir.join("payloads").join("oleObject1.bin").is_file());
    assert!(bundle_dir
        .join("payloads")
        .join("oleObject1_2.bin")
        .is_file());
    let markdown = std::fs::read_to_string(bundle_dir.join(format!("{bundle_name}.md"))).unwrap();
    assert!(markdown.contains("`exam_a.docx`"));
    assert!(markdown.contains("`exam_b.docx`"));
    assert!(!markdown.contains(&work_dir.path().to_string_lossy().to_string()));

    // 3. Headless --batch-worker returns structured diagnostics over stdio JSON.
    let worker_bad = work_dir.path().join("worker_bad.docx");
    std::fs::write(&worker_bad, make_corrupt_ole_docx(b"WORKER-OLE-BAD")).unwrap();
    let worker_req = WorkerRequest {
        items: vec![(3, BatchItem::file(worker_bad))],
        target: "omml".into(),
        font_pt: Some(12.0),
        symbol_notation: eqntide::SymbolNotation::Ams,
        overwrite: false,
        timestamp: String::new(),
    };
    let mut in_bytes = serde_json::to_vec(&worker_req).unwrap();
    in_bytes.push(b'\n');
    let mut out_bytes = Vec::new();
    run_worker_lines(
        std::io::Cursor::new(in_bytes),
        &mut out_bytes,
        &AtomicBool::new(false),
    )
    .unwrap();
    let worker_ev: WorkerEvent =
        serde_json::from_str(String::from_utf8(out_bytes).unwrap().trim()).unwrap();
    match worker_ev {
        WorkerEvent::Item {
            orig_idx,
            result,
            diagnostics,
        } => {
            assert_eq!(orig_idx, 3);
            assert_eq!(result.unwrap().errors, 1);
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(
                diagnostics[0].binary_payload,
                Some(("oleObject1.bin".to_owned(), b"WORKER-OLE-BAD".to_vec()))
            );
        }
    }

    // 4. Document failures export a bundle for each smart target.
    let failure_reports = tempfile::tempdir().unwrap();
    let broken_doc = work_dir.path().join("broken.docx");
    std::fs::write(&broken_doc, b"not a zip").unwrap();
    for (target, _) in TARGETS {
        let (raw_tx3, rx3) = std::sync::mpsc::channel();
        run_items_with_error_report_dir(
            vec![(0, BatchItem::file(broken_doc.clone()))],
            (*target).into(),
            None,
            eqntide::SymbolNotation::Ams,
            false,
            String::new(),
            Arc::new(AtomicBool::new(false)),
            crate::EventSender::new(raw_tx3),
            Some(failure_reports.path().to_path_buf()),
        );
        let mut failure_saved = None;
        for ev in rx3 {
            match ev {
                Event::BatchReportSaved(path) => failure_saved = Some(path),
                Event::BatchDone => break,
                _ => {}
            }
        }
        let bundle_dir = failure_saved.expect("failed batch should emit BatchReportSaved");
        let bundle_name = bundle_dir.file_name().unwrap().to_string_lossy();
        assert!(bundle_name.ends_with(&format!("_convert-{target}")));
        let markdown =
            std::fs::read_to_string(bundle_dir.join(format!("{bundle_name}.md"))).unwrap();
        assert!(markdown.contains("`broken.docx`"));
    }
    assert_eq!(list_report_bundles(failure_reports.path()).len(), 2);
}

#[test]
fn worker_request_symbol_notation_defaults_and_round_trips() {
    let legacy_json = serde_json::json!({
        "items": [],
        "target": "omml",
        "font_pt": 12.0,
        "overwrite": false,
        "timestamp": ""
    });
    let decoded_legacy: WorkerRequest = serde_json::from_value(legacy_json).unwrap();
    assert_eq!(
        decoded_legacy.symbol_notation,
        eqntide::SymbolNotation::Textbook
    );

    let req = WorkerRequest {
        items: vec![],
        target: "mathtype".into(),
        font_pt: Some(12.0),
        symbol_notation: eqntide::SymbolNotation::Textbook,
        overwrite: false,
        timestamp: String::new(),
    };
    let encoded = serde_json::to_value(&req).unwrap();
    assert_eq!(encoded["symbol_notation"], "textbook");
    let decoded: WorkerRequest = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded.symbol_notation, eqntide::SymbolNotation::Textbook);
}

#[test]
fn batch_conversion_renders_textbook_mathtype_preview_and_keeps_canonical_omml_mtef() {
    use std::io::{Cursor, Read as _, Write as _};

    fn make_geometry_docx(equation: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(
            concat!(
                r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
                r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p>"#,
                "<m:oMath><m:r><m:t>EQUATION</m:t></m:r></m:oMath>",
                r#"</w:p></w:body></w:document>"#,
            )
            .replace("EQUATION", equation)
            .as_bytes(),
        )
        .unwrap();
        zip.finish().unwrap().into_inner()
    }

    let work_dir = tempfile::tempdir().unwrap();
    for (case, equation, expected_latex, switches) in [
        (
            "geometry",
            "A\u{223D}B\u{2225}C",
            r"A \backsim B \parallel C",
            true,
        ),
        ("sim", "A\u{223C}B", r"A \sim B", false),
    ] {
        let src_bytes = make_geometry_docx(equation);

        // 1. To Modern MathType via worker protocol under both notations.
        let mut emf_previews = Vec::new();
        let mut last_mt_bytes = Vec::new();
        for (label, notation) in [
            ("intl", eqntide::SymbolNotation::Ams),
            ("vn", eqntide::SymbolNotation::Textbook),
        ] {
            let mt_input = work_dir.path().join(format!("{case}_mt_{label}.docx"));
            std::fs::write(&mt_input, &src_bytes).unwrap();
            let mt_req = WorkerRequest {
                items: vec![(0, BatchItem::file(mt_input.clone()))],
                target: "mathtype".into(),
                font_pt: Some(12.0),
                symbol_notation: notation,
                overwrite: false,
                timestamp: String::new(),
            };
            let mut request_json = serde_json::to_value(&mt_req).unwrap();
            if notation == eqntide::SymbolNotation::Textbook {
                request_json
                    .as_object_mut()
                    .unwrap()
                    .remove("symbol_notation");
            }
            let mut in_bytes = serde_json::to_vec(&request_json).unwrap();
            in_bytes.push(b'\n');
            let mut out_bytes = Vec::new();
            run_worker_lines(
                Cursor::new(in_bytes),
                &mut out_bytes,
                &AtomicBool::new(false),
            )
            .unwrap();
            let mt_out_path = output_path(&mt_input, "mathtype");
            let mt_bytes = std::fs::read(&mt_out_path).unwrap();
            let mut archive = zip::ZipArchive::new(Cursor::new(&mt_bytes)).unwrap();
            let mut ole_bytes = Vec::new();
            archive
                .by_name("word/embeddings/oleObject1.bin")
                .unwrap()
                .read_to_end(&mut ole_bytes)
                .unwrap();
            assert_eq!(
                ole_bytes.windows(9).any(|win| win == b"Yu Gothic"),
                switches && (notation == eqntide::SymbolNotation::Textbook)
            );
            assert_eq!(
                ole_bytes.windows(9).any(|win| win == b"MS Gothic"),
                switches && (notation == eqntide::SymbolNotation::Textbook)
            );
            assert_eq!(
                ole_bytes.windows(13).any(|win| win == b"Malgun Gothic"),
                switches && !(notation == eqntide::SymbolNotation::Textbook)
            );
            assert_eq!(
                ole_bytes.windows(15).any(|win| win == b"WinAllCodePages"),
                switches
            );
            let decoded = eqntide::ole_to_mathml(&ole_bytes).unwrap();
            let decoded_xml = decoded.to_xml();
            assert!(
                if switches {
                    decoded_xml.contains('\u{223D}') && decoded_xml.contains('\u{2225}')
                } else {
                    decoded_xml.contains('\u{223C}') && !decoded_xml.contains('\u{223D}')
                },
                "expected canonical symbols in MathType OLE ({label}): {decoded_xml}"
            );
            assert!(
                !decoded_xml.contains('\u{2AFD}'),
                "unexpected textbook symbols in MathType OLE ({label}): {decoded_xml}"
            );
            assert_eq!(decoded.to_latex(), expected_latex);

            let mut emf_bytes = Vec::new();
            for idx in 0..archive.len() {
                let mut entry = archive.by_index(idx).unwrap();
                if entry.name().unwrap().ends_with(".emf") {
                    entry.read_to_end(&mut emf_bytes).unwrap();
                    break;
                }
            }
            assert!(!emf_bytes.is_empty(), "expected EMF preview ({label})");
            emf_previews.push(emf_bytes);
            last_mt_bytes = mt_bytes;
        }
        if switches {
            assert_ne!(emf_previews[0], emf_previews[1]);
        } else {
            assert_eq!(emf_previews[0], emf_previews[1]);
        }
        assert_eq!(
            eqntide::extract_mtef_from_emf(&emf_previews[0]).unwrap()
                == eqntide::extract_mtef_from_emf(&emf_previews[1]).unwrap(),
            !switches
        );

        // To OMML stays canonical under both notations.
        let mut omml_documents = Vec::new();
        for (label, notation) in [
            ("intl", eqntide::SymbolNotation::Ams),
            ("vn", eqntide::SymbolNotation::Textbook),
        ] {
            let omml_input = work_dir.path().join(format!("{case}_omml_{label}.docx"));
            std::fs::write(&omml_input, &last_mt_bytes).unwrap();
            let omml_req = WorkerRequest {
                items: vec![(1, BatchItem::file(omml_input.clone()))],
                target: "omml".into(),
                font_pt: Some(12.0),
                symbol_notation: notation,
                overwrite: false,
                timestamp: String::new(),
            };
            let mut omml_in = serde_json::to_vec(&omml_req).unwrap();
            omml_in.push(b'\n');
            let mut omml_out = Vec::new();
            run_worker_lines(Cursor::new(omml_in), &mut omml_out, &AtomicBool::new(false)).unwrap();
            let omml_out_path = output_path(&omml_input, "omml");
            let omml_bytes = std::fs::read(&omml_out_path).unwrap();
            let mut omml_archive = zip::ZipArchive::new(Cursor::new(&omml_bytes)).unwrap();
            let mut doc_xml = String::new();
            omml_archive
                .by_name("word/document.xml")
                .unwrap()
                .read_to_string(&mut doc_xml)
                .unwrap();
            assert!(
                if switches {
                    doc_xml.contains('\u{223D}') && doc_xml.contains('\u{2225}')
                } else {
                    doc_xml.contains('\u{223C}') && !doc_xml.contains('\u{223D}')
                },
                "expected canonical symbols in OMML document.xml: {doc_xml}"
            );
            assert!(
                !doc_xml.contains('\u{2AFD}'),
                "unexpected textbook symbols in OMML document.xml: {doc_xml}"
            );
            omml_documents.push(doc_xml);
        }
        assert_eq!(omml_documents[0], omml_documents[1]);
    }
}

#[test]
fn desktop_batch_mathtype_embeds_verified_ascii_source_and_omits_non_ascii_comment() {
    use std::io::{Cursor, Read as _, Write as _};

    let work_dir = tempfile::tempdir().unwrap();
    let input_docx = work_dir.path().join("batch_input.docx");
    let omml_ascii = eqntide::mathml_to_omml_xml(
        &eqntide::latex::parse_latex_to_mathml(r"\frac{x+1}{2}").unwrap(),
    )
    .unwrap();
    let omml_vi = eqntide::mathml_to_omml_xml(
        &eqntide::latex::parse_latex_to_mathml(r"\text{Bước 1}").unwrap(),
    )
    .unwrap();
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>
    <w:p>{omml_ascii}{omml_vi}</w:p>
  </w:body>
</w:document>"#
    );
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="xml" ContentType="application/xml"/>
</Types>"#;
    {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&input_docx).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(ct_xml.as_bytes()).unwrap();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(doc_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    let req = WorkerRequest {
        items: vec![(1, BatchItem::file(input_docx.clone()))],
        target: "mathtype".into(),
        font_pt: Some(12.0),
        symbol_notation: eqntide::SymbolNotation::Textbook,
        overwrite: false,
        timestamp: String::new(),
    };
    let mut stdin_bytes = serde_json::to_vec(&req).unwrap();
    stdin_bytes.push(b'\n');
    let mut stdout_bytes = Vec::new();
    run_worker_lines(
        Cursor::new(stdin_bytes),
        &mut stdout_bytes,
        &AtomicBool::new(false),
    )
    .unwrap();

    let out_path = output_path(&input_docx, "mathtype");
    let out_bytes = std::fs::read(&out_path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(out_bytes)).unwrap();
    let mut decoded_sources = Vec::new();
    for index in 1..=2 {
        let mut ole = Vec::new();
        archive
            .by_name(&format!("word/embeddings/oleObject{index}.bin"))
            .unwrap()
            .read_to_end(&mut ole)
            .unwrap();
        let mut emf = Vec::new();
        archive
            .by_name(&format!("word/media/equation{index}.emf"))
            .unwrap()
            .read_to_end(&mut emf)
            .unwrap();

        let ole_mtef = eqntide::extract_mtef_from_ole(&ole).unwrap();
        let emf_mtef = eqntide::extract_mtef_from_emf(&emf).unwrap();
        assert_eq!(ole_mtef, emf_mtef, "equation #{index}");

        let ole_decoded = eqntide::try_ole_to_decoded(&ole).unwrap().unwrap();
        let emf_decoded = eqntide::try_mtef_to_decoded(&emf_mtef).unwrap().unwrap();
        assert_eq!(ole_decoded, emf_decoded);
        if index == 2 {
            assert_eq!(ole_decoded.math.to_latex(), r"\text{Bước 1}");
        }
        decoded_sources.push(ole_decoded.verified_source);
    }
    assert_eq!(
        decoded_sources[0].as_deref(),
        Some(
            eqntide::latex::parse_latex_to_mathml(r"\frac{x+1}{2}")
                .unwrap()
                .to_latex()
                .as_str()
        )
    );
    assert_eq!(decoded_sources[1], None);
}

#[test]
fn physics_worksheet_batch_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut path = dir.path().join("Vật lý.docx");
    std::fs::write(&path, eqntide::docx::test_support::physics_worksheet()).unwrap();
    for (target, found, skipped) in [("mathtype", 4, 1), ("omml", 3, 0)] {
        let result = convert_one(&path, target, None, false).unwrap();
        assert_eq!(
            (
                result.found,
                result.converted,
                result.skipped,
                result.errors
            ),
            (found, 3, skipped, 0)
        );
        path = output_path(&path, target);
        eqntide::docx::test_support::assert_physics_worksheet(
            &std::fs::read(&path).unwrap(),
            target,
        );
    }
}
