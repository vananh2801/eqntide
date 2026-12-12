//! Session admission and eviction under the session-table lock.

use super::{
    lock_unpoisoned, remove_artifact_paths, take_ready_artifacts, SessionEntry, SessionManager,
    SessionState, DEFAULT_READY_SESSION_MAX_AGE, MAX_SESSIONS,
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

impl SessionManager {
    /// Check capacity after stale sessions have been collected.
    pub(crate) fn has_open_capacity(&self) -> bool {
        let sessions = lock_unpoisoned(&self.sessions);
        sessions.len() < MAX_SESSIONS
            || sessions
                .values()
                .any(|entry| !matches!(lock_unpoisoned(&entry.data).state, SessionState::Waiting))
    }

    /// Admit a session and clean up artifacts from evicted entries.
    pub(super) fn insert_session_bounded(
        &self,
        id: String,
        entry: Arc<SessionEntry>,
        max_age: Duration,
        evict_waiting_when_full: bool,
    ) -> Result<String, &'static str> {
        let mut evicted_paths = Vec::new();
        let ready_max_age = max_age.min(DEFAULT_READY_SESSION_MAX_AGE);
        let inserted = {
            let mut lock = lock_unpoisoned(&self.sessions);
            if !lock.contains_key(&id) && lock.len() >= MAX_SESSIONS {
                evict_expired_locked(&mut lock, max_age, ready_max_age, &mut evicted_paths);
                while lock.len() >= MAX_SESSIONS {
                    if !evict_oldest_locked(&mut lock, false, &mut evicted_paths) {
                        break;
                    }
                }
                if lock.len() >= MAX_SESSIONS && evict_waiting_when_full {
                    while lock.len() >= MAX_SESSIONS {
                        if !evict_oldest_locked(&mut lock, true, &mut evicted_paths) {
                            break;
                        }
                    }
                }
            }
            if !lock.contains_key(&id) && lock.len() >= MAX_SESSIONS {
                false
            } else {
                lock.insert(id.clone(), entry);
                true
            }
        };
        remove_artifact_paths(evicted_paths);
        if inserted {
            Ok(id)
        } else {
            Err("too many active sessions")
        }
    }
}

/// Collect expired sessions and their artifact paths while holding the table lock.
pub(super) fn evict_expired_locked(
    sessions: &mut HashMap<String, Arc<SessionEntry>>,
    max_age: Duration,
    ready_max_age: Duration,
    stale_paths: &mut Vec<String>,
) {
    sessions.retain(|_, entry| {
        let data = lock_unpoisoned(&entry.data);
        let expired = match &data.state {
            SessionState::Ready { .. } => {
                data.ready_at.unwrap_or(data.created_at).elapsed() >= ready_max_age
            }
            _ => data.created_at.elapsed() >= max_age,
        };
        if !expired {
            true
        } else {
            stale_paths.extend(take_ready_artifacts(&data.state));
            false
        }
    });
}

fn evict_oldest_locked(
    sessions: &mut HashMap<String, Arc<SessionEntry>>,
    include_waiting: bool,
    evicted_paths: &mut Vec<String>,
) -> bool {
    let mut candidate: Option<(String, Instant)> = None;
    for (id, entry) in sessions.iter() {
        let data = lock_unpoisoned(&entry.data);
        let eligible = include_waiting || !matches!(data.state, SessionState::Waiting);
        if eligible
            && candidate
                .as_ref()
                .is_none_or(|(_, timestamp)| data.created_at < *timestamp)
        {
            candidate = Some((id.clone(), data.created_at));
        }
    }
    let Some((evict_id, _)) = candidate else {
        return false;
    };
    if let Some(entry) = sessions.remove(&evict_id) {
        let data = lock_unpoisoned(&entry.data);
        evicted_paths.extend(take_ready_artifacts(&data.state));
        return true;
    }
    false
}
