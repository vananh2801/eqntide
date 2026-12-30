//! Bounded background `kpsewhich` discovery and `.sty`/`.code.tex` symbol scanning.

use super::cwl::CwlSnapshot;
use super::extract::{extract_dependencies, extract_symbols, ExtractMode, ExtractedSymbols};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
#[cfg(test)]
use std::io::Read;
#[cfg(not(test))]
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
#[cfg(not(test))]
use std::process::{Child, Command, Stdio};
#[cfg(test)]
use std::time::SystemTime;
#[cfg(not(test))]
use std::time::{Duration, Instant, SystemTime};

#[cfg(not(test))]
const PROBE_TIMEOUT: Duration = Duration::from_millis(2_500);
#[cfg(not(test))]
const POLL_INTERVAL: Duration = Duration::from_millis(10);
#[cfg(not(test))]
const MAX_KPSEWHICH_STDOUT_BYTES: u64 = 64 * 1024;
const MAX_PACKAGE_READ_BYTES: usize = 512 * 1024;
const MAX_SIBLING_FILES: usize = 12;

/// One TeX package or TikZ/PGFplots library requested by the active template or document.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::app::tikz) enum ProbeTarget {
    /// Package loaded via `\usepackage` or `\RequirePackage`.
    Package(String),
    /// Library loaded via `\usetikzlibrary`.
    TikzLibrary(String),
    /// Library loaded via `\usepgfplotslibrary`.
    PgfplotsLibrary(String),
}

impl ProbeTarget {
    /// Returns candidate TeX filenames to locate via `kpsewhich`.
    pub(super) fn filenames(&self) -> Vec<String> {
        match self {
            Self::Package(name) => vec![format!("{name}.sty")],
            Self::TikzLibrary(name) => vec![
                format!("tikzlibrary{name}.code.tex"),
                format!("pgflibrary{name}.code.tex"),
            ],
            Self::PgfplotsLibrary(name) => vec![format!("tikzlibrarypgfplots.{name}.code.tex")],
        }
    }

    /// Skips core/encoding packages whose raw `.sty` files add kernel noise without TikZ value.
    pub(super) fn should_skip_probe(&self) -> bool {
        let Self::Package(name) = self else {
            return false;
        };
        matches!(
            name.as_str(),
            "inputenc"
                | "fontenc"
                | "utf8"
                | "tikz"
                | "standalone"
                | "geometry"
                | "babel"
                | "lmodern"
                | "hyperref"
                | "graphicx"
                | "microtype"
                | "enumitem"
                | "booktabs"
                | "array"
                | "tabularx"
                | "calc"
                | "ifthen"
                | "etoolbox"
                | "xparse"
                | "expl3"
                | "amsmath"
                | "amssymb"
                | "mathtools"
                | "xcolor"
                | "color"
        )
    }
}

/// Cached result of probing one TeX package or library file.
#[derive(Clone, Debug, Default)]
pub(in crate::app::tikz) struct CachedProbeEntry {
    /// Resolved path in the local TeX Live or MiKTeX tree, when found.
    pub(super) path: Option<PathBuf>,
    /// File modification timestamp recorded when scanned.
    pub(super) modified: Option<SystemTime>,
    /// Extracted public commands, environments, and TikZ keys.
    pub(super) symbols: ExtractedSymbols,
    /// Monotonic access sequence used for LRU eviction of inactive entries.
    pub(super) last_used: u64,
}

impl CachedProbeEntry {
    /// Reports whether the scanned file changed on disk since it was cached.
    pub(super) fn is_stale(&self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let current = fs::metadata(path)
            .ok()
            .and_then(|meta| meta.modified().ok());
        current != self.modified
    }
}

/// Background worker payload delivered back to the UI thread via `EventSender`.
#[derive(Debug)]
pub(crate) struct TikzVocabUpdate {
    pub(super) kind: TikzVocabUpdateKind,
}

impl TikzVocabUpdate {
    /// Wraps a background TeX probe batch for UI delivery.
    pub(super) fn from_probes(batch: ProbeBatchUpdate) -> Self {
        Self {
            kind: TikzVocabUpdateKind::Probes(batch),
        }
    }

    /// Wraps a background `.cwl` snapshot and operation outcome for UI delivery.
    pub(super) fn from_cwl(update: CwlVocabUpdate) -> Self {
        Self {
            kind: TikzVocabUpdateKind::Cwl(update),
        }
    }
}

