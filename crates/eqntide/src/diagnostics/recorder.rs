//! Thread-safe correlated error report recorder and batch run session.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::docx::EquationDiagnostic;

use super::bundle::{sanitize_operation_slug, ReportBundle, ReportContext, ReportEntry};
use super::redact::safe_document_name;
use crate::config::resolve_error_report_dir;

const CORRELATION_TTL: Duration = Duration::from_secs(3600);
const LEGACY_SNIPPET_WINDOW: Duration = Duration::from_secs(5);
const MAX_ACTIVE_BUNDLES: usize = 256;

/// Thread-safe recorder that groups correlated failures (by `action:<id>`, `session:<id>`,
/// or a short legacy window) into shared error report bundle directories.
#[derive(Clone)]
pub struct ErrorReportRecorder {
    state: Arc<Mutex<RecorderState>>,
}

impl Default for ErrorReportRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl ErrorReportRecorder {
    /// Create a recorder resolving `error_report_dir` dynamically from settings/default.
    ///
    /// Under `cfg!(test)`, export is disabled by default unless an explicit root is
    /// configured via [`Self::with_export_root`] or [`Self::set_export_root`], preventing
    /// unit tests from writing to the developer's real user data directory.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RecorderState {
                explicit_export_root: None,
                disabled_without_override: cfg!(test),
                extra_secrets: Vec::new(),
                bundles: HashMap::new(),
                legacy_window: None,
            })),
        }
    }

    /// Create a recorder pinned to an explicit export directory (active even in tests).
    pub fn with_export_root(export_root: impl Into<PathBuf>) -> Self {
        Self {
            state: Arc::new(Mutex::new(RecorderState {
                explicit_export_root: Some(export_root.into()),
                disabled_without_override: false,
                extra_secrets: Vec::new(),
                bundles: HashMap::new(),
                legacy_window: None,
            })),
        }
    }

    /// Override or clear the export root directory on an existing recorder.
    pub fn set_export_root(&self, export_root: Option<PathBuf>) {
        let mut guard = lock_unpoisoned(&self.state);
        guard.disabled_without_override = cfg!(test) && export_root.is_none();
        guard.explicit_export_root = export_root;
        guard.bundles.clear();
        guard.legacy_window = None;
    }

    /// Register a secret string (such as a bridge auth token) to scrub from exported text.
    pub fn register_secret(&self, secret: &str) {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut guard = lock_unpoisoned(&self.state);
        if !guard.extra_secrets.iter().any(|item| item == trimmed) {
            guard.extra_secrets.push(trimmed.to_owned());
        }
        for active in guard.bundles.values_mut() {
            active.bundle.register_secret(trimmed);
        }
        if let Some(ref mut legacy) = guard.legacy_window {
            legacy.bundle.register_secret(trimmed);
        }
    }

    /// Return the currently resolved export directory, or `None` when disabled/unresolvable.
    pub fn resolve_export_root(&self) -> Option<PathBuf> {
        let guard = lock_unpoisoned(&self.state);
        guard.resolve_root()
    }

    /// Record an error entry under `correlation_key` (or the 5s legacy fallback for
    /// uncorrelated `"toggle-tex"` requests), returning the bundle directory on success.
    ///
    /// Never panics and never returns I/O errors so reporting failures cannot mask the
    /// primary conversion or session error.
    pub fn record_correlated(
        &self,
        correlation_key: Option<&str>,
        mut context: ReportContext,
        entry: ReportEntry,
    ) -> Option<PathBuf> {
        context.operation = sanitize_operation_slug(&context.operation);
        let mut guard = lock_unpoisoned(&self.state);
        guard.evict_expired();

        let export_root = guard.resolve_root()?;
        let secrets = guard.extra_secrets.clone();

        let normalized_key = correlation_key
            .map(str::trim)
            .filter(|val| !val.is_empty())
            .map(str::to_owned);

        if let Some(key) = normalized_key {
            if let Some(active) = guard.bundles.get_mut(&key) {
                active.last_updated = Instant::now();
                if let Err(err) = active.bundle.append_entry(entry) {
                    log::warn!(
                        "Failed to append error report entry to {}: {err}",
                        active.bundle.bundle_dir().display()
                    );
                    return None;
                }
                return Some(active.bundle.bundle_dir().to_path_buf());
            }

            let mut bundle = match ReportBundle::create_at(
                &export_root,
                context,
                std::time::SystemTime::now(),
                secrets,
            ) {
                Ok(bundle) => bundle,
                Err(err) => {
                    log::warn!(
                        "Failed to create error report bundle in {}: {err}",
                        export_root.display()
                    );
                    return None;
                }
            };
            if let Err(err) = bundle.append_entry(entry) {
                log::warn!(
                    "Failed to write error report bundle {}: {err}",
                    bundle.bundle_dir().display()
                );
                return None;
            }
            let dir = bundle.bundle_dir().to_path_buf();
            guard.evict_oldest_if_full();
            guard.bundles.insert(
                key,
                ActiveBundle {
                    bundle,
                    last_updated: Instant::now(),
                },
            );
            return Some(dir);
        }

        if context.operation == "toggle-tex" {
            if let Some(ref mut legacy) = guard.legacy_window {
                if legacy.last_updated.elapsed() <= LEGACY_SNIPPET_WINDOW
                    && legacy.operation == context.operation
                {
                    legacy.last_updated = Instant::now();
                    if let Err(err) = legacy.bundle.append_entry(entry) {
                        log::warn!(
                            "Failed to append legacy snippet error report to {}: {err}",
                            legacy.bundle.bundle_dir().display()
                        );
                        return None;
                    }
                    return Some(legacy.bundle.bundle_dir().to_path_buf());
                }
            }

            let mut bundle = match ReportBundle::create_at(
                &export_root,
                context.clone(),
                std::time::SystemTime::now(),
                secrets,
            ) {
                Ok(bundle) => bundle,
                Err(err) => {
                    log::warn!(
                        "Failed to create legacy snippet error bundle in {}: {err}",
                        export_root.display()
                    );
                    return None;
                }
            };
            if let Err(err) = bundle.append_entry(entry) {
                log::warn!(
                    "Failed to write legacy snippet error bundle {}: {err}",
                    bundle.bundle_dir().display()
                );
                return None;
            }
            let dir = bundle.bundle_dir().to_path_buf();
            guard.legacy_window = Some(LegacyFallbackBundle {
                operation: context.operation,
                bundle,
                last_updated: Instant::now(),
            });
            return Some(dir);
        }

        let mut bundle = match ReportBundle::create_at(
            &export_root,
            context,
            std::time::SystemTime::now(),
            secrets,
        ) {
            Ok(bundle) => bundle,
            Err(err) => {
                log::warn!(
                    "Failed to create error report bundle in {}: {err}",
                    export_root.display()
                );
                return None;
            }
        };
        if let Err(err) = bundle.append_entry(entry) {
            log::warn!(
                "Failed to write error report bundle {}: {err}",
                bundle.bundle_dir().display()
            );
            return None;
        }
        Some(bundle.bundle_dir().to_path_buf())
    }
}

