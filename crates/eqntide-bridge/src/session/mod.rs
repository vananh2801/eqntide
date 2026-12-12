//! Thread-safe session manager with condvar-based long-polling and target mode sync.

mod capacity;

use capacity::evict_expired_locked;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Maximum number of concurrent sessions retained in memory.
pub(crate) const MAX_SESSIONS: usize = 128;

const DEFAULT_TARGET_MODE: &str = "omml";
const DEFAULT_SESSION_MAX_AGE: Duration = Duration::from_secs(3600);
const DEFAULT_READY_SESSION_MAX_AGE: Duration = Duration::from_secs(120);
const SNIPPET_TEMP_PREFIX: &str = "eqntide_snippet_";
const SNIPPET_SWEEP_INTERVAL_SECS: u64 = 60;
const MAX_DIAGNOSTIC_PREVIEW_CHARS: usize = 2048;

static LAST_SNIPPET_SWEEP_SECS: AtomicU64 = AtomicU64::new(0);
static LAST_SESSION_CLEANUP_SECS: AtomicU64 = AtomicU64::new(0);

/// Callback invoked whenever the bridge records a [`DiagnosticEvent`].
pub type DiagnosticCallback = Arc<dyn Fn(&DiagnosticEvent) + Send + Sync + 'static>;

/// Structured diagnostic event emitted on conversion/session errors and client-error reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiagnosticEvent {
    /// Origin of the event (`"server"` or `"client"`).
    pub source: String,
    /// Optional client action identifier correlating requests from one user click.
    pub action_id: Option<String>,
    /// Optional bridge session identifier.
    pub session_id: Option<String>,
    /// Optional add-in host identifier (`"word"`, `"powerpoint"`, `"wps_writer"`, `"wps_slides"`).
    pub source_app: Option<String>,
    /// Optional operation (`"insert"`, `"edit"`, `"toggle_tex"`, etc.).
    pub operation: Option<String>,
    /// Pipeline or host stage where the error occurred.
    pub stage: String,
    /// Optional HTTP-style status code associated with the error.
    pub status: Option<u16>,
    /// Human-readable diagnostic message.
    pub message: String,
    /// Optional bounded payload/context preview.
    pub context_preview: Option<String>,
}

/// Current lifecycle state of an equation editing session.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum SessionState {
    /// Waiting for user edits in the editor.
    Waiting,
    /// Equation was updated/inserted by the editor.
    Ready {
        target_mode: String,
        mathml: String,
        latex: Option<String>,
        flat_opc: String,
        omml: String,
        emf_path: Option<String>,
        png_path: Option<String>,
        pptx_path: Option<String>,
        width_pt: Option<f32>,
        height_pt: Option<f32>,
        depth_pt: Option<f32>,
        font_pt: Option<f32>,
    },
    /// Session was closed or cancelled by user without saving.
    Cancelled,
}

/// Completed equation payloads stored in [`SessionState::Ready`].
#[derive(Debug, Clone)]
pub struct SessionOutput {
    pub target_mode: String,
    pub mathml: String,
    pub latex: Option<String>,
    pub flat_opc: String,
    pub omml: String,
    pub emf_path: Option<String>,
    pub png_path: Option<String>,
    pub pptx_path: Option<String>,
    pub width_pt: Option<f32>,
    pub height_pt: Option<f32>,
    pub depth_pt: Option<f32>,
    pub font_pt: Option<f32>,
}

/// Internal session data.
pub struct SessionData {
    pub id: String,
    pub initial_mathml: String,
    pub initial_latex: Option<String>,
    pub initial_font_pt: Option<f32>,
    /// Add-in host used to restrict unsupported output modes.
    pub source_app: Option<String>,
    /// Optional client action identifier correlating requests from one user action.
    pub action_id: Option<String>,
    /// Tracked session operation (`"insert"` or `"edit"`).
    pub operation: String,
    pub target_mode: String,
    pub created_at: Instant,
    pub ready_at: Option<Instant>,
    pub state: SessionState,
}

/// A synchronization entry pairing session data with a conditional variable for waiting.
pub struct SessionEntry {
    pub data: Mutex<SessionData>,
    pub cond: Condvar,
}

