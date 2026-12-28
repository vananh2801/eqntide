use super::*;
use crate::i18n::Language;

fn session_app() -> App {
    let (sender, receiver) = std::sync::mpsc::channel();
    App::from_parts(None, crate::EventSender::new(sender), receiver, vec![])
}

#[test]
fn structured_worker_failures_follow_the_active_language() {
    let mut app = session_app();
    let ctx = egui::Context::default();
    for language in [Language::En, Language::Vi, Language::Ru] {
        app.persisted.language = language;
        assert_eq!(
            app.office.bridge_status.localized(language),
            app.tr(TextKey::SessionBridgeConnecting),
        );

        app.office.loading_session = Some("office-1".into());
        let token_error = StatusMessage::format(
            TextKey::BridgeTokenReadError,
            &[("path", "/tmp/token"), ("err", "permission denied")],
        );
        app.tx
            .send(Event::Session("office-1".into(), Err(token_error)))
            .unwrap();
        app.process_events(&ctx);
        let detail = app.tr_fmt(
            TextKey::BridgeTokenReadError,
            &[("path", "/tmp/token"), ("err", "permission denied")],
        );
        assert_eq!(
            app.status_text(),
            app.tr_fmt(
                TextKey::SessionUnavailable,
                &[("id", "office-1"), ("err", &detail)],
            ),
        );

        let background =
            StatusMessage::with_detail(TextKey::SettingsBackgroundOpenError, "err", "missing.png");
        app.tx
            .send(Event::BackgroundImported(0, Err(background)))
            .unwrap();
        app.process_events(&ctx);
        assert_eq!(
            app.status_text(),
            app.tr_fmt(
                TextKey::SettingsBackgroundOpenError,
                &[("err", "missing.png")]
            ),
        );
    }

    app.persisted.language = Language::Vi;
    assert_eq!(
        app.status_text(),
        app.tr_fmt(
            TextKey::SettingsBackgroundOpenError,
            &[("err", "missing.png")]
        ),
    );
    assert_eq!(
        StatusMessage::from("Could not open background image: missing.png").localized(Language::Vi),
        "Could not open background image: missing.png",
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
        app.office.pending = (format == StandaloneSaveFormat::Mathml).then_some(Intent::Close);
        app.persisted.font_pt += 1.0;
        assert!(app.is_dirty());
        let expected_filter = app.tr(filter);
        app.finish_session_with_dialog(true, |label, ext, name| {
            assert_eq!((label, ext, name), (expected_filter, extension, filename));
            Some(dir.path().join("equation"))
        });
        assert!(app.office.busy);
        let event = app.rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(event, Event::Finished(Ok(()))));
        app.tx.send(event).unwrap();
        app.process_events(&ctx);
        assert!(std::fs::read(dir.path().join(filename))
            .unwrap()
            .starts_with(prefix));
        assert!(!app.is_dirty());
        assert_eq!(
            app.office.close_deadline.is_some(),
            format == StandaloneSaveFormat::Mathml
        );
    }
}

#[test]
fn canceled_or_failed_standalone_export_keeps_dirty_equation() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = session_app();
    assert!(app.load_math("", Some("x"), None));
    app.persisted.font_pt += 1.0;
    app.office.pending = Some(Intent::Close);
    let math = app.document.editor.math();

    app.finish_session_with_dialog(true, |_, _, _| None);
    assert!(!app.office.busy);
    assert!(matches!(app.office.pending, Some(Intent::Close)));

    app.finish_session_with_dialog(true, |_, _, _| Some(dir.path().join("missing/formula")));
    let event = app.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let Event::Finished(Err(message)) = &event else {
        panic!("expected standalone export to fail");
    };
    let message = message.clone();
    app.tx.send(event).unwrap();
    app.process_events(&egui::Context::default());
    assert!(app
        .status_text()
        .contains(&message.localized(app.persisted.language)));
    assert!(!app.office.busy);
    assert!(app.office.pending.is_none());
    assert!(app.office.close_deadline.is_none());
    assert!(app.is_dirty());
    assert_eq!(app.document.editor.math(), math);
}