/// Lazy single-bundle session for CLI and Desktop Batch conversion runs.
///
/// Never creates a directory on disk unless at least one error entry is recorded.
pub struct BatchReportSession {
    export_root: Option<PathBuf>,
    context: ReportContext,
    bundle: Option<ReportBundle>,
}

impl BatchReportSession {
    /// Create a batch report session targeting `export_root`.
    pub fn new(export_root: Option<PathBuf>, context: ReportContext) -> Self {
        Self {
            export_root,
            context,
            bundle: None,
        }
    }

    /// Create a batch session using [`resolve_error_report_dir`].
    ///
    /// Under `cfg!(test)` without an explicit `override_dir`, resolves to `None` so
    /// tests never write into the user's real data directory.
    pub fn from_override(override_dir: Option<&Path>, context: ReportContext) -> Self {
        let export_root = if override_dir.is_some() || !cfg!(test) {
            resolve_error_report_dir(override_dir)
        } else {
            None
        };
        Self::new(export_root, context)
    }

    /// Return the created bundle directory path if at least one error was recorded.
    pub fn bundle_dir(&self) -> Option<&Path> {
        self.bundle.as_ref().map(|bundle| bundle.bundle_dir())
    }

    /// Return the number of error entries written to this batch bundle so far.
    pub fn error_count(&self) -> usize {
        self.bundle
            .as_ref()
            .map_or(0, |bundle| bundle.entry_count())
    }

