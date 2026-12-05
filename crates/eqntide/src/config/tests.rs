use super::*;

#[test]
fn platform_identity_preserves_settings_token_log_and_report_roots() {
    let directories = directories::ProjectDirs::from("com", "eqntide", "EqnTide").unwrap();
    assert_eq!(config_dir().as_deref(), Some(directories.config_dir()));
    assert_eq!(
        data_local_dir().as_deref(),
        Some(directories.data_local_dir())
    );
    assert_eq!(
        settings_json_path(),
        Some(directories.config_dir().join("settings.json"))
    );
    assert_eq!(
        default_error_report_dir(),
        Some(directories.data_local_dir().join("error-reports"))
    );
}

#[test]
fn projections_ignore_appearance_and_leave_persisted_bytes_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let reports = directory.path().join("reports");
    let original = serde_json::json!({
        "target": "mathtype",
        "error_report_dir": format!("  {}  ", reports.display()),
        "theme": {"future": "schema"},
        "background_mode": 123,
    })
    .to_string();
    std::fs::write(&path, &original).unwrap();
    assert_eq!(load_target_mode_from_settings(&path), "mathtype");
    assert_eq!(load_error_report_dir_from_settings(&path), Some(reports));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    for contents in [
        r#"{"target":"invalid","error_report_dir":"relative"}"#,
        "null",
        "{broken",
    ] {
        std::fs::write(&path, contents).unwrap();
        assert_eq!(load_target_mode_from_settings(&path), "omml");
        assert_eq!(load_error_report_dir_from_settings(&path), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
    }
    assert_eq!(
        load_target_mode_from_settings(&directory.path().join("missing")),
        "omml"
    );
}
