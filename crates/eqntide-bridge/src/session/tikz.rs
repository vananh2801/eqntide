//! Initial diagram data and admission for TikZ editing sessions.

use std::sync::Arc;
use std::time::Duration;

use eqntide::tikz::TikzSourceMetadata;

use super::{lock_unpoisoned, NewSessionRequest, SessionManager, SessionSnapshot};

/// Editable source and optional original PNG from a TikZ session open.
#[derive(Debug)]
pub(crate) struct TikzSessionSource {
    /// Initial source and rendering settings.
    pub metadata: TikzSourceMetadata,
    /// Office placement width in points, independent of the PNG resolution.
    pub width_pt: Option<f32>,
    /// Base64 representation of the original PNG.
    pub preview_png_base64: Option<String>,
}

impl SessionManager {
    /// Admit an add-in TikZ session subject to the same capacity limit as equations.
    pub(crate) fn try_create_tikz_session(
        &self,
        request: NewSessionRequest,
        source: Arc<TikzSessionSource>,
        max_age: Duration,
    ) -> Result<String, &'static str> {
        let (id, entry) = self.build_session_entry(request, Some(source));
        self.insert_session_bounded(id, entry, max_age, false)
    }

    /// Fetch the initial diagram for a TikZ session.
    pub(crate) fn tikz_source(&self, id: &str) -> Option<Arc<TikzSessionSource>> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        data.initial_tikz.clone()
    }

    /// Read status and the optional initial diagram under the same session lock.
    pub(crate) fn snapshot_with_tikz(
        &self,
        id: &str,
    ) -> Option<(SessionSnapshot, Option<Arc<TikzSessionSource>>)> {
        let sessions = lock_unpoisoned(&self.sessions);
        let entry = sessions.get(id)?;
        let data = lock_unpoisoned(&entry.data);
        let snapshot = SessionSnapshot {
            initial_mathml: data.initial_mathml.clone(),
            initial_latex: data.initial_latex.clone(),
            initial_font_pt: data.initial_font_pt,
            target_mode: data.target_mode.clone(),
            state: data.state.label(),
            source_app: data.source_app.clone(),
            operation: data.operation.clone(),
            action_id: data.action_id.clone(),
        };
        Some((snapshot, data.initial_tikz.clone()))
    }
}
