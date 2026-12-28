//! Unit tests for session lifecycle, cleanup, and diagnostic event reporting.

use super::*;

#[test]
fn poisoned_sessions_map_recovers_across_all_operations() {
    let mgr = SessionManager::new();
    let pre_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math/>".into(),
        initial_latex: Some("x".into()),
        initial_font_pt: Some(12.0),
        ..NewSessionRequest::default()
    });

    // Poison the outer sessions mutex.
    let sessions_arc = Arc::clone(&mgr.sessions);
    let _ = std::thread::spawn(move || {
        let _guard = sessions_arc.lock().unwrap();
        panic!("intentional poison of sessions map");
    })
    .join();
    assert!(mgr.sessions.is_poisoned());

    let new_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>y</mi></math>".into(),
        initial_latex: Some("y".into()),
        initial_font_pt: Some(11.0),
        target_mode: Some("mathtype".into()),
        ..NewSessionRequest::default()
    });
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
        Some(SessionState::Ready(_))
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
    let id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>z</mi></math>".into(),
        ..NewSessionRequest::default()
    });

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
        Some(SessionState::Ready(_))
    ));

    // cleanup_stale(ZERO) evicts the poisoned entry and removes its EMF file.
    std::thread::sleep(Duration::from_millis(2));
    mgr.cleanup_stale(Duration::ZERO);
    assert!(!emf_path.exists());
    assert!(mgr.get_session(&id).is_none());
    assert!(!mgr.remove_session(&id));

    // Also test cancel_session on an entry poisoned while Ready.
    let id2 = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math/>".into(),
        ..NewSessionRequest::default()
    });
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

#[test]
fn session_operation_inferred_and_tracked_across_lifecycle() {
    assert_eq!(infer_session_operation(None, true), "insert");
    assert_eq!(infer_session_operation(None, false), "edit");
    assert_eq!(infer_session_operation(Some("   "), true), "insert");
    assert_eq!(infer_session_operation(Some("  edit  "), true), "edit");
    assert_eq!(infer_session_operation(Some("insert"), false), "insert");

    let mgr = SessionManager::new();
    let insert_id = mgr.create_session(NewSessionRequest {
        initial_font_pt: Some(12.0),
        target_mode: Some("mathtype".into()),
        source_app: Some("word".into()),
        ..NewSessionRequest::default()
    });
    assert_eq!(mgr.operation(&insert_id).as_deref(), Some("insert"));
    assert_eq!(mgr.action_id(&insert_id), None);

    let edit_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>x</mi></math>".into(),
        initial_latex: Some("x".into()),
        initial_font_pt: Some(12.0),
        target_mode: Some("mathtype".into()),
        source_app: Some("wps_writer".into()),
        ..NewSessionRequest::default()
    });
    assert_eq!(mgr.operation(&edit_id).as_deref(), Some("edit"));

    let ctx_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>y</mi></math>".into(),
        initial_latex: Some("y".into()),
        initial_font_pt: Some(14.0),
        target_mode: Some("mathtype".into()),
        source_app: Some("powerpoint".into()),
        action_id: Some("act-open-1".into()),
        operation: Some("edit".into()),
        ..NewSessionRequest::default()
    });
    assert_eq!(mgr.action_id(&ctx_id).as_deref(), Some("act-open-1"));
    assert_eq!(mgr.operation(&ctx_id).as_deref(), Some("edit"));

    // Blank metadata updates preserve existing values; non-empty values update cleanly.
    mgr.update_session_metadata(&ctx_id, Some("   "), None);
    assert_eq!(mgr.action_id(&ctx_id).as_deref(), Some("act-open-1"));
    assert_eq!(mgr.operation(&ctx_id).as_deref(), Some("edit"));

    mgr.update_session_metadata(&ctx_id, Some("act-upd-2"), Some("insert"));
    assert_eq!(mgr.action_id(&ctx_id).as_deref(), Some("act-upd-2"));
    assert_eq!(mgr.operation(&ctx_id).as_deref(), Some("insert"));
}