/// Thread-safe manager for active Add-in editing sessions and synced desktop target mode.
#[derive(Clone)]
pub struct SessionManager {
    sessions: Arc<Mutex<HashMap<String, Arc<SessionEntry>>>>,
    target_mode: Arc<Mutex<String>>,
    diagnostic_hook: Arc<Mutex<Option<DiagnosticCallback>>>,
    error_recorder: eqntide::diagnostics::ErrorReportRecorder,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    /// Create a new session manager instance, seeding the default target mode from `settings.json`.
    pub fn new() -> Self {
        let initial_target = if cfg!(test) {
            DEFAULT_TARGET_MODE.to_owned()
        } else {
            load_default_target_mode()
        };
        SessionManager {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            target_mode: Arc::new(Mutex::new(initial_target)),
            diagnostic_hook: Arc::new(Mutex::new(None)),
            error_recorder: eqntide::diagnostics::ErrorReportRecorder::new(),
        }
    }

    /// Override or clear the directory where bridge error report bundles are written.
    pub fn set_error_report_dir(&self, dir: Option<PathBuf>) {
        self.error_recorder.set_export_root(dir);
    }

    /// Access the shared [`eqntide::diagnostics::ErrorReportRecorder`] used by the bridge.
    pub fn error_report_recorder(&self) -> &eqntide::diagnostics::ErrorReportRecorder {
        &self.error_recorder
    }

    /// Install or clear an internal diagnostic callback invoked on errors and client reports.
    pub fn set_diagnostic_hook(&self, hook: Option<DiagnosticCallback>) {
        *lock_unpoisoned(&self.diagnostic_hook) = hook;
    }

    /// Record an error report bundle entry correlated with `event` (`session:<id>` or `action:<id>`).
    pub(crate) fn record_diagnostic_report(
        &self,
        event: &DiagnosticEvent,
        context: eqntide::diagnostics::ReportContext,
        entry: eqntide::diagnostics::ReportEntry,
    ) -> Option<PathBuf> {
        let key = eqntide::diagnostics::correlation_key_for(
            event.action_id.as_deref(),
            event.session_id.as_deref(),
        );
        self.error_recorder
            .record_correlated(key.as_deref(), context, entry)
    }

    /// Log a [`DiagnosticEvent`] and forward it to any registered diagnostic hook.
    pub fn emit_diagnostic(&self, event: DiagnosticEvent) {
        let is_server_500 = event.status.is_some_and(|code| code >= 500);
        if is_server_500 {
            log::error!(
                "[Diagnostic:{}] stage={} status={:?} action_id={:?} session_id={:?} source_app={:?} operation={:?} msg={}",
                event.source,
                event.stage,
                event.status,
                event.action_id,
                event.session_id,
                event.source_app,
                event.operation,
                event.message
            );
        } else {
            log::warn!(
                "[Diagnostic:{}] stage={} status={:?} action_id={:?} session_id={:?} source_app={:?} operation={:?} msg={}",
                event.source,
                event.stage,
                event.status,
                event.action_id,
                event.session_id,
                event.source_app,
                event.operation,
                event.message
            );
        }
        let hook = lock_unpoisoned(&self.diagnostic_hook).clone();
        if let Some(callback) = hook {
            callback(&event);
        }
    }

    /// Return the current synced output target mode (`"omml"` or `"mathtype"`).
    pub fn target_mode(&self) -> String {
        lock_unpoisoned(&self.target_mode).clone()
    }

