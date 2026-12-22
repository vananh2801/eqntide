use super::{DialogLevel, DialogNoticeStats, DialogNotifyRequest};

#[test]
fn defaults_and_levels_round_trip() {
    let notice: DialogNotifyRequest = serde_json::from_str("{}").unwrap();
    assert_eq!(notice, DialogNotifyRequest::default());
    assert_eq!(notice.level, DialogLevel::Info);
    assert_eq!(DialogNoticeStats::default().found, 0);
    for (level, name) in [
        (DialogLevel::Info, "info"),
        (DialogLevel::Warning, "warning"),
        (DialogLevel::Error, "error"),
    ] {
        let notice = DialogNotifyRequest {
            level,
            stats: Some(DialogNoticeStats {
                found: 3,
                converted: 2,
                skipped: 1,
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&notice).unwrap();
        assert!(json.contains(&format!("\"level\":\"{name}\"")));
        assert_eq!(
            serde_json::from_str::<DialogNotifyRequest>(&json).unwrap(),
            notice
        );
    }
    assert!(serde_json::from_str::<DialogNotifyRequest>(r#"{"level":"fatal"}"#).is_err());
}

#[test]
fn sanitization_strips_escapes_controls_and_outer_whitespace() {
    let raw =
        " \x1b[31mhello\x1b[0m\nworld\t!\0\x7f\u{0085}\x1b]0;hidden\x07\x1bPsecret\x1b\\\x1b(B ";
    let notice = DialogNotifyRequest {
        source_app: Some(raw.into()),
        action_id: Some(raw.into()),
        operation: Some(raw.into()),
        code: raw.into(),
        title: Some(raw.into()),
        message: raw.into(),
        detail: Some(raw.into()),
        ..Default::default()
    }
    .sanitize();
    assert_eq!(notice.code, "hello world\t!");
    assert_eq!(notice.title.as_deref(), Some(notice.code.as_str()));
    assert_eq!(notice.source_app, notice.title);
    assert_eq!(notice.action_id, notice.title);
    assert_eq!(notice.operation, notice.title);
    assert_eq!(notice.message, "hello\nworld\t!");
    assert_eq!(notice.detail.as_deref(), Some(notice.message.as_str()));
    assert_eq!(notice.clone().sanitize(), notice);
}

#[test]
fn sanitization_bounds_unicode_text_without_splitting_characters() {
    let long = "語".repeat(17000);
    let notice = DialogNotifyRequest {
        code: long.clone(),
        source_app: Some(long.clone()),
        action_id: Some(long.clone()),
        operation: Some(long.clone()),
        title: Some(long.clone()),
        message: long.clone(),
        detail: Some(long),
        ..Default::default()
    }
    .sanitize();
    assert_eq!(notice.code.chars().count(), 64);
    for value in [notice.source_app, notice.action_id, notice.operation] {
        assert_eq!(value.unwrap().chars().count(), 64);
    }
    assert_eq!(notice.title.unwrap().chars().count(), 200);
    assert_eq!(notice.message.chars().count(), 4096);
    assert_eq!(notice.detail.unwrap().chars().count(), 16384);
}

#[test]
fn sanitization_handles_unterminated_and_c1_escapes() {
    for raw in [
        "\x1b[31",
        "\x1b]hidden",
        "\u{009b}31m\u{009d}hidden\u{009c}",
    ] {
        let notice = DialogNotifyRequest {
            message: raw.into(),
            ..Default::default()
        }
        .sanitize();
        assert!(notice.message.is_empty(), "{raw:?}");
    }
}

#[test]
fn sanitization_normalizes_line_endings() {
    let notice = DialogNotifyRequest {
        code: " first\r\nsecond\rthird ".into(),
        message: " first\r\nsecond\nthird ".into(),
        ..Default::default()
    }
    .sanitize();
    assert_eq!(notice.code, "first second third");
    assert_eq!(notice.message, "first\nsecond\nthird");
}