    /// Record a generic error entry into the batch bundle, creating the folder lazily on first error.
    pub fn record(&mut self, entry: ReportEntry) -> Option<&Path> {
        let export_root = self.export_root.as_deref()?;
        if self.bundle.is_none() {
            match ReportBundle::create(export_root, self.context.clone()) {
                Ok(bundle) => self.bundle = Some(bundle),
                Err(err) => {
                    log::warn!(
                        "Failed to create batch error report bundle in {}: {err}",
                        export_root.display()
                    );
                    return None;
                }
            }
        }
        if let Some(bundle) = self.bundle.as_mut() {
            if let Err(err) = bundle.append_entry(entry) {
                log::warn!(
                    "Failed to append batch error report entry to {}: {err}",
                    bundle.bundle_dir().display()
                );
                return None;
            }
            return Some(bundle.bundle_dir());
        }
        None
    }

    /// Record a structured [`EquationDiagnostic`] from a `.docx` file into this batch bundle.
    pub fn record_equation_diagnostic(
        &mut self,
        document_path: &Path,
        diag: &EquationDiagnostic,
    ) -> Option<&Path> {
        let runner = self.context.runner.clone();
        let entry = report_entry_from_equation_diagnostic(document_path, runner.as_deref(), diag);
        self.record(entry)
    }
}

/// Build the canonical correlation key from optional `action_id` and `session_id`.
///
/// Prefers `session:<id>` when a session exists (so `/session/open`, `/session/:id/update`,
/// desktop editor failures, and client insertion errors all share one bundle) and falls back
/// to `action:<id>` for stateless Toggle TeX requests.
pub fn correlation_key_for(action_id: Option<&str>, session_id: Option<&str>) -> Option<String> {
    if let Some(sid) = session_id.map(str::trim).filter(|val| !val.is_empty()) {
        return Some(format!("session:{sid}"));
    }
    if let Some(aid) = action_id.map(str::trim).filter(|val| !val.is_empty()) {
        return Some(format!("action:{aid}"));
    }
    None
}

/// Convert a structured [`EquationDiagnostic`] into a [`ReportEntry`].
pub fn report_entry_from_equation_diagnostic(
    document_path: &Path,
    runner: Option<&str>,
    diag: &EquationDiagnostic,
) -> ReportEntry {
    ReportEntry {
        stage: diag.stage.clone(),
        message: diag.message.clone(),
        document_name: Some(safe_document_name(document_path)),
        part_name: Some(diag.part_name.clone()),
        equation_index: Some(diag.equation_index),
        status: None,
        source: runner.map(str::to_owned),
        text_payload_label: diag.payload_kind.clone(),
        text_payload: diag.text_payload.clone(),
        binary_payload: diag.binary_payload.clone(),
    }
}

struct RecorderState {
    explicit_export_root: Option<PathBuf>,
    disabled_without_override: bool,
    extra_secrets: Vec<String>,
    bundles: HashMap<String, ActiveBundle>,
    legacy_window: Option<LegacyFallbackBundle>,
}

struct ActiveBundle {
    bundle: ReportBundle,
    last_updated: Instant,
}

struct LegacyFallbackBundle {
    operation: String,
    bundle: ReportBundle,
    last_updated: Instant,
}

impl RecorderState {
    fn resolve_root(&self) -> Option<PathBuf> {
        if let Some(ref explicit) = self.explicit_export_root {
            return Some(explicit.clone());
        }
        if self.disabled_without_override {
            return None;
        }
        resolve_error_report_dir(None)
    }

    fn evict_expired(&mut self) {
        self.bundles
            .retain(|_, active| active.last_updated.elapsed() < CORRELATION_TTL);
        if let Some(ref legacy) = self.legacy_window {
            if legacy.last_updated.elapsed() > LEGACY_SNIPPET_WINDOW {
                self.legacy_window = None;
            }
        }
    }

    fn evict_oldest_if_full(&mut self) {
        while self.bundles.len() >= MAX_ACTIVE_BUNDLES {
            let oldest_key = self
                .bundles
                .iter()
                .max_by_key(|(_, active)| active.last_updated.elapsed())
                .map(|(key, _)| key.clone());
            if let Some(key) = oldest_key {
                self.bundles.remove(&key);
            } else {
                break;
            }
        }
    }
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
