//! Batch DOCX conversion orchestration, folder-tree presentation, and worker subprocess I/O.
//!
//! Supported conversion modes live in [`TARGETS`]. Conversions stage into a
//! sibling temporary file before atomic commit so interrupted or failed runs
//! never corrupt inputs or leave stray artifacts. When invoked outside unit
//! tests, [`run_items`] spawns `eqntide-desktop --batch-worker` and exchanges
//! newline-delimited JSON messages with [`run_worker_stdio`] so the OS reclaims
//! memory when the batch completes.

use crate::{Event, EventSender as Sender};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    io::{BufRead, BufReader, Write},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// Supported batch conversion targets as `(id, display_label)` pairs.
pub const TARGETS: &[(&str, &str)] = &[("omml", "To OMML"), ("mathtype", "To Modern MathType")];

/// Presentation mode used to list and select queued batch documents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatchSelectionMode {
    /// Flat list of all queued files.
    FlatList,
    /// Hierarchical tree grouped by source folder root.
    #[default]
    FolderTree,
}

/// A queued batch document along with its optional source folder root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchItem {
    /// Path to the source `.docx` file.
    pub input: PathBuf,
    /// Ancestor folder selected by the user when adding a directory, if any.
    pub source_root: Option<PathBuf>,
}

impl BatchItem {
    /// Create a standalone batch item without a parent folder root.
    pub fn file(input: PathBuf) -> Self {
        Self {
            input,
            source_root: None,
        }
    }

    /// Create a batch item belonging to a selected source folder `root`.
    pub fn from_folder(input: PathBuf, root: PathBuf) -> Self {
        Self {
            input,
            source_root: Some(root),
        }
    }

    /// Format the item path relative to its folder root when available.
    pub fn display_label(&self) -> String {
        if let Some(root) = &self.source_root {
            if let Ok(rel) = self.input.strip_prefix(root) {
                if let Some(root_name) = root.file_name() {
                    return Path::new(root_name).join(rel).display().to_string();
                }
                return rel.display().to_string();
            }
        }
        self.input.display().to_string()
    }
}

/// Output directory metadata recorded after converting a batch item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRowOutput {
    /// Immediate parent directory of the written output file.
    pub file_dir: PathBuf,
    /// Top-level timestamped output folder when the item came from a directory.
    pub root_output_dir: Option<PathBuf>,
}

impl BatchRowOutput {
    /// Compute output directory metadata from a completed conversion path.
    pub fn from_conversion(
        item: &BatchItem,
        output_path: &Path,
        target: &str,
        overwrite: bool,
        timestamp: &str,
    ) -> Self {
        let file_dir = output_path
            .parent()
            .filter(|parent_path| !parent_path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let root_output_dir = item.source_root.as_deref().map(|root| {
            if overwrite {
                root.to_path_buf()
            } else {
                folder_output_dir(root, target, timestamp)
            }
        });
        Self {
            file_dir,
            root_output_dir,
        }
    }
}

/// Per-item selection and latest conversion output state across both UI views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRowState {
    /// Selection checkbox state in flat-list mode.
    pub flat_selected: bool,
    /// Selection checkbox state in folder-tree mode.
    pub tree_selected: bool,
    /// Directory metadata populated once the item converts successfully.
    pub last_output: Option<BatchRowOutput>,
}

impl Default for BatchRowState {
    fn default() -> Self {
        Self {
            flat_selected: true,
            tree_selected: true,
            last_output: None,
        }
    }
}

impl BatchRowState {
    /// Return whether this row is selected in the active presentation `mode`.
    pub fn is_selected(&self, mode: BatchSelectionMode) -> bool {
        match mode {
            BatchSelectionMode::FlatList => self.flat_selected,
            BatchSelectionMode::FolderTree => self.tree_selected,
        }
    }

    /// Update the selection state for the given presentation `mode`.
    pub fn set_selected(&mut self, mode: BatchSelectionMode, selected: bool) {
        match mode {
            BatchSelectionMode::FlatList => self.flat_selected = selected,
            BatchSelectionMode::FolderTree => self.tree_selected = selected,
        }
    }
}

/// Flattened visible row produced for the folder-tree view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeRow {
    /// Collapsible directory or individual-files group header.
    Group {
        key: String,
        label: String,
        hover_path: Option<String>,
        depth: usize,
        collapsed: bool,
        descendant_indices: Vec<usize>,
    },
    /// Leaf document row referencing an index in the batch item list.
    File {
        item_index: usize,
        label: String,
        depth: usize,
    },
}