    /// Update the shared output target mode after validating it is `"omml"` or `"mathtype"`.
    pub fn set_target_mode(&self, mode: &str) -> Result<String, &'static str> {
        if mode != "omml" && mode != "mathtype" {
            return Err("target_mode must be 'omml' or 'mathtype'");
        }
        let mut guard = lock_unpoisoned(&self.target_mode);
        *guard = mode.to_owned();
        Ok(guard.clone())
    }

    /// Retrieve the most recently created waiting session ID, if any.
    pub fn get_latest_session_id(&self) -> Option<String> {
        let lock = lock_unpoisoned(&self.sessions);
        let mut latest: Option<(String, Instant)> = None;
        for (id, entry) in lock.iter() {
            let data = lock_unpoisoned(&entry.data);
            if matches!(data.state, SessionState::Waiting)
                && latest
                    .as_ref()
                    .is_none_or(|(_, timestamp)| data.created_at > *timestamp)
            {
                latest = Some((id.clone(), data.created_at));
            }
        }
        latest.map(|(id, _)| id)
    }

    /// Register a new session with initial MathML, optional LaTeX, and optional document font size.
    pub fn create_session(
        &self,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
    ) -> String {
        let default_mode = self.target_mode();
        self.create_session_with_target(
            initial_mathml,
            initial_latex,
            initial_font_pt,
            &default_mode,
        )
    }

    /// Open a session while preserving the Office insertion target.
    pub fn create_session_with_target(
        &self,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
        target_mode: &str,
    ) -> String {
        self.create_session_with_source(
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            None,
        )
    }

    /// Open a session with the originating add-in identifier.
    pub(super) fn create_session_with_source(
        &self,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
        target_mode: &str,
        source_app: Option<String>,
    ) -> String {
        let is_empty = initial_mathml.trim().is_empty()
            && initial_latex
                .as_deref()
                .is_none_or(|latex| latex.trim().is_empty());
        let operation = infer_session_operation(None, is_empty);
        self.create_session_with_context(
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            source_app,
            None,
            operation,
        )
    }

    /// Allocate a fresh session UUID before registering session state.
    pub(super) fn next_session_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// Open a session with full correlation metadata (`source_app`, `action_id`, `operation`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_session_with_context(
        &self,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
        target_mode: &str,
        source_app: Option<String>,
        action_id: Option<String>,
        operation: String,
    ) -> String {
        let id = Self::next_session_id();
        self.create_session_with_context_and_id(
            id,
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            source_app,
            action_id,
            operation,
        )
    }

    /// Open a session under a pre-allocated `id` with full correlation metadata.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_session_with_context_and_id(
        &self,
        id: String,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
        target_mode: &str,
        source_app: Option<String>,
        action_id: Option<String>,
        operation: String,
    ) -> String {
        let entry = build_session_entry(
            &id,
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            source_app,
            action_id,
            operation,
        );
        self.insert_session_bounded(id, entry, DEFAULT_SESSION_MAX_AGE, true)
            .expect("evict_waiting_when_full guarantees insertion succeeds")
    }

    /// Open a session under `id`, returning an error when [`MAX_SESSIONS`] active waiting sessions are full.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_create_session_with_context_and_id(
        &self,
        id: String,
        initial_mathml: String,
        initial_latex: Option<String>,
        initial_font_pt: Option<f32>,
        target_mode: &str,
        source_app: Option<String>,
        action_id: Option<String>,
        operation: String,
        max_age: Duration,
    ) -> Result<String, &'static str> {
        let entry = build_session_entry(
            &id,
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            source_app,
            action_id,
            operation,
        );
        self.insert_session_bounded(id, entry, max_age, false)
    }

    /// Return the current number of stored sessions.
    #[cfg(test)]
    pub(crate) fn session_count(&self) -> usize {
        lock_unpoisoned(&self.sessions).len()
    }

    /// Retrieve the initial MathML of an active session.
    pub fn get_initial_mathml(&self, id: &str) -> Option<String> {
        let lock = lock_unpoisoned(&self.sessions);
        let entry = lock.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        Some(data.initial_mathml.clone())
    }

    /// Retrieve the initial MathML, LaTeX, and font_pt of an active session.
    pub fn get_session(&self, id: &str) -> Option<(String, Option<String>, Option<f32>)> {
        let lock = lock_unpoisoned(&self.sessions);
        let entry = lock.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        Some((
            data.initial_mathml.clone(),
            data.initial_latex.clone(),
            data.initial_font_pt,
        ))
    }

    /// Return the add-in host associated with a session.
    pub(super) fn source_app(&self, id: &str) -> Option<String> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        data.source_app.clone()
    }

    /// Return the tracked operation (`"insert"` or `"edit"`) for a session.
    pub fn operation(&self, id: &str) -> Option<String> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        Some(data.operation.clone())
    }

    /// Return the client action identifier associated with a session, if any.
    pub fn action_id(&self, id: &str) -> Option<String> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        data.action_id.clone()
    }

    /// Return the configured target mode associated with a session, if any.
    pub(super) fn session_target_mode(&self, id: &str) -> Option<String> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        Some(data.target_mode.clone())
    }

    /// Return the initial font size associated with a session, if any.
    pub(super) fn session_font_pt(&self, id: &str) -> Option<f32> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        data.initial_font_pt
    }

    /// Merge optional correlation metadata provided on a session update call.
    pub(super) fn update_session_metadata(
        &self,
        id: &str,
        action_id: Option<&str>,
        operation: Option<&str>,
    ) {
        let entry = {
            let sessions = lock_unpoisoned(&self.sessions);
            let Some(entry) = sessions.get(id) else {
                return;
            };
            Arc::clone(entry)
        };
        let mut data = lock_unpoisoned(&entry.data);
        if let Some(action) = action_id.map(str::trim).filter(|val| !val.is_empty()) {
            data.action_id = Some(action.to_owned());
        }
        if let Some(op) = operation.map(str::trim).filter(|val| !val.is_empty()) {
            data.operation = op.to_owned();
        }
    }

    /// Target and lifecycle metadata used by native editors. Existing getters stay compatible.
    pub fn metadata(&self, id: &str) -> Option<(String, &'static str)> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        let state = match data.state {
            SessionState::Waiting => "waiting",
            SessionState::Ready { .. } => "ready",
            SessionState::Cancelled => "cancelled",
        };
        Some((data.target_mode.clone(), state))
    }

    /// Update a session with the newly generated equation payloads, notifying any waiting long-poll request.
    #[allow(clippy::too_many_arguments)]
    pub fn update_session(
        &self,
        id: &str,
        mathml: String,
        flat_opc: String,
        omml: String,
        emf_path: Option<String>,
        width_pt: Option<f32>,
        height_pt: Option<f32>,
        depth_pt: Option<f32>,
        font_pt: Option<f32>,
    ) -> Result<(), &'static str> {
        let inferred_mode = if emf_path.is_some() {
            "mathtype".to_owned()
        } else {
            self.metadata(id)
                .map(|meta| meta.0)
                .unwrap_or_else(|| DEFAULT_TARGET_MODE.to_owned())
        };
        self.update_session_output(
            id,
            SessionOutput {
                target_mode: inferred_mode,
                mathml,
                latex: None,
                flat_opc,
                omml,
                emf_path,
                png_path: None,
                pptx_path: None,
                width_pt,
                height_pt,
                depth_pt,
                font_pt,
            },
        )
    }

    /// Update a session with full dual-mode Office/Slides payloads and notify waiting long-polls.
    pub fn update_session_output(
        &self,
        id: &str,
        output: SessionOutput,
    ) -> Result<(), &'static str> {
        let entry = {
            let lock = lock_unpoisoned(&self.sessions);
            lock.get(id).cloned().ok_or("session not found")?
        };

        let stale_paths = {
            let mut data = lock_unpoisoned(&entry.data);
            let mut stale = take_ready_artifacts(&data.state);
            stale.retain(|path| {
                let path_ref = Some(path.as_str());
                path_ref != output.emf_path.as_deref()
                    && path_ref != output.png_path.as_deref()
                    && path_ref != output.pptx_path.as_deref()
            });
            data.target_mode = output.target_mode.clone();
            data.ready_at = Some(Instant::now());
            data.state = SessionState::Ready {
                target_mode: output.target_mode,
                mathml: output.mathml,
                latex: output.latex,
                flat_opc: output.flat_opc,
                omml: output.omml,
                emf_path: output.emf_path,
                png_path: output.png_path,
                pptx_path: output.pptx_path,
                width_pt: output.width_pt,
                height_pt: output.height_pt,
                depth_pt: output.depth_pt,
                font_pt: output.font_pt,
            };
            stale
        };
        remove_artifact_paths(stale_paths);
        entry.cond.notify_all();
        Ok(())
    }

    /// Cancel a session, cleaning up temporary artifacts and notifying any waiting long-poll request.
    pub fn cancel_session(&self, id: &str) -> Result<(), &'static str> {
        let entry = {
            let lock = lock_unpoisoned(&self.sessions);
            lock.get(id).cloned().ok_or("session not found")?
        };

        let stale_paths = {
            let mut data = lock_unpoisoned(&entry.data);
            let paths = take_ready_artifacts(&data.state);
            data.ready_at = None;
            data.state = SessionState::Cancelled;
            paths
        };
        remove_artifact_paths(stale_paths);
        entry.cond.notify_all();
        Ok(())
    }

    /// Block the calling thread until the session completes, is cancelled, or the timeout expires.
    pub fn wait_session(&self, id: &str, timeout: Duration) -> Option<SessionState> {
        let entry = {
            let lock = lock_unpoisoned(&self.sessions);
            lock.get(id).cloned()?
        };

        let mut data = lock_unpoisoned(&entry.data);
        let start = Instant::now();

        while matches!(data.state, SessionState::Waiting) {
            let elapsed = start.elapsed();
            if elapsed >= timeout {
                return None; // Timeout
            }
            let remaining = timeout - elapsed;
            let result = entry
                .cond
                .wait_timeout(data, remaining)
                .unwrap_or_else(PoisonError::into_inner);
            data = result.0;
            if result.1.timed_out() && matches!(data.state, SessionState::Waiting) {
                return None;
            }
        }

        Some(data.state.clone())
    }

    /// Remove a session from the manager and delete any tracked temporary preview files.
    pub fn remove_session(&self, id: &str) -> bool {
        let removed = {
            let mut lock = lock_unpoisoned(&self.sessions);
            lock.remove(id)
        };
        if let Some(entry) = removed {
            let paths = {
                let data = lock_unpoisoned(&entry.data);
                take_ready_artifacts(&data.state)
            };
            remove_artifact_paths(paths);
            true
        } else {
            false
        }
    }

    /// Remove a completed or cancelled session upon client acknowledgment.
    ///
    /// Leaves active `Waiting` sessions intact and returns `true` if a completed entry was removed.
    pub(super) fn acknowledge_session(&self, id: &str) -> bool {
        let can_remove = {
            let lock = lock_unpoisoned(&self.sessions);
            let Some(entry) = lock.get(id) else {
                return false;
            };
            let data = lock_unpoisoned(&entry.data);
            !matches!(data.state, SessionState::Waiting)
        };
        if can_remove {
            self.remove_session(id)
        } else {
            false
        }
    }

    /// Periodically clean up expired waiting and completed sessions on conversion traffic.
    pub(super) fn maybe_cleanup_stale(&self, max_age: Duration) {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let last_secs = LAST_SESSION_CLEANUP_SECS.load(Ordering::Relaxed);
        if now_secs.saturating_sub(last_secs) < SNIPPET_SWEEP_INTERVAL_SECS {
            return;
        }
        if LAST_SESSION_CLEANUP_SECS
            .compare_exchange(last_secs, now_secs, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            self.cleanup_stale(max_age);
        }
    }

    /// Clean up sessions older than `max_age` and remove associated temporary `.emf`, `.png`, and `.pptx` files.
    pub fn cleanup_stale(&self, max_age: Duration) {
        let ready_max_age = max_age.min(DEFAULT_READY_SESSION_MAX_AGE);
        let mut stale_paths = Vec::new();
        {
            let mut lock = lock_unpoisoned(&self.sessions);
            evict_expired_locked(&mut lock, max_age, ready_max_age, &mut stale_paths);
        }
        remove_artifact_paths(stale_paths);
        if max_age >= Duration::from_secs(SNIPPET_SWEEP_INTERVAL_SECS) {
            if let Ok(dir) = crate::artifacts::ensure_preview_dir() {
                sweep_stale_snippet_files_in(&dir, max_age);
            }
        }
    }
}