/// Discriminated background vocabulary update kinds delivered via `Event::TikzVocabLoaded`.
#[derive(Debug)]
pub(super) enum TikzVocabUpdateKind {
    /// Resolved TeX Live / MiKTeX package and library scan results.
    Probes(ProbeBatchUpdate),
    /// Complete `.cwl` directory snapshot and operation outcome.
    Cwl(CwlVocabUpdate),
}

/// Background TeX probe batch payload.
#[derive(Debug)]
pub(super) struct ProbeBatchUpdate {
    /// Generation assigned when this batch was dispatched.
    pub(super) generation: u64,
    /// True when `kpsewhich` is not installed so future probes can be skipped.
    pub(super) kpsewhich_unavailable: bool,
    /// True when `kpsewhich` exceeded its bounded wait timeout.
    pub(super) timed_out: bool,
    /// Newly resolved package and library entries.
    pub(super) entries: Vec<(ProbeTarget, CachedProbeEntry)>,
}

/// Outcome of an off-thread `.cwl` read, import, or removal.
#[derive(Debug)]
pub(super) enum CwlOutcome {
    /// Directory snapshot reload completed.
    Refreshed,
    /// Importing user-selected `.cwl` files finished with count or error text.
    Imported(Result<usize, String>),
    /// Removing one managed `.cwl` file finished or reported an error.
    Removed(Result<(), String>),
}

/// Complete `.cwl` snapshot and operation status built off the UI thread.
#[derive(Debug)]
pub(super) struct CwlVocabUpdate {
    /// Monotonic CWL operation generation assigned when dispatched.
    pub(super) generation: u64,
    /// Complete `.cwl` snapshot loaded from disk after the operation, when available.
    pub(super) snapshot: Option<CwlSnapshot>,
    /// Operation status to apply to the UI notice and error banner.
    pub(super) outcome: CwlOutcome,
}

/// Outcome of invoking `kpsewhich` for a batch of candidate filenames.
pub(super) enum KpsewhichOutcome {
    /// `kpsewhich` executable was not found on `PATH`.
    MissingTool,
    /// `kpsewhich` timed out before finishing.
    TimedOut,
    /// `kpsewhich` ran (possibly with partial matches) and returned matched paths by filename.
    Resolved(HashMap<String, PathBuf>),
}

/// Probes all requested targets using `kpsewhich` and scans each resolved TeX file.
#[cfg(not(test))]
pub(super) fn probe_targets(generation: u64, targets: Vec<ProbeTarget>) -> TikzVocabUpdate {
    probe_targets_with_generation(generation, targets, run_kpsewhich)
}

/// Probes targets using a caller-supplied resolver for deterministic testing.
#[cfg(test)]
pub(super) fn probe_targets_with(
    targets: Vec<ProbeTarget>,
    resolver: impl FnOnce(&[String]) -> KpsewhichOutcome,
) -> TikzVocabUpdate {
    probe_targets_with_generation(0, targets, resolver)
}

/// Probes targets at an explicit generation using a caller-supplied resolver.
pub(super) fn probe_targets_with_generation(
    generation: u64,
    targets: Vec<ProbeTarget>,
    resolver: impl FnOnce(&[String]) -> KpsewhichOutcome,
) -> TikzVocabUpdate {
    if targets.is_empty() {
        return TikzVocabUpdate::from_probes(ProbeBatchUpdate {
            generation,
            kpsewhich_unavailable: false,
            timed_out: false,
            entries: Vec::new(),
        });
    }
    let mut filenames = Vec::new();
    let mut seen_filenames = HashSet::new();
    for target in &targets {
        for filename in target.filenames() {
            if seen_filenames.insert(filename.clone()) {
                filenames.push(filename);
            }
        }
    }
    let resolved = match resolver(&filenames) {
        KpsewhichOutcome::MissingTool => {
            return TikzVocabUpdate::from_probes(ProbeBatchUpdate {
                generation,
                kpsewhich_unavailable: true,
                timed_out: false,
                entries: Vec::new(),
            });
        }
        KpsewhichOutcome::TimedOut => {
            return TikzVocabUpdate::from_probes(ProbeBatchUpdate {
                generation,
                kpsewhich_unavailable: false,
                timed_out: true,
                entries: Vec::new(),
            });
        }
        KpsewhichOutcome::Resolved(paths) => paths,
    };
    let entries = targets
        .into_iter()
        .map(|target| {
            let entry = target
                .filenames()
                .into_iter()
                .find_map(|filename| resolved.get(&filename).cloned())
                .map(|path| scan_tex_file(&path))
                .unwrap_or_default();
            (target, entry)
        })
        .collect();
    TikzVocabUpdate::from_probes(ProbeBatchUpdate {
        generation,
        kpsewhich_unavailable: false,
        timed_out: false,
        entries,
    })
}

