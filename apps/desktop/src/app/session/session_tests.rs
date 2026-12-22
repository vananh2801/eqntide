use super::*;
use crate::i18n::Language;

fn session_app() -> App {
    let (sender, receiver) = std::sync::mpsc::channel();
    App::from_parts(None, crate::EventSender::new(sender), receiver, vec![])
}

#[test]
fn standard_bridge_status_tracks_language_changes() {
    let mut app = session_app();
    app.language = Language::Vi;
    app.refresh_bridge_status_language();
    assert_eq!(app.bridge_status, app.tr(TextKey::SessionBridgeConnecting));
    app.bridge_ready = true;
    app.refresh_bridge_status_language();
    assert_eq!(app.bridge_status, app.tr(TextKey::SessionBridgeExternal));
    app.language = Language::En;
    app.refresh_bridge_status_language();
    assert_eq!(app.bridge_status, app.tr(TextKey::SessionBridgeExternal));
    app.bridge_ready = false;
    app.bridge_status = "Custom bridge failure".into();
    app.refresh_bridge_status_language();
    assert_eq!(app.bridge_status, "Custom bridge failure");
}

#[test]
fn worker_messages_translate_known_wrappers_and_preserve_details() {
    let mut app = session_app();
    app.language = Language::Vi;
    assert_eq!(
        app.localize_status_message("Cannot pin selection: Select a non-empty LaTeX formula."),
        app.tr_fmt(
            TextKey::PinsCannotPin,
            &[("error", app.tr(TextKey::PinsEmptySelection))]
        ),
    );
    assert_eq!(
        app.localize_status_message("Could not open background image: missing.png"),
        app.tr_fmt(
            TextKey::SettingsBackgroundOpenError,
            &[("err", "missing.png")]
        ),
    );
    assert_eq!(
        app.localize_status_message("Failed to read bridge token '/tmp/token': permission denied"),
        app.tr_fmt(
            TextKey::BridgeTokenReadError,
            &[("path", "/tmp/token"), ("err", "permission denied")]
        ),
    );
    assert_eq!(
        app.localize_status_message("Unknown worker failure"),
        "Unknown worker failure"
    );
}

#[test]
fn standalone_dialog_uses_active_format_and_success_completes_pending_close() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = session_app();
    assert!(app.load_math("", Some("x"), None));

    for (format, filter, extension, filename, prefix) in [
        (
            StandaloneSaveFormat::Png,
            TextKey::SessionPngFilter,
            "png",
            "equation.png",
            b"\x89PNG".as_slice(),
        ),
        (
            StandaloneSaveFormat::Emf,
            TextKey::SessionEmfFilter,
            "emf",
            "equation.emf",
            b"\x01\0\0\0".as_slice(),
        ),
        (
            StandaloneSaveFormat::Mathml,
            TextKey::SessionMathmlFilter,
            "mathml",
            "equation.mathml",
            b"<math".as_slice(),
        ),
    ] {
        app.persisted.save_format = format;
        app.pending = (format == StandaloneSaveFormat::Mathml).then_some(Intent::Close);
        app.font_pt += 1.0;
        assert!(app.is_dirty());
        let expected_filter = app.tr(filter);
        app.finish_session_with_dialog(true, |label, ext, name| {
            assert_eq!((label, ext, name), (expected_filter, extension, filename));
            Some(dir.path().join("equation"))
        });
        assert!(app.busy);
        let event = app.rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(event, Event::Finished(Ok(()))));
        app.tx.send(event).unwrap();
        app.process_events(&ctx);
        assert!(std::fs::read(dir.path().join(filename))
            .unwrap()
            .starts_with(prefix));
        assert!(!app.is_dirty());
        assert_eq!(
            app.close_deadline.is_some(),
            format == StandaloneSaveFormat::Mathml
        );
    }
}

#[test]
fn canceled_or_failed_standalone_export_keeps_dirty_equation() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = session_app();
    assert!(app.load_math("", Some("x"), None));
    app.font_pt += 1.0;
    app.pending = Some(Intent::Close);
    let math = app.editor.math();

    app.finish_session_with_dialog(true, |_, _, _| None);
    assert!(!app.busy);
    assert!(matches!(app.pending, Some(Intent::Close)));

    app.finish_session_with_dialog(true, |_, _, _| Some(dir.path().join("missing/formula")));
    let event = app.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let Event::Finished(Err(message)) = &event else {
        panic!("expected standalone export to fail");
    };
    let message = message.clone();
    app.tx.send(event).unwrap();
    app.process_events(&egui::Context::default());
    assert!(app.status.contains(&message));
    assert!(!app.busy);
    assert!(app.pending.is_none());
    assert!(app.close_deadline.is_none());
    assert!(app.is_dirty());
    assert_eq!(app.editor.math(), math);
}