/// Infer session operation (`"insert"` when initial data is empty, else `"edit"`) unless explicitly set.
pub(crate) fn infer_session_operation(explicit: Option<&str>, data_is_empty: bool) -> String {
    if let Some(op) = explicit.map(str::trim).filter(|val| !val.is_empty()) {
        return op.to_owned();
    }
    if data_is_empty {
        "insert".to_owned()
    } else {
        "edit".to_owned()
    }
}

/// Truncate a diagnostic preview string cleanly at a char boundary.
pub(crate) fn truncate_diagnostic_preview(text: &str) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(MAX_DIAGNOSTIC_PREVIEW_CHARS).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

/// Decode `ole_base64`, `emf_base64`, or `wmf_base64` input into a binary payload tuple.
pub(crate) fn decode_diagnostic_binary_payload(
    data: &str,
    format: &str,
) -> Option<(String, Vec<u8>)> {
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return None;
    }
    let filename = match format {
        "ole_base64" => "ole.bin",
        "emf_base64" => "equation.emf",
        "wmf_base64" => "equation.wmf",
        _ => return None,
    };
    eqntide::docx::base64_decode(trimmed).map(|bytes| (filename.to_owned(), bytes))
}

/// Remove expired `eqntide_snippet_*.{emf,png,pptx}` files older than `max_age` inside `dir`.
pub fn sweep_stale_snippet_files_in(dir: &Path, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if !is_snippet_temp_file(&path) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let is_expired = metadata
            .modified()
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|elapsed| elapsed >= max_age);
        if is_expired {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Periodically sweep expired `eqntide_snippet_*.{emf,png,pptx}` files in the preview directory.
pub(crate) fn maybe_sweep_stale_snippets(max_age: Duration) {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let last_secs = LAST_SNIPPET_SWEEP_SECS.load(Ordering::Relaxed);
    if now_secs.saturating_sub(last_secs) < SNIPPET_SWEEP_INTERVAL_SECS {
        return;
    }
    if LAST_SNIPPET_SWEEP_SECS
        .compare_exchange(last_secs, now_secs, Ordering::SeqCst, Ordering::Relaxed)
        .is_ok()
    {
        if let Ok(dir) = crate::artifacts::ensure_preview_dir() {
            sweep_stale_snippet_files_in(&dir, max_age);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_session_entry(
    id: &str,
    initial_mathml: String,
    initial_latex: Option<String>,
    initial_font_pt: Option<f32>,
    target_mode: &str,
    source_app: Option<String>,
    action_id: Option<String>,
    operation: String,
) -> Arc<SessionEntry> {
    Arc::new(SessionEntry {
        data: Mutex::new(SessionData {
            id: id.to_owned(),
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode: if matches!(source_app.as_deref(), Some("wps_slides" | "powerpoint")) {
                "mathtype".to_owned()
            } else {
                target_mode.to_owned()
            },
            source_app,
            action_id,
            operation,
            created_at: Instant::now(),
            ready_at: None,
            state: SessionState::Waiting,
        }),
        cond: Condvar::new(),
    })
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load_default_target_mode() -> String {
    eqntide::config::settings_json_path()
        .map(|path| eqntide::config::load_target_mode_from_settings(&path))
        .unwrap_or_else(|| DEFAULT_TARGET_MODE.to_owned())
}

fn take_ready_artifacts(state: &SessionState) -> Vec<String> {
    let mut paths = Vec::new();
    if let SessionState::Ready {
        emf_path,
        png_path,
        pptx_path,
        ..
    } = state
    {
        if let Some(path) = emf_path {
            paths.push(path.clone());
        }
        if let Some(path) = png_path {
            paths.push(path.clone());
        }
        if let Some(path) = pptx_path {
            paths.push(path.clone());
        }
    }
    paths
}

fn remove_artifact_paths(paths: Vec<String>) {
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

fn is_snippet_temp_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|file_name| file_name.to_str()) else {
        return false;
    };
    name.starts_with(SNIPPET_TEMP_PREFIX)
        && (name.ends_with(".emf") || name.ends_with(".png") || name.ends_with(".pptx"))
}

#[cfg(test)]
mod tests;
