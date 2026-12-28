use super::*;
use crate::app::AppTab;

const PRERELEASE_LABEL: &str = "Include prerelease updates";

fn draw_about(
    ctx: &egui::Context,
    app: &mut App,
    width: f32,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 1400.0))),
            events,
            ..Default::default()
        },
        |ui| app.draw_about_tab(ui),
    );
    output.textures_delta.clear();
    output
}

#[test]
fn prerelease_checkbox_saves_both_directions_and_invalidates_completed_results_offline() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.preferences.settings_path = Some(path.clone());
    app.navigation.tab = AppTab::About;
    assert!(!app.persisted.include_prerelease_updates);
    for enabled in [true, false] {
        let mut release = eligible_update_release();
        release.version = "1.14.0-beta.10".into();
        app.updates.update_state = UpdateState::Available(release);
        app.updates.update_notice = Some("old notice".into());
        let sequence = app.updates.update_check_seq;
        let _ = draw_about(&ctx, &mut app, 800.0, vec![]);
        let output = draw_about(&ctx, &mut app, 800.0, vec![]);
        let toggle = find_text_center(&output, |text| text == PRERELEASE_LABEL);
        let _ = draw_about(&ctx, &mut app, 800.0, click_events(toggle));
        assert_eq!(app.persisted.include_prerelease_updates, enabled);
        assert_eq!(app.updates.update_state, UpdateState::Idle);
        assert_eq!(app.updates.update_notice, None);
        assert_eq!(app.updates.update_check_seq, sequence + 1);
        let restored = crate::settings::Settings::load_from_path(&path);
        assert_eq!(restored.include_prerelease_updates, enabled);
        app.apply_settings(restored, None);
        let output = draw_about(&ctx, &mut app, 800.0, vec![]);
        let check = find_text_center(&output, |text| text == "Check for updates");
        assert!(find_text_center(&output, |text| text == PRERELEASE_LABEL).y > check.y);
        // A result from the policy preceding the toggle cannot replace Idle.
        app.tx
            .send(Event::UpdateCheck(
                sequence,
                Ok(UpdateCheckOutcome::UpToDate),
            ))
            .unwrap();
        app.process_events(&ctx);
        assert_eq!(app.updates.update_state, UpdateState::Idle);
        assert!(app.rx.try_recv().is_err());
    }
}

#[test]
fn prerelease_checkbox_remains_visible_and_disabled_during_each_busy_state() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let release = eligible_update_release();
    for state in [
        UpdateState::Checking,
        UpdateState::Downloading {
            release: release.clone(),
            progress: crate::update::UpdateProgress {
                downloaded: 0,
                total: None,
            },
        },
        UpdateState::Verifying(release.clone()),
        UpdateState::Installing(release),
    ] {
        app.updates.update_state = state.clone();
        let _ = draw_about(&ctx, &mut app, 800.0, vec![]);
        let output = draw_about(&ctx, &mut app, 800.0, vec![]);
        let toggle = find_text_center(&output, |text| text == PRERELEASE_LABEL);
        let _ = draw_about(&ctx, &mut app, 800.0, click_events(toggle));
        assert!(!app.persisted.include_prerelease_updates);
        assert_eq!(app.updates.update_state, state);
        assert_eq!(app.updates.update_check_seq, 0);
    }
}

#[test]
fn prerelease_checkbox_appears_in_every_completed_state_without_starting_a_worker() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let release = eligible_update_release();
    for state in [
        UpdateState::Idle,
        UpdateState::UpToDate,
        UpdateState::Error("Offline".into()),
        UpdateState::Available(release.clone()),
        UpdateState::ConfirmRestart(release),
    ] {
        app.updates.update_state = state;
        let _ = draw_about(&ctx, &mut app, 800.0, vec![]);
        let output = draw_about(&ctx, &mut app, 800.0, vec![]);
        assert!(all_texts(&output)
            .iter()
            .any(|text| text == PRERELEASE_LABEL));
        assert_eq!(app.updates.update_check_seq, 0);
    }
}

#[test]
fn download_counts_are_megabytes_and_cancel_is_centered_without_a_progress_bar() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut release = eligible_update_release();
    release.version = "1.14.0-beta.10".into();
    for (downloaded, total, expected) in [
        (0, None, "(0.0 MB)"),
        (1024, Some(0), "(0.0 MB)"),
        (512 * 1024, Some(1024 * 1024), "50% (0.5 MB / 1.0 MB)"),
        (12_345_678, None, "(11.8 MB)"),
    ] {
        app.updates.update_state = UpdateState::Downloading {
            release: release.clone(),
            progress: crate::update::UpdateProgress { downloaded, total },
        };
        let _ = draw_about(&ctx, &mut app, 1000.0, vec![]);
        let output = draw_about(&ctx, &mut app, 1000.0, vec![]);
        let label = all_texts(&output)
            .into_iter()
            .find(|text| text.starts_with("Downloading v1.14.0-beta.10"))
            .unwrap();
        assert!(label.contains(expected), "{label}");
        if total.is_none_or(|total| total == 0) {
            assert!(!label.contains('%'));
        }
        let status = find_text_center(&output, |text| text == label);
        let cancel = accessible_button_rect(&output, "Cancel");
        assert!((cancel.center().y - status.y).abs() < 2.0);
        assert!(cancel.center().x > status.x);
        assert!(!output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .any(|(_, node)| node.role() == egui::Role::ProgressIndicator));
    }
    app.updates
        .update_cancel
        .store(false, std::sync::atomic::Ordering::Release);
    let _ = draw_about(&ctx, &mut app, 320.0, vec![]);
    let output = draw_about(&ctx, &mut app, 320.0, vec![]);
    let cancel = accessible_button_rect(&output, "Cancel");
    assert!(cancel.left() >= 0.0 && cancel.right() <= 320.0);
    let status = output.shapes.iter().find(|clipped| matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text().starts_with("Downloading"))).unwrap();
    assert!(status.shape.visual_bounding_rect().right() <= 320.0);
    let _ = draw_about(&ctx, &mut app, 320.0, click_events(cancel.center()));
    assert!(app
        .updates
        .update_cancel
        .load(std::sync::atomic::Ordering::Acquire));
}