impl TreeRow {
    /// Return the indentation depth of this tree row.
    pub fn depth(&self) -> usize {
        match self {
            Self::Group { depth, .. } | Self::File { depth, .. } => *depth,
        }
    }
}

/// Box-drawing connector metadata for a single visible [`TreeRow`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeGuide {
    /// For each ancestor column `0..depth.saturating_sub(1)`, whether a vertical trunk continues past this row.
    pub ancestor_continues: Vec<bool>,
    /// Whether this row (`depth > 0`) is the last sibling under its parent.
    pub is_last_sibling: bool,
}

/// Compute per-row tree connector topology (`|-`, `└-`, and continuing ancestor trunks).
pub fn compute_tree_guides(rows: &[TreeRow]) -> Vec<TreeGuide> {
    let mut guides = vec![TreeGuide::default(); rows.len()];
    let mut active_depths: HashSet<usize> = HashSet::new();

    for (idx, row) in rows.iter().enumerate().rev() {
        let depth = row.depth();
        active_depths.retain(|&active_depth| active_depth <= depth);
        if depth > 0 {
            let is_last_sibling = !active_depths.contains(&depth);
            let ancestor_continues = (1..depth)
                .map(|ancestor_depth| active_depths.contains(&ancestor_depth))
                .collect();
            guides[idx] = TreeGuide {
                ancestor_continues,
                is_last_sibling,
            };
        }
        active_depths.insert(depth);
    }

    guides
}

/// Build flattened visible rows for the Folder Tree view while preserving deterministic order.
pub fn build_tree_rows(items: &[BatchItem], collapsed: &HashSet<String>) -> Vec<TreeRow> {
    let mut root_order: Vec<PathBuf> = Vec::new();
    let mut standalone_indices: Vec<usize> = Vec::new();
    for item in items {
        if let Some(root) = &item.source_root {
            if !root_order.contains(root) {
                root_order.push(root.clone());
            }
        }
    }
    for (idx, item) in items.iter().enumerate() {
        if item.source_root.is_none() {
            standalone_indices.push(idx);
        }
    }

    let mut out = Vec::new();
    for root in root_order {
        let root_label = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| root.display().to_string());
        let root_key = format!("root:{}", root.display());
        let mut root_node = DirNode::new(root_key, root_label, Some(root.display().to_string()));

        for (idx, item) in items.iter().enumerate() {
            if item.source_root.as_ref() != Some(&root) {
                continue;
            }
            root_node.descendants.push(idx);
            let rel = item
                .input
                .strip_prefix(&root)
                .unwrap_or(item.input.as_path());
            let mut cur = &mut root_node;
            if let Some(parent) = rel.parent() {
                for comp in parent.components() {
                    if let Component::Normal(seg) = comp {
                        let name = seg.to_string_lossy().into_owned();
                        let child_key = format!("{}/{}", cur.key, name);
                        let child_hover = cur
                            .hover_path
                            .as_ref()
                            .map(|path| Path::new(path).join(&name).display().to_string());
                        cur = cur
                            .children
                            .entry(name.clone())
                            .or_insert_with(|| DirNode::new(child_key, name, child_hover));
                        cur.descendants.push(idx);
                    }
                }
            }
            let filename = rel
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| item.display_label());
            cur.direct_files.push((filename, idx));
        }

        root_node.emit(0, collapsed, &mut out);
    }

    if !standalone_indices.is_empty() {
        let key = "group:individual".to_owned();
        let is_collapsed = collapsed.contains(&key);
        out.push(TreeRow::Group {
            key,
            label: "Individual files".to_owned(),
            hover_path: None,
            depth: 0,
            collapsed: is_collapsed,
            descendant_indices: standalone_indices.clone(),
        });
        if !is_collapsed {
            for idx in standalone_indices {
                out.push(TreeRow::File {
                    item_index: idx,
                    label: items[idx].display_label(),
                    depth: 1,
                });
            }
        }
    }

    out
}

