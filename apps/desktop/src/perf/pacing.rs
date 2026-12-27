//! Native repaint pacing and physical pointer-motion filtering.

use super::{
    CURSOR_JITTER_SQ_THRESHOLD, MIN_REFRESH_MILLIHERTZ, MONITOR_RECHECK_INTERVAL,
    SYNTHETIC_ORIGIN_DIST_SQ,
};
use eframe::egui;
use std::time::{Duration, Instant};

/// Animation samples belong to the pass that produced them. Native input and
/// independent deadlines always use the ordinary, earliest-wins schedule.
#[derive(Default)]
pub(crate) struct ScrollAnimation {
    refresh: Option<(Instant, Option<Duration>)>,
    sample: Option<(u64, Instant, Instant)>,
}

impl ScrollAnimation {
    /// Clears the cached monitor refresh interval so the next active scroll queries it again.
    pub(crate) fn invalidate_monitor(&mut self) {
        self.refresh = None;
    }

    /// Records the scroll pass timestamp and schedules the next frame sample if scrolling.
    pub(crate) fn record(
        &mut self,
        pass: u64,
        start: Instant,
        moving: bool,
        monitor: impl FnOnce() -> Option<u32>,
    ) {
        self.sample = None;
        if !moving {
            return;
        }
        // Monitor enumeration can make a synchronous OS call.
        if self
            .refresh
            .is_none_or(|(checked, _)| start.duration_since(checked) >= MONITOR_RECHECK_INTERVAL)
        {
            let interval = monitor()
                .filter(|rate| *rate >= MIN_REFRESH_MILLIHERTZ)
                .map(|rate| Duration::from_secs_f64(1000.0 / f64::from(rate)));
            self.refresh = Some((start, interval));
        }
        if let Some((_, Some(interval))) = self.refresh {
            self.sample = Some((pass, start, start + interval));
        }
    }

    /// Aligns an immediate scroll repaint request to the recorded display cadence for `pass`.
    pub(crate) fn wake(&self, pass: u64, when: Instant, immediate: bool) -> Instant {
        if let Some((owner, start, next)) = self.sample {
            if immediate && owner == pass && when >= start {
                return next.max(when);
            }
        }
        when
    }
}

/// Keeps OS damage separate from work that requires a UI pass.
#[derive(Default)]
pub(crate) struct Schedule {
    deadline: Option<Instant>,
    pending: bool,
}

impl Schedule {
    /// Schedules the earliest requested wakeup.
    pub(crate) fn request(&mut self, when: Instant) {
        self.deadline = Some(self.deadline.map_or(when, |old| old.min(when)));
    }

    /// Returns the next event-loop wakeup.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// Consumes due work even if the compositor has withheld an earlier redraw.
    pub(crate) fn take_due(&mut self, now: Instant) -> bool {
        self.deadline.take_if(|when| *when <= now).is_some()
    }

    /// Coalesces visible requests. A restored surface may have lost its pending redraw.
    pub(crate) fn queue_redraw(&mut self, viewport_dirty: bool) -> bool {
        !std::mem::replace(&mut self.pending, true) || viewport_dirty
    }

    /// Classifies native exposure without cancelling a future visual deadline.
    pub(crate) fn begin_redraw(&mut self, now: Instant) -> bool {
        !std::mem::take(&mut self.pending) && !self.take_due(now)
    }

    /// The UI re-evaluates timers and schedules its own next deadline.
    pub(crate) fn begin_ui(&mut self) {
        self.deadline = None;
    }
}

/// Check before widgets consume the delta. Edits, zoom and drags keep their own timing.
pub(crate) fn scroll_only(input: &egui::InputState) -> bool {
    input.is_scrolling()
        && input.smooth_scroll_delta() != egui::Vec2::ZERO
        && !input.pointer.any_down()
        && !input.modifiers.command
        && !input.modifiers.ctrl
        && input
            .events
            .iter()
            .all(|event| matches!(event, egui::Event::MouseWheel { .. }))
}

/// Returns whether a request still needs its original pass or settling follow-up.
pub(crate) fn is_current(current_pass: u64, requested_pass: u64) -> bool {
    current_pass == requested_pass || current_pass == requested_pass.saturating_add(1)
}

