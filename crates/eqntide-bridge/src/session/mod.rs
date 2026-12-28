//! Thread-safe session manager with condvar-based long-polling and target mode sync.

mod capacity;
mod tikz;

pub(crate) use tikz::TikzSessionSource;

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
pub enum SessionState {
    /// Waiting for user edits in the editor.
    Waiting,
    /// Equation was updated/inserted by the editor.
    Ready(Box<SessionOutput>),
    /// Session was closed or cancelled by user without saving.
    Cancelled,
}

impl SessionState {
    fn label(&self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Ready(_) => "ready",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Completed editing payloads stored in [`SessionState::Ready`].
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SessionOutput {
    pub target_mode: String,
    pub mathml: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    pub flat_opc: String,
    pub omml: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emf_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pptx_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_pt: Option<f32>,
    /// Editable source of a completed TikZ session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tikz_code: Option<String>,
    /// Source metadata for the resulting Office shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tikz_tag: Option<String>,
}

/// Initial content and correlation metadata for a new editing session.
#[derive(Debug, Default)]
pub struct NewSessionRequest {
    /// Preallocated session ID. Omission allocates a fresh ID.
    pub id: Option<String>,
    /// MathML supplied by the editor or add-in.
    pub initial_mathml: String,
    /// Original LaTeX when available.
    pub initial_latex: Option<String>,
    /// Point size in the source document.
    pub initial_font_pt: Option<f32>,
    /// Insertion target. Omission uses the manager's current target.
    pub target_mode: Option<String>,
    /// Add-in host identifier.
    pub source_app: Option<String>,
    /// Client action that initiated the session.
    pub action_id: Option<String>,
    /// Operation label. Omission infers insert or edit from the initial content.
    pub operation: Option<String>,
}

/// Current status and initial content copied under one session lock.
#[derive(Debug)]
pub struct SessionSnapshot {
    /// Initial MathML from the open request.
    pub initial_mathml: String,
    /// Initial LaTeX when available.
    pub initial_latex: Option<String>,
    /// Equation size from the source document.
    pub initial_font_pt: Option<f32>,
    /// Current insertion target.
    pub target_mode: String,
    /// Current lifecycle state as exposed over HTTP.
    pub state: &'static str,
    /// Originating add-in host.
    pub source_app: Option<String>,
    /// Tracked session operation.
    pub operation: String,
    /// Client action identifier.
    pub action_id: Option<String>,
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
    initial_tikz: Option<Arc<TikzSessionSource>>,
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
    /// Create a new session manager instance, seeding the default target mode from persisted settings.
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

    /// Allocate a fresh session UUID before registering session state.
    pub(super) fn next_session_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// Register a local session, evicting the oldest waiting session if needed.
    pub fn create_session(&self, request: NewSessionRequest) -> String {
        let (id, entry) = self.build_session_entry(request, None);
        self.insert_session_bounded(id, entry, DEFAULT_SESSION_MAX_AGE, true)
            .expect("evicting a session makes room for the new session")
    }

    /// Register an add-in session, rejecting it when all waiting slots are full.
    pub(crate) fn try_create_session(
        &self,
        request: NewSessionRequest,
        max_age: Duration,
    ) -> Result<String, &'static str> {
        let (id, entry) = self.build_session_entry(request, None);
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

    /// Read the initial equation and all status metadata from one session snapshot.
    pub fn snapshot(&self, id: &str) -> Option<SessionSnapshot> {
        self.snapshot_with_tikz(id).map(|(snapshot, _)| snapshot)
    }

    /// Target and lifecycle metadata used by native editors. Existing getters stay compatible.
    pub fn metadata(&self, id: &str) -> Option<(String, &'static str)> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        Some((data.target_mode.clone(), data.state.label()))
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
                ..SessionOutput::default()
            },
        )
    }

    /// Update a session with full dual-mode Office/Slides payloads and notify waiting long-polls.
    pub fn update_session_output(
        &self,
        id: &str,
        output: SessionOutput,
    ) -> Result<(), &'static str> {
        let (entry, stale_paths) = {
            let sessions = lock_unpoisoned(&self.sessions);
            let entry = sessions.get(id).ok_or("session not found")?;
            let mut data = lock_unpoisoned(&entry.data);
            if data.initial_tikz.is_some() {
                if matches!(data.state, SessionState::Cancelled) {
                    return Err("session cancelled");
                }
                if output.target_mode != "tikz" {
                    return Err("session requires TikZ output");
                }
            }
            let mut stale = take_ready_artifacts(&data.state);
            stale.retain(|path| {
                let path_ref = Some(path.as_str());
                path_ref != output.emf_path.as_deref()
                    && path_ref != output.png_path.as_deref()
                    && path_ref != output.pptx_path.as_deref()
            });
            data.target_mode = output.target_mode.clone();
            data.ready_at = Some(Instant::now());
            data.state = SessionState::Ready(Box::new(output));
            (Arc::clone(entry), stale)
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

    fn build_session_entry(
        &self,
        request: NewSessionRequest,
        initial_tikz: Option<Arc<TikzSessionSource>>,
    ) -> (String, Arc<SessionEntry>) {
        let NewSessionRequest {
            id,
            initial_mathml,
            initial_latex,
            initial_font_pt,
            target_mode,
            source_app,
            action_id,
            operation,
        } = request;
        let id = id.unwrap_or_else(Self::next_session_id);
        let target_mode = if initial_tikz.is_some() {
            "tikz".to_owned()
        } else if matches!(source_app.as_deref(), Some("wps_slides" | "powerpoint")) {
            "mathtype".to_owned()
        } else {
            target_mode.unwrap_or_else(|| self.target_mode())
        };
        let operation = operation.unwrap_or_else(|| {
            let is_empty = initial_mathml.trim().is_empty()
                && initial_latex
                    .as_deref()
                    .is_none_or(|latex| latex.trim().is_empty());
            infer_session_operation(None, is_empty)
        });
        let entry = Arc::new(SessionEntry {
            data: Mutex::new(SessionData {
                id: id.clone(),
                initial_mathml,
                initial_latex,
                initial_font_pt,
                target_mode,
                source_app,
                action_id,
                operation,
                created_at: Instant::now(),
                ready_at: None,
                state: SessionState::Waiting,
                initial_tikz,
            }),
            cond: Condvar::new(),
        });
        (id, entry)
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
    crate::text::truncate_chars(text, MAX_DIAGNOSTIC_PREVIEW_CHARS)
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

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load_default_target_mode() -> String {
    eqntide::config::resolve_settings_path_for_read()
        .map(|path| eqntide::config::load_target_mode_from_settings(&path))
        .unwrap_or_else(|| DEFAULT_TARGET_MODE.to_owned())
}

fn take_ready_artifacts(state: &SessionState) -> Vec<String> {
    let SessionState::Ready(output) = state else {
        return Vec::new();
    };
    [&output.emf_path, &output.png_path, &output.pptx_path]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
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