/// Format a [`SystemTime`] in UTC as `YYYYMMDD_HHMMSS` for output directory names.
pub fn format_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    let hour = day_secs / 3_600;
    let minute = (day_secs % 3_600) / 60;
    let second = day_secs % 60;

    // Civil-from-days algorithm (Howard Hinnant) in UTC.
    let shifted_days = days + 719_468;
    let era = shifted_days.div_euclid(146_097);
    let doe = shifted_days.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let base_year = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = base_year + i64::from(month <= 2);

    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}")
}

/// Return the current UTC timestamp formatted as `YYYYMMDD_HHMMSS`.
pub fn timestamp_now() -> String {
    format_timestamp(SystemTime::now())
}

/// Compute the sibling timestamped output root for a batch directory conversion.
pub fn folder_output_dir(root: &Path, target: &str, timestamp: &str) -> PathBuf {
    let resolved = if root.file_name().is_some() {
        root.to_path_buf()
    } else {
        root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
    };
    let name = resolved
        .file_name()
        .map(|file_name| file_name.to_string_lossy().into_owned())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| "output".to_owned());
    resolved.with_file_name(format!("{name}_{target}_{timestamp}"))
}

/// Compute the suffixed output `.docx` path next to a standalone `input` file.
pub fn output_path(input: &Path, target: &str) -> PathBuf {
    let mut name = input.file_stem().unwrap_or_default().to_os_string();
    name.push(format!("_{target}.docx"));
    input.with_file_name(name)
}

/// Resolve the final destination path for `item`, respecting overwrite and folder hierarchy settings.
pub fn item_output_path(
    item: &BatchItem,
    target: &str,
    overwrite: bool,
    timestamp: &str,
) -> PathBuf {
    if overwrite {
        return item.input.clone();
    }
    if let Some(root) = &item.source_root {
        let out_dir = folder_output_dir(root, target, timestamp);
        let relative = item
            .input
            .strip_prefix(root)
            .unwrap_or_else(|_| Path::new(item.input.file_name().unwrap_or_default()));
        return out_dir.join(relative);
    }
    output_path(&item.input, target)
}

/// Convert into a temporary sibling before committing, preserving inputs on failure.
pub fn convert_item(
    item: &BatchItem,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
) -> Result<eqntide::bridge::ConvertDocumentResponse, String> {
    match convert_item_with_cancel(item, target, font_pt, overwrite, timestamp, None) {
        BatchItemOutcome::Finished { result, .. } => result,
        BatchItemOutcome::Cancelled => Err("document conversion cancelled".into()),
    }
}

/// Convert a single standalone file path without folder-root grouping metadata.
#[allow(dead_code)]
pub fn convert_one(
    input: &Path,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
) -> Result<eqntide::bridge::ConvertDocumentResponse, String> {
    convert_item(
        &BatchItem::file(input.to_path_buf()),
        target,
        font_pt,
        overwrite,
        "",
    )
}

/// Entry point for `eqntide-desktop --batch-worker`: processes one file at a time
/// (multi-threaded inside each file) and exits so the OS reclaims 100% of memory.
pub fn run_worker_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut first_line = String::new();
    let bytes_read = reader.read_line(&mut first_line)?;
    if bytes_read == 0 || first_line.trim().is_empty() {
        return Ok(());
    }
    let req: WorkerRequest = serde_json::from_str(&first_line)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_reader = Arc::clone(&stop);

    // Watch stdin for explicit "stop" or EOF (parent closed pipe / clicked Stop)
    drop(reader);
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    stop_reader.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(_) if line.trim().eq_ignore_ascii_case("stop") => {
                    stop_reader.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(_) => {}
            }
        }
    });

    let stdout = std::io::stdout();
    let writer = std::io::BufWriter::new(stdout.lock());
    execute_worker_request(&req, writer, &stop);
    Ok(())
}

/// Spawn a background worker thread (or subprocess outside tests) to convert `items`.
#[allow(dead_code)]
pub fn run_items(
    items: Vec<(usize, BatchItem)>,
    target: String,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: String,
    stop: Arc<AtomicBool>,
    tx: Sender<Event>,
) {
    run_items_with_error_report_dir(items, target, font_pt, overwrite, timestamp, stop, tx, None);
}