/// Detects origin jumps such as the synthetic move winit posts on title-bar clicks.
pub(crate) fn is_synthetic_origin_move(
    [x, y]: [f64; 2],
    cursor_in_window: bool,
    previous: Option<[f64; 2]>,
) -> bool {
    x == 0.0
        && y == 0.0
        && (!cursor_in_window
            || previous.is_none_or(|[px, py]| px * px + py * py > SYNTHETIC_ORIGIN_DIST_SQ))
}

/// Returns whether movement since the last accepted position is below the jitter threshold.
pub(crate) fn is_cursor_jitter([x, y]: [f64; 2], previous: Option<[f64; 2]>) -> bool {
    previous.is_some_and(|[px, py]| {
        let dx = x - px;
        let dy = y - py;
        dx * dx + dy * dy < CURSOR_JITTER_SQ_THRESHOLD
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn scroll_samples_follow_the_current_display_and_include_render_time() {
        let start = Instant::now();
        let mut animation = ScrollAnimation::default();
        for (rate, nanos) in [
            (60_000, 16_666_667),
            (120_000, 8_333_333),
            (144_000, 6_944_444),
        ] {
            animation.invalidate_monitor();
            animation.record(8, start, true, || Some(rate));
            let due = start + Duration::from_nanos(nanos);
            assert_eq!(
                animation.wake(8, start + Duration::from_millis(2), true),
                due
            );
            let late = due + Duration::from_millis(2);
            assert_eq!(animation.wake(8, late, true), late);
        }
    }

    #[test]
    fn scroll_does_not_displace_exposure_edits_or_an_earlier_timer() {
        let start = Instant::now();
        let mut animation = ScrollAnimation::default();
        animation.record(8, start, true, || Some(60_000));
        let mut schedule = Schedule::default();
        schedule.request(animation.wake(8, start, true));
        let timer = start + Duration::from_millis(3);
        schedule.request(animation.wake(8, timer, false));
        assert!(schedule.begin_redraw(start));
        assert_eq!(schedule.deadline(), Some(timer));
        schedule.request(animation.wake(9, start, true));
        assert!(schedule.take_due(start));
        animation.record(9, start, false, || unreachable!());
        assert_eq!(animation.wake(9, start, true), start);
    }

    #[test]
    fn missing_refresh_keeps_immediate_requests_and_rechecks_after_a_second() {
        let start = Instant::now();
        let mut animation = ScrollAnimation::default();
        animation.record(1, start, true, || None);
        assert_eq!(animation.wake(1, start, true), start);
        animation.record(2, start, true, || unreachable!());
        assert_eq!(animation.wake(2, start, true), start);
        let later = start + Duration::from_secs(1);
        animation.record(3, later, true, || Some(120_000));
        assert!(animation.wake(3, later, true) > later);
    }

    #[test]
    fn wheel_with_concurrent_edit_or_pointer_motion_is_not_animation_only() {
        for event in [
            None,
            Some(egui::Event::Text("x".into())),
            Some(egui::Event::PointerMoved(egui::pos2(22.0, 15.0))),
        ] {
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            };
            let alone = event.is_none();
            let input = egui::RawInput {
                events: std::iter::once(wheel).chain(event).collect(),
                ..Default::default()
            };
            egui::Context::default()
                .run_ui(input, |ui| {
                    assert_eq!(ui.input(scroll_only), alone);
                })
                .textures_delta
                .clear();
        }
    }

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

    #[test]
    fn pointer_filters_drop_synthetic_origin_jumps_and_subpixel_jitter() {
        assert!(is_synthetic_origin_move(
            [0.0, 0.0],
            false,
            Some([4.0, 4.0])
        ));
        assert!(is_synthetic_origin_move([0.0, 0.0], true, None));
        assert!(is_synthetic_origin_move(
            [0.0, 0.0],
            true,
            Some([20.0, 0.0])
        ));
        assert!(!is_synthetic_origin_move(
            [0.0, 0.0],
            true,
            Some([4.0, 4.0])
        ));
        assert!(!is_synthetic_origin_move([1.0, 0.0], false, None));

        assert!(is_cursor_jitter([10.2, 20.2], Some([10.0, 20.0])));
        assert!(!is_cursor_jitter([10.5, 20.0], Some([10.0, 20.0])));
        assert!(!is_cursor_jitter([10.0, 20.0], None));
    }
}