/// Scans one resolved `.sty` or `.code.tex` file and safe sibling `\input` files in its directory.
pub(super) fn scan_tex_file(path: &Path) -> CachedProbeEntry {
    let modified = fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok());
    let mut symbols = ExtractedSymbols::default();
    let mut visited = HashSet::new();
    let mut queue = Vec::new();
    let mut budget = MAX_PACKAGE_READ_BYTES;

    if let Ok(canonical) = fs::canonicalize(path) {
        visited.insert(canonical);
    }
    queue.push(path.to_path_buf());
    let base_dir = path.parent().map(Path::to_path_buf);

    let mut scanned_files = 0usize;
    while let Some(current) = queue.pop() {
        if budget == 0 || scanned_files >= MAX_SIBLING_FILES {
            break;
        }
        let Some(content) = read_bounded_utf8(&current, budget) else {
            continue;
        };
        budget = budget.saturating_sub(content.len());
        scanned_files += 1;

        let extracted = extract_symbols(&content, ExtractMode::TeXPackage);
        symbols.extend_unique(extracted);

        if let Some(dir) = &base_dir {
            let deps = extract_dependencies(&content);
            for input_name in deps.local_inputs {
                if queue.len() + scanned_files >= MAX_SIBLING_FILES {
                    break;
                }
                if let Some(sibling) = resolve_sibling_input(dir, &input_name) {
                    let key = fs::canonicalize(&sibling).unwrap_or_else(|_| sibling.clone());
                    if visited.insert(key) {
                        queue.push(sibling);
                    }
                }
            }
        }
    }

    CachedProbeEntry {
        path: Some(path.to_path_buf()),
        modified,
        symbols,
        last_used: 0,
    }
}

#[cfg(not(test))]
fn run_kpsewhich(filenames: &[String]) -> KpsewhichOutcome {
    let Ok(stdout_file) = tempfile::tempfile() else {
        return KpsewhichOutcome::Resolved(HashMap::new());
    };
    let Ok(stdout_dup) = stdout_file.try_clone() else {
        return KpsewhichOutcome::Resolved(HashMap::new());
    };

    let mut command = Command::new("kpsewhich");
    command
        .args(filenames)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_dup))
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return KpsewhichOutcome::MissingTool;
        }
        Err(_) => return KpsewhichOutcome::Resolved(HashMap::new()),
    };

    if !wait_bounded(&mut child, PROBE_TIMEOUT) {
        return KpsewhichOutcome::TimedOut;
    }

    let output = read_stdout_file(stdout_file);
    KpsewhichOutcome::Resolved(parse_kpsewhich_paths(&output, filenames))
}

#[cfg(not(test))]
fn wait_bounded(child: &mut Child, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(POLL_INTERVAL.min(timeout.saturating_sub(start.elapsed())));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(not(test))]
fn read_stdout_file(mut file: File) -> String {
    let result = (|| -> io::Result<Vec<u8>> {
        file.seek(SeekFrom::Start(0))?;
        let mut bytes = Vec::new();
        file.take(MAX_KPSEWHICH_STDOUT_BYTES)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    })();
    result
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

#[cfg(not(test))]
fn parse_kpsewhich_paths(stdout: &str, requested: &[String]) -> HashMap<String, PathBuf> {
    let requested_set: HashSet<&str> = requested.iter().map(String::as_str).collect();
    let mut resolved = HashMap::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if requested_set.contains(file_name) {
            resolved.entry(file_name.to_owned()).or_insert(path);
        }
    }
    resolved
}

fn read_bounded_utf8(path: &Path, limit: usize) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(limit as u64).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn resolve_sibling_input(dir: &Path, input_name: &str) -> Option<PathBuf> {
    let direct = dir.join(input_name);
    if direct.is_file() {
        return Some(direct);
    }
    if Path::new(input_name).extension().is_none() {
        let with_tex = dir.join(format!("{input_name}.tex"));
        if with_tex.is_file() {
            return Some(with_tex);
        }
    }
    None
}