/// Spawn a background worker thread (or subprocess outside tests) to convert `items`,
/// exporting `OMML <-> MathType` errors into a single consolidated report bundle.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_items_with_error_report_dir(
    items: Vec<(usize, BatchItem)>,
    target: String,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: String,
    stop: Arc<AtomicBool>,
    tx: Sender<Event>,
    custom_error_report_dir: Option<PathBuf>,
) {
    std::thread::spawn(move || {
        let mut report = batch_report_session(&target, font_pt, custom_error_report_dir.as_deref());

        #[cfg(not(test))]
        let ran_worker = run_via_worker_subprocess(
            &items,
            &target,
            font_pt,
            overwrite,
            &timestamp,
            &stop,
            &tx,
            &mut report,
        );
        #[cfg(test)]
        let ran_worker = false;

        if !ran_worker {
            process_items_sequential(
                &items,
                &target,
                font_pt,
                overwrite,
                &timestamp,
                &stop,
                |orig_idx, res, diagnostics| {
                    if let Some(item) = items
                        .iter()
                        .find(|(idx, _)| *idx == orig_idx)
                        .map(|(_, item)| item)
                    {
                        record_batch_item_outcome(&mut report, item, &res, &diagnostics);
                    }
                    let _ = tx.send(Event::Batch(orig_idx, res));
                },
            );
        }
        if let Some(bundle_dir) = report.as_ref().and_then(|session| session.bundle_dir()) {
            let _ = tx.send(Event::BatchReportSaved(bundle_dir.to_path_buf()));
        }
        let _ = tx.send(Event::BatchDone);
    });
}

struct DirNode {
    key: String,
    label: String,
    hover_path: Option<String>,
    children: BTreeMap<String, DirNode>,
    direct_files: Vec<(String, usize)>,
    descendants: Vec<usize>,
}

impl DirNode {
    fn new(key: String, label: String, hover_path: Option<String>) -> Self {
        Self {
            key,
            label,
            hover_path,
            children: BTreeMap::new(),
            direct_files: Vec::new(),
            descendants: Vec::new(),
        }
    }

    fn emit(&mut self, depth: usize, collapsed: &HashSet<String>, out: &mut Vec<TreeRow>) {
        let is_collapsed = collapsed.contains(&self.key);
        out.push(TreeRow::Group {
            key: self.key.clone(),
            label: self.label.clone(),
            hover_path: self.hover_path.clone(),
            depth,
            collapsed: is_collapsed,
            descendant_indices: self.descendants.clone(),
        });
        if is_collapsed {
            return;
        }
        for child in self.children.values_mut() {
            child.emit(depth + 1, collapsed, out);
        }
        self.direct_files
            .sort_by(|first, second| first.0.cmp(&second.0).then_with(|| first.1.cmp(&second.1)));
        for (filename, item_index) in &self.direct_files {
            out.push(TreeRow::File {
                item_index: *item_index,
                label: filename.clone(),
                depth: depth + 1,
            });
        }
    }
}

enum BatchItemOutcome {
    Finished {
        result: Result<eqntide::bridge::ConvertDocumentResponse, String>,
        diagnostics: Vec<eqntide::docx::EquationDiagnostic>,
    },
    Cancelled,
}

#[derive(Serialize, Deserialize)]
struct WorkerRequest {
    items: Vec<(usize, BatchItem)>,
    target: String,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: String,
}

#[derive(Serialize, Deserialize)]
enum WorkerEvent {
    Item {
        orig_idx: usize,
        result: Result<eqntide::bridge::ConvertDocumentResponse, String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        diagnostics: Vec<eqntide::docx::EquationDiagnostic>,
    },
}

fn batch_report_session(
    target: &str,
    font_pt: Option<f32>,
    custom_error_report_dir: Option<&Path>,
) -> Option<eqntide::diagnostics::BatchReportSession> {
    if cfg!(test) && custom_error_report_dir.is_none() {
        return None;
    }
    let (operation, target_mode, report_font_pt) = match target {
        "omml" => ("convert-omml", "omml", font_pt),
        "mathtype" => ("convert-mathtype", "mathtype", font_pt),
        _ => return None,
    };
    Some(eqntide::diagnostics::BatchReportSession::from_override(
        custom_error_report_dir,
        eqntide::diagnostics::ReportContext {
            operation: operation.to_owned(),
            runner: Some("desktop-batch".to_owned()),
            target_mode: Some(target_mode.to_owned()),
            font_pt: report_font_pt,
        },
    ))
}