#[test]
fn diagnostic_hook_receives_emitted_events_and_truncates_preview() {
    let mgr = SessionManager::new();
    let captured = Arc::new(Mutex::new(Vec::<DiagnosticEvent>::new()));
    let captured_clone = Arc::clone(&captured);
    mgr.set_diagnostic_hook(Some(Arc::new(move |event| {
        lock_unpoisoned(&captured_clone).push(event.clone());
    })));

    let sample = DiagnosticEvent {
        source: "client".into(),
        action_id: Some("act-diag-1".into()),
        session_id: Some("sid-1".into()),
        source_app: Some("word".into()),
        operation: Some("toggle_tex".into()),
        stage: "dom_insert".into(),
        status: None,
        message: "COM failure".into(),
        context_preview: Some("preview".into()),
    };
    mgr.emit_diagnostic(sample.clone());
    assert_eq!(lock_unpoisoned(&captured).as_slice(), &[sample]);

    // Clearing the hook stops further deliveries.
    mgr.set_diagnostic_hook(None);
    mgr.emit_diagnostic(DiagnosticEvent {
        source: "server".into(),
        action_id: None,
        session_id: None,
        source_app: None,
        operation: None,
        stage: "convert_snippet".into(),
        status: Some(500),
        message: "internal".into(),
        context_preview: None,
    });
    assert_eq!(lock_unpoisoned(&captured).len(), 1);

    // Multi-byte UTF-8 preview truncates cleanly on a char boundary.
    let long_viet = "á".repeat(MAX_DIAGNOSTIC_PREVIEW_CHARS + 50);
    let truncated = truncate_diagnostic_preview(&long_viet);
    assert!(truncated.ends_with("..."));
    assert_eq!(truncated.chars().count(), MAX_DIAGNOSTIC_PREVIEW_CHARS + 3);
}

