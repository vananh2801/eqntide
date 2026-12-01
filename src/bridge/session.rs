//! Thread-safe session manager with condvar-based long-polling and target mode sync.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_TARGET_MODE: &str = "omml";
const SNIPPET_TEMP_PREFIX: &str = "eqntide_snippet_";
const SNIPPET_SWEEP_INTERVAL_SECS: u64 = 60;

static LAST_SNIPPET_SWEEP_SECS: AtomicU64 = AtomicU64::new(0);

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
    pub target_mode: String,
    pub created_at: Instant,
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
        let id = uuid::Uuid::new_v4().to_string();
        let entry = Arc::new(SessionEntry {
            data: Mutex::new(SessionData {
                id: id.clone(),
                initial_mathml,
                initial_latex,
                initial_font_pt,
                target_mode: if matches!(source_app.as_deref(), Some("wps_slides" | "powerpoint")) {
                    "mathtype".to_owned()
                } else {
                    target_mode.to_owned()
                },
                source_app,
                created_at: Instant::now(),
                state: SessionState::Waiting,
            }),
            cond: Condvar::new(),
        });

        let mut lock = lock_unpoisoned(&self.sessions);
        lock.insert(id.clone(), entry);
        id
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

    /// Clean up sessions older than `max_age` and remove associated temporary `.emf`, `.png`, and `.pptx` files.
    pub fn cleanup_stale(&self, max_age: Duration) {
        let mut stale_paths = Vec::new();
        {
            let mut lock = lock_unpoisoned(&self.sessions);
            lock.retain(|_, entry| {
                let data = lock_unpoisoned(&entry.data);
                if data.created_at.elapsed() < max_age {
                    true
                } else {
                    stale_paths.extend(take_ready_artifacts(&data.state));
                    false
                }
            });
        }
        remove_artifact_paths(stale_paths);
        if max_age >= Duration::from_secs(SNIPPET_SWEEP_INTERVAL_SECS) {
            sweep_stale_snippet_files_in(&std::env::temp_dir(), max_age);
        }
    }
}

/// Read the persisted `"target"` field from `settings.json`, falling back to `"omml"`.
pub(crate) fn load_target_mode_from_settings(path: &Path) -> String {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return DEFAULT_TARGET_MODE.to_owned();
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return DEFAULT_TARGET_MODE.to_owned();
    };
    match parsed.get("target").and_then(|value| value.as_str()) {
        Some("mathtype") => "mathtype".to_owned(),
        _ => DEFAULT_TARGET_MODE.to_owned(),
    }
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

/// Periodically sweep expired `eqntide_snippet_*.{emf,png,pptx}` files in `std::env::temp_dir()`.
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
        sweep_stale_snippet_files_in(&std::env::temp_dir(), max_age);
    }
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load_default_target_mode() -> String {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|dirs| load_target_mode_from_settings(&dirs.config_dir().join("settings.json")))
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
mod tests {
    use super::*;

    #[test]
    fn poisoned_sessions_map_recovers_across_all_operations() {
        let mgr = SessionManager::new();
        let pre_id = mgr.create_session("<math/>".into(), Some("x".into()), Some(12.0));

        // Poison the outer sessions mutex.
        let sessions_arc = Arc::clone(&mgr.sessions);
        let _ = std::thread::spawn(move || {
            let _guard = sessions_arc.lock().unwrap();
            panic!("intentional poison of sessions map");
        })
        .join();
        assert!(mgr.sessions.is_poisoned());

        let new_id = mgr.create_session_with_target(
            "<math><mi>y</mi></math>".into(),
            Some("y".into()),
            Some(11.0),
            "mathtype",
        );
        assert!(mgr.get_latest_session_id().is_some());
        assert_eq!(mgr.get_initial_mathml(&pre_id).as_deref(), Some("<math/>"));
        assert_eq!(
            mgr.get_session(&new_id),
            Some((
                "<math><mi>y</mi></math>".into(),
                Some("y".into()),
                Some(11.0)
            ))
        );
        assert_eq!(mgr.metadata(&new_id), Some(("mathtype".into(), "waiting")));
        assert!(mgr
            .update_session(
                &pre_id,
                "<math/>".into(),
                "opc".into(),
                "<omml/>".into(),
                None,
                None,
                None,
                None,
                None,
            )
            .is_ok());
        assert!(matches!(
            mgr.wait_session(&pre_id, Duration::from_millis(50)),
            Some(SessionState::Ready { .. })
        ));
        assert!(mgr.cancel_session(&new_id).is_ok());
        assert!(matches!(
            mgr.wait_session(&new_id, Duration::from_millis(50)),
            Some(SessionState::Cancelled)
        ));
        assert!(mgr.remove_session(&pre_id));
        mgr.cleanup_stale(Duration::from_secs(60));
    }