fn record_batch_item_outcome(
    report: &mut Option<eqntide::diagnostics::BatchReportSession>,
    item: &BatchItem,
    result: &Result<eqntide::bridge::ConvertDocumentResponse, String>,
    diagnostics: &[eqntide::docx::EquationDiagnostic],
) {
    let Some(session) = report.as_mut() else {
        return;
    };
    match result {
        Ok(outcome) => {
            for diag in diagnostics {
                session.record_equation_diagnostic(&item.input, diag);
            }
            if outcome.errors > 0 && diagnostics.is_empty() {
                session.record(eqntide::diagnostics::ReportEntry {
                    stage: "convert_document".to_owned(),
                    message: format!("{} equation(s) failed to convert", outcome.errors),
                    document_name: Some(eqntide::diagnostics::safe_document_name(&item.input)),
                    part_name: None,
                    equation_index: None,
                    status: None,
                    source: Some("desktop-batch".to_owned()),
                    text_payload_label: None,
                    text_payload: None,
                    binary_payload: None,
                });
            }
        }
        Err(err) => {
            session.record(eqntide::diagnostics::ReportEntry {
                stage: "convert_document".to_owned(),
                message: err.clone(),
                document_name: Some(eqntide::diagnostics::safe_document_name(&item.input)),
                part_name: None,
                equation_index: None,
                status: None,
                source: Some("desktop-batch".to_owned()),
                text_payload_label: None,
                text_payload: None,
                binary_payload: None,
            });
        }
    }
}

fn convert_item_with_cancel(
    item: &BatchItem,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
    stop: Option<&AtomicBool>,
) -> BatchItemOutcome {
    if stop.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return BatchItemOutcome::Cancelled;
    }
    let output = item_output_path(item, target, overwrite, timestamp);
    if !overwrite && output.exists() {
        return BatchItemOutcome::Finished {
            result: Err(format!("Output already exists: {}", output.display())),
            diagnostics: Vec::new(),
        };
    }
    let parent = output
        .parent()
        .filter(|parent_path| !parent_path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Err(err) = std::fs::create_dir_all(parent) {
        return BatchItemOutcome::Finished {
            result: Err(err.to_string()),
            diagnostics: Vec::new(),
        };
    }
    let temp = match tempfile::Builder::new()
        .prefix(".eqntide-")
        .suffix(".docx")
        .tempfile_in(parent)
    {
        Ok(temp_file) => temp_file,
        Err(err) => {
            return BatchItemOutcome::Finished {
                result: Err(err.to_string()),
                diagnostics: Vec::new(),
            };
        }
    };
    let (mut response, diagnostics) =
        match eqntide::service::convert_document_with_cancel_and_diagnostics(
            &eqntide::bridge::ConvertDocumentRequest {
                input_path: item.input.to_string_lossy().into_owned(),
                output_path: Some(temp.path().to_string_lossy().into_owned()),
                target: target.into(),
                preview: "emf".into(),
                font_pt,
            },
            stop,
        ) {
            Ok(converted) => converted,
            Err(err) if err.status == 499 => return BatchItemOutcome::Cancelled,
            Err(err) => {
                return BatchItemOutcome::Finished {
                    result: Err(err.to_string()),
                    diagnostics: Vec::new(),
                };
            }
        };
    if stop.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return BatchItemOutcome::Cancelled;
    }
    if overwrite {
        if let Err(err) = temp.persist(&output) {
            return BatchItemOutcome::Finished {
                result: Err(err.to_string()),
                diagnostics,
            };
        }
    } else if let Err(err) = temp.persist_noclobber(&output) {
        return BatchItemOutcome::Finished {
            result: Err(err.to_string()),
            diagnostics,
        };
    }
    response.output_path = output.to_string_lossy().into_owned();
    BatchItemOutcome::Finished {
        result: Ok(response),
        diagnostics,
    }
}

fn process_items_sequential(
    items: &[(usize, BatchItem)],
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
    stop: &AtomicBool,
    mut on_item: impl FnMut(
        usize,
        Result<eqntide::bridge::ConvertDocumentResponse, String>,
        Vec<eqntide::docx::EquationDiagnostic>,
    ),
) {
    for (orig_idx, item) in items {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let BatchItemOutcome::Finished {
            result,
            diagnostics,
        } = convert_item_with_cancel(item, target, font_pt, overwrite, timestamp, Some(stop))
        {
            on_item(*orig_idx, result, diagnostics);
        }
    }
}