#[test]
fn protocol_dtos_stay_backward_compatible_with_legacy_json() {
    use super::super::protocol::{
        ConvertSnippetBatchItem, ConvertSnippetRequest, ConvertSnippetsRequest, SessionOpenRequest,
        SessionUpdateRequest,
    };

    let legacy_open: SessionOpenRequest =
        serde_json::from_str(r#"{"data":"<math><mi>x</mi></math>","format":"mathml"}"#)
            .expect("legacy SessionOpenRequest");
    assert_eq!(legacy_open.action_id, None);
    assert_eq!(legacy_open.source_app, None);
    assert_eq!(legacy_open.operation, None);
    assert_eq!(legacy_open.target_mode, "omml");

    let legacy_update: SessionUpdateRequest =
        serde_json::from_str(r#"{"mathml":"<math><mi>y</mi></math>"}"#)
            .expect("legacy SessionUpdateRequest");
    assert_eq!(legacy_update.action_id, None);
    assert_eq!(legacy_update.source_app, None);
    assert_eq!(legacy_update.operation, None);
    assert_eq!(legacy_update.target_mode, "omml");
    assert_eq!(legacy_update.symbol_notation, None);
    assert!((legacy_update.font_pt - 12.0).abs() < f32::EPSILON);

    let legacy_snippet: ConvertSnippetRequest =
        serde_json::from_str(r#"{"data":"x+1"}"#).expect("legacy ConvertSnippetRequest");
    assert_eq!(legacy_snippet.action_id, None);
    assert_eq!(legacy_snippet.source_app, None);
    assert_eq!(legacy_snippet.operation, None);
    assert_eq!(legacy_snippet.from, "auto");
    assert_eq!(legacy_snippet.to, "omml");
    assert_eq!(legacy_snippet.symbol_notation, None);
    assert!((legacy_snippet.font_pt - 12.0).abs() < f32::EPSILON);

    let batch: ConvertSnippetsRequest = serde_json::from_str(r#"{"items":[{"data":"x+1"}]}"#)
        .expect("minimal ConvertSnippetsRequest");
    assert_eq!(batch.action_id, None);
    assert_eq!(batch.items.len(), 1);
    let item: &ConvertSnippetBatchItem = &batch.items[0];
    assert_eq!(item.id, None);
    assert_eq!(item.from, "auto");
    assert_eq!(item.to, "omml");
    assert_eq!(item.symbol_notation, None);
    assert!((item.font_pt - 12.0).abs() < f32::EPSILON);
}

#[test]
fn session_capacity_evicts_expired_and_completed_before_rejecting_waiting() {
    let mgr = SessionManager::new();
    let mut ids = Vec::with_capacity(MAX_SESSIONS);
    for _ in 0..MAX_SESSIONS {
        ids.push(mgr.create_session(NewSessionRequest {
            initial_mathml: "<math/>".into(),
            ..NewSessionRequest::default()
        }));
    }
    assert_eq!(mgr.session_count(), MAX_SESSIONS);

    // When all MAX_SESSIONS entries are active Waiting sessions, try_create rejects.
    let overflow = mgr.try_create_session(
        NewSessionRequest {
            id: Some(SessionManager::next_session_id()),
            initial_mathml: "<math/>".into(),
            target_mode: Some("omml".into()),
            operation: Some("insert".into()),
            ..NewSessionRequest::default()
        },
        Duration::from_secs(3600),
    );
    assert!(overflow.is_err());
    assert_eq!(mgr.session_count(), MAX_SESSIONS);

    // Completing the oldest session with an artifact lets a new session evict it and clean its file.
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let emf_path = temp_dir.path().join("evicted.emf");
    std::fs::write(&emf_path, b"emf").expect("write emf");
    mgr.update_session(
        &ids[0],
        "<math/>".into(),
        "opc".into(),
        "<omml/>".into(),
        Some(emf_path.to_string_lossy().into_owned()),
        None,
        None,
        None,
        None,
    )
    .expect("mark first session ready");

    let replacement = mgr
        .try_create_session(
            NewSessionRequest {
                id: Some(SessionManager::next_session_id()),
                initial_mathml: "<math/>".into(),
                target_mode: Some("omml".into()),
                operation: Some("insert".into()),
                ..NewSessionRequest::default()
            },
            Duration::from_secs(3600),
        )
        .expect("evict oldest completed session");
    assert!(mgr.get_session(&ids[0]).is_none());
    assert!(mgr.get_session(&replacement).is_some());
    assert!(!emf_path.exists());
    assert_eq!(mgr.session_count(), MAX_SESSIONS);

    // Cancelling a session also makes room for a new session.
    mgr.cancel_session(&ids[1]).expect("cancel second session");
    let after_cancel = mgr
        .try_create_session(
            NewSessionRequest {
                id: Some(SessionManager::next_session_id()),
                initial_mathml: "<math/>".into(),
                target_mode: Some("omml".into()),
                operation: Some("insert".into()),
                ..NewSessionRequest::default()
            },
            Duration::from_secs(3600),
        )
        .expect("evict cancelled session");
    assert!(mgr.get_session(&ids[1]).is_none());
    assert!(mgr.get_session(&after_cancel).is_some());
    assert_eq!(mgr.session_count(), MAX_SESSIONS);

    // Expired Waiting sessions are evicted when max_age is exceeded.
    std::thread::sleep(Duration::from_millis(2));
    let after_expiry = mgr
        .try_create_session(
            NewSessionRequest {
                id: Some(SessionManager::next_session_id()),
                initial_mathml: "<math/>".into(),
                target_mode: Some("omml".into()),
                operation: Some("insert".into()),
                ..NewSessionRequest::default()
            },
            Duration::ZERO,
        )
        .expect("evict expired sessions");
    assert!(mgr.get_session(&after_expiry).is_some());
    assert_eq!(mgr.session_count(), 1);
}

#[test]
fn concurrent_admission_rechecks_final_slot() {
    let manager = SessionManager::new();
    for _ in 1..MAX_SESSIONS {
        manager.create_session(NewSessionRequest {
            ..NewSessionRequest::default()
        });
    }
    let barrier = std::sync::Barrier::new(2);
    let open = || {
        assert!(manager.has_open_capacity());
        barrier.wait();
        manager
            .try_create_session(
                NewSessionRequest {
                    id: Some(SessionManager::next_session_id()),
                    target_mode: Some("omml".into()),
                    operation: Some("insert".into()),
                    ..NewSessionRequest::default()
                },
                Duration::from_secs(3600),
            )
            .is_ok()
    };
    std::thread::scope(|scope| {
        let first = scope.spawn(open);
        let second = open();
        assert_ne!(first.join().unwrap(), second);
    });
    assert_eq!(manager.session_count(), MAX_SESSIONS);
}

#[test]
fn ready_session_evicts_after_short_grace_while_waiting_persists_and_ack_cleans_immediately() {
    let mgr = SessionManager::new();
    let waiting_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>w</mi></math>".into(),
        ..NewSessionRequest::default()
    });
    let ready_id = mgr.create_session(NewSessionRequest {
        initial_mathml: "<math><mi>r</mi></math>".into(),
        ..NewSessionRequest::default()
    });

    let temp_dir = tempfile::tempdir().expect("tempdir");
    let emf_path = temp_dir.path().join("ready-evict.emf");
    std::fs::write(&emf_path, b"emf").expect("write emf");
    mgr.update_session(
        &ready_id,
        "<math/>".into(),
        "opc".into(),
        "<omml/>".into(),
        Some(emf_path.to_string_lossy().into_owned()),
        None,
        None,
        None,
        None,
    )
    .expect("mark ready");

    // Backdate ready_at beyond DEFAULT_READY_SESSION_MAX_AGE while keeping created_at fresh.
    {
        let lock = lock_unpoisoned(&mgr.sessions);
        let entry = lock.get(&ready_id).expect("ready session present");
        let mut data = lock_unpoisoned(&entry.data);
        data.ready_at =
            Some(Instant::now() - DEFAULT_READY_SESSION_MAX_AGE - Duration::from_secs(1));
    }

    mgr.cleanup_stale(Duration::from_secs(3600));
    assert!(
        mgr.get_session(&ready_id).is_none(),
        "expired ready session should be evicted"
    );
    assert!(
        !emf_path.exists(),
        "evicted ready session artifact should be removed"
    );
    assert!(
        mgr.get_session(&waiting_id).is_some(),
        "active waiting session must survive"
    );

    // acknowledge_session removes Ready immediately without touching Waiting sessions.
    assert!(!mgr.acknowledge_session(&waiting_id));
    assert!(mgr.get_session(&waiting_id).is_some());

    let ack_emf = temp_dir.path().join("ack.emf");
    std::fs::write(&ack_emf, b"emf").expect("write ack emf");
    mgr.update_session(
        &waiting_id,
        "<math/>".into(),
        "opc".into(),
        "<omml/>".into(),
        Some(ack_emf.to_string_lossy().into_owned()),
        None,
        None,
        None,
        None,
    )
    .expect("mark waiting ready");
    assert!(mgr.acknowledge_session(&waiting_id));
    assert!(mgr.get_session(&waiting_id).is_none());
    assert!(!ack_emf.exists());
    assert!(
        !mgr.acknowledge_session(&waiting_id),
        "acknowledge must be idempotent"
    );
}

#[test]
fn bridge_read_only_versioned_preferences_fallback_never_mutates_config_dir() {
    let config_dir = tempfile::tempdir().unwrap();
    let custom_reports = config_dir.path().join("bridge-reports");
    let fallback_reports = config_dir.path().join("default-reports");

    let prior = config_dir.path().join("settings.1.10.0-beta.2.json");
    let prior_body = serde_json::json!({
        "target": "mathtype",
        "error_report_dir": custom_reports.to_string_lossy()
    })
    .to_string();
    std::fs::write(&prior, &prior_body).unwrap();
    std::fs::write(
        config_dir.path().join("settings.1.9.0.json"),
        r#"{"target":"omml"}"#,
    )
    .unwrap();

    // Before Desktop launches 1.10.0, Bridge reads target and error_report_dir from 1.10.0-beta.2.
    assert_eq!(
        eqntide::config::load_target_mode_in_dir(config_dir.path(), "1.10.0"),
        "mathtype"
    );
    assert_eq!(
        eqntide::config::resolve_error_report_dir_in_dir(
            None,
            config_dir.path(),
            "1.10.0",
            Some(fallback_reports),
        ),
        Some(custom_reports)
    );
    // Neither settings.1.10.0.json nor temporary files were created, and prior files remain untouched.
    assert!(!config_dir.path().join("settings.1.10.0.json").exists());
    assert_eq!(std::fs::read_to_string(&prior).unwrap(), prior_body);
}

#[test]
fn protocol_notation_accepts_canonical_values_and_legacy_aliases() {
    use crate::protocol::{ConvertSnippetBatchItem, ConvertSnippetRequest, SessionUpdateRequest};

    for (value, expected) in [
        ("textbook", eqntide::SymbolNotation::Textbook),
        ("vietnamese", eqntide::SymbolNotation::Textbook),
        ("ams", eqntide::SymbolNotation::Ams),
        ("international", eqntide::SymbolNotation::Ams),
    ] {
        let snippet: ConvertSnippetRequest = serde_json::from_value(serde_json::json!({
            "data": "x", "symbol_notation": value,
        }))
        .unwrap();
        let item: ConvertSnippetBatchItem = serde_json::from_value(serde_json::json!({
            "data": "x", "symbol_notation": value,
        }))
        .unwrap();
        let update: SessionUpdateRequest = serde_json::from_value(serde_json::json!({
            "mathml": "<math><mi>x</mi></math>", "symbol_notation": value,
        }))
        .unwrap();
        assert_eq!(snippet.symbol_notation, Some(expected));
        assert_eq!(item.symbol_notation, Some(expected));
        assert_eq!(update.symbol_notation, Some(expected));
    }
}
