//! Repaint generation checks retaining egui's valid settling pass.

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