fn execute_worker_request<W: Write>(req: &WorkerRequest, mut writer: W, stop: &AtomicBool) {
    process_items_sequential(
        &req.items,
        &req.target,
        req.font_pt,
        req.overwrite,
        &req.timestamp,
        stop,
        |orig_idx, result, diagnostics| {
            if let Ok(line) = serde_json::to_string(&WorkerEvent::Item {
                orig_idx,
                result,
                diagnostics,
            }) {
                let _ = writeln!(writer, "{line}");
                let _ = writer.flush();
            }
        },
    );
}

#[cfg(test)]
fn run_worker_lines<R: BufRead, W: Write>(
    mut reader: R,
    writer: W,
    stop: &AtomicBool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut first_line = String::new();
    let bytes_read = reader.read_line(&mut first_line)?;
    if bytes_read == 0 || first_line.trim().is_empty() {
        return Ok(());
    }
    let req: WorkerRequest = serde_json::from_str(&first_line)?;
    execute_worker_request(&req, writer, stop);
    Ok(())
}

#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn run_via_worker_subprocess(
    items: &[(usize, BatchItem)],
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
    stop: &Arc<AtomicBool>,
    tx: &Sender<Event>,
    report: &mut Option<eqntide::diagnostics::BatchReportSession>,
) -> bool {
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::time::Duration;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Ok(mut child) = Command::new(exe)
        .arg("--batch-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };

    let Some(mut child_stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };
    let Some(child_stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };

    let req = WorkerRequest {
        items: items.to_vec(),
        target: target.to_owned(),
        font_pt,
        overwrite,
        timestamp: timestamp.to_owned(),
    };
    let Ok(payload) = serde_json::to_string(&req) else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };
    if writeln!(child_stdin, "{payload}").is_err() || child_stdin.flush().is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }

    let stdin_guard = Arc::new(Mutex::new(Some(child_stdin)));
    let worker_done = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(stop);
    let done_flag = Arc::clone(&worker_done);
    let stdin_watcher = Arc::clone(&stdin_guard);
    let watcher = std::thread::spawn(move || {
        while !done_flag.load(Ordering::Relaxed) {
            if stop_flag.load(Ordering::Relaxed) {
                if let Ok(mut guard) = stdin_watcher.lock() {
                    if let Some(mut pipe) = guard.take() {
                        let _ = writeln!(pipe, "stop");
                        let _ = pipe.flush();
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });

    let reader = BufReader::new(child_stdout);
    for line in reader.lines().map_while(Result::ok) {
        if let Ok(WorkerEvent::Item {
            orig_idx,
            result,
            diagnostics,
        }) = serde_json::from_str(&line)
        {
            if let Some(item) = items
                .iter()
                .find(|(idx, _)| *idx == orig_idx)
                .map(|(_, item)| item)
            {
                record_batch_item_outcome(report, item, &result, &diagnostics);
            }
            let _ = tx.send(Event::Batch(orig_idx, result));
        }
    }

    worker_done.store(true, Ordering::Relaxed);
    if let Ok(mut guard) = stdin_guard.lock() {
        guard.take();
    }
    let _ = watcher.join();
    let _ = child.wait();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn row_state_tracks_independent_selection_modes_defaulting_to_flat_all_selected() {
        assert_eq!(
            BatchSelectionMode::default(),
            BatchSelectionMode::FolderTree
        );
        let mut row = BatchRowState::default();
        assert!(row.is_selected(BatchSelectionMode::FlatList));
        assert!(row.is_selected(BatchSelectionMode::FolderTree));

        row.set_selected(BatchSelectionMode::FlatList, false);
        assert!(!row.is_selected(BatchSelectionMode::FlatList));
        assert!(row.is_selected(BatchSelectionMode::FolderTree));

        row.set_selected(BatchSelectionMode::FolderTree, false);
        row.set_selected(BatchSelectionMode::FlatList, true);
        assert!(row.is_selected(BatchSelectionMode::FlatList));
        assert!(!row.is_selected(BatchSelectionMode::FolderTree));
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

        let overwrite_meta =
            BatchRowOutput::from_conversion(&folder_item, &nested, "omml", true, ts);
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
        let markdown =
            std::fs::read_to_string(bundle_dir.join(format!("{bundle_name}.md"))).unwrap();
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
}