    #[test]
    fn poisoned_session_entry_data_recovers_and_cleans_emf() {
        let mgr = SessionManager::new();
        let id = mgr.create_session("<math><mi>z</mi></math>".into(), None, None);

        let entry = {
            let lock = lock_unpoisoned(&mgr.sessions);
            Arc::clone(lock.get(&id).unwrap())
        };

        // Poison the inner SessionEntry.data mutex.
        let _ = std::thread::spawn(move || {
            let _guard = entry.data.lock().unwrap();
            panic!("intentional poison of session entry data");
        })
        .join();

        assert_eq!(mgr.get_latest_session_id().as_deref(), Some(id.as_str()));
        assert_eq!(
            mgr.get_initial_mathml(&id).as_deref(),
            Some("<math><mi>z</mi></math>")
        );
        assert_eq!(
            mgr.get_session(&id),
            Some(("<math><mi>z</mi></math>".into(), None, None))
        );
        assert_eq!(mgr.metadata(&id), Some(("omml".into(), "waiting")));

        // Wait should time out cleanly even on a poisoned mutex.
        assert!(mgr.wait_session(&id, Duration::from_millis(10)).is_none());

        let emf_path =
            std::env::temp_dir().join(format!("eqntide-poison-test-{}.emf", uuid::Uuid::new_v4()));
        std::fs::write(&emf_path, b"emf").unwrap();

        assert!(mgr
            .update_session(
                &id,
                "<math/>".into(),
                "opc".into(),
                "<omml/>".into(),
                Some(emf_path.to_string_lossy().into_owned()),
                None,
                None,
                None,
                None,
            )
            .is_ok());
        assert!(matches!(
            mgr.wait_session(&id, Duration::from_millis(10)),
            Some(SessionState::Ready { .. })
        ));

        // cleanup_stale(ZERO) evicts the poisoned entry and removes its EMF file.
        std::thread::sleep(Duration::from_millis(2));
        mgr.cleanup_stale(Duration::ZERO);
        assert!(!emf_path.exists());
        assert!(mgr.get_session(&id).is_none());
        assert!(!mgr.remove_session(&id));

        // Also test cancel_session on an entry poisoned while Ready.
        let id2 = mgr.create_session("<math/>".into(), None, None);
        let emf2 = std::env::temp_dir().join(format!(
            "eqntide-poison-cancel-{}.emf",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&emf2, b"emf2").unwrap();
        mgr.update_session(
            &id2,
            "<math/>".into(),
            "opc".into(),
            "<omml/>".into(),
            Some(emf2.to_string_lossy().into_owned()),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let entry2 = {
            let lock = lock_unpoisoned(&mgr.sessions);
            Arc::clone(lock.get(&id2).unwrap())
        };
        let _ = std::thread::spawn(move || {
            let _guard = entry2.data.lock().unwrap();
            panic!("intentional poison before cancel");
        })
        .join();
        assert!(mgr.cancel_session(&id2).is_ok());
        assert!(!emf2.exists());
        assert!(mgr.remove_session(&id2));
    }
}
