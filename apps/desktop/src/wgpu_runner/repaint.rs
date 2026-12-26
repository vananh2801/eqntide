//! Repaint generation checks retaining egui's valid settling pass.

use std::time::Instant;

/// Keeps OS damage separate from work that requires a UI pass.
#[derive(Default)]
pub(super) struct Schedule {
    deadline: Option<Instant>,
    pending: bool,
}

impl Schedule {
    /// Schedules the earliest requested wakeup.
    pub(super) fn request(&mut self, when: Instant) {
        self.deadline = Some(self.deadline.map_or(when, |old| old.min(when)));
    }

    /// Returns the next event-loop wakeup.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// Consumes due work even if the compositor has withheld an earlier redraw.
    pub(super) fn take_due(&mut self, now: Instant) -> bool {
        self.deadline.take_if(|when| *when <= now).is_some()
    }

    /// Coalesces visible requests. A restored surface may have lost its pending redraw.
    pub(super) fn queue_redraw(&mut self, viewport_dirty: bool) -> bool {
        !std::mem::replace(&mut self.pending, true) || viewport_dirty
    }

    /// Classifies native exposure without cancelling a future visual deadline.
    pub(super) fn begin_redraw(&mut self, now: Instant) -> bool {
        !std::mem::take(&mut self.pending) && !self.take_due(now)
    }

    /// The UI re-evaluates timers and schedules its own next deadline.
    pub(super) fn begin_ui(&mut self) {
        self.deadline = None;
    }
}

/// Returns whether a request still needs its original pass or settling follow-up.
pub(super) fn is_current(current_pass: u64, requested_pass: u64) -> bool {
    current_pass == requested_pass || current_pass == requested_pass.saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use std::sync::{Arc, Mutex};

    #[test]
    fn exposure_preserves_future_work_and_services_due_input() {
        let now = Instant::now();
        let deadline = now + std::time::Duration::from_millis(90);
        let mut schedule = Schedule::default();
        schedule.request(deadline);
        assert!(schedule.begin_redraw(now));
        assert_eq!(schedule.deadline(), Some(deadline));
        assert!(!schedule.begin_redraw(deadline));
        schedule.begin_ui();
        assert_eq!(schedule.deadline(), None);
        schedule.request(deadline);
        schedule.request(now);
        assert!(!schedule.begin_redraw(now));
    }

    #[test]
    fn outstanding_redraw_coalesces_input_but_allows_inactive_logic_and_restore() {
        let now = Instant::now();
        let mut schedule = Schedule::default();
        assert!(schedule.queue_redraw(false));
        schedule.request(now);
        assert!(schedule.take_due(now));
        assert!(!schedule.queue_redraw(false));
        assert_eq!(schedule.deadline(), None);
        assert!(schedule.queue_redraw(true));
        assert!(!schedule.begin_redraw(now));
        schedule.begin_ui();
        assert!(schedule.queue_redraw(false));
    }

    #[test]
    fn completed_passes_retire_old_requests_but_keep_background_work() {
        let ctx = egui::Context::default();
        let requested = ctx.cumulative_pass_nr();
        ctx.request_repaint();
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        assert!(is_current(ctx.cumulative_pass_nr(), requested));
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        assert!(!is_current(ctx.cumulative_pass_nr(), requested));
        let background_pass = ctx.cumulative_pass_nr();
        ctx.request_repaint();
        assert!(is_current(ctx.cumulative_pass_nr(), background_pass));
    }

    #[test]
    fn multipass_layout_keeps_only_unfulfilled_followups() {
        let ctx = egui::Context::default();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let sink = requests.clone();
        ctx.set_request_repaint_callback(move |info| {
            sink.lock().unwrap().push(info.current_cumulative_pass_nr);
        });
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().request_repaint();
            if ui.ctx().current_pass_index() == 0 {
                ui.ctx().request_discard("second layout pass");
            }
        })
        .textures_delta
        .clear();
        let current = ctx.cumulative_pass_nr();
        assert!(current >= 2);
        let requests = requests.lock().unwrap();
        assert!(requests
            .iter()
            .any(|requested| !is_current(current, *requested)));
        assert!(requests
            .iter()
            .any(|requested| is_current(current, *requested)));
    }
}
