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
        Some(directories.config_dir().join(settings_filename_for_version(
            crate::version::release_version()
        )))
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

#[test]
fn parse_and_discover_versioned_settings_files_use_semver_2_descending_order() {
    use crate::version::SemVer;

    assert_eq!(
        parse_versioned_settings_filename("settings.1.9.0.json"),
        Some(SemVer::new(1, 9, 0))
    );
    assert_eq!(
        parse_versioned_settings_filename("settings.1.10.0-beta.10.json"),
        SemVer::parse("1.10.0-beta.10")
    );
    for ignored in [
        "settings.json",
        "settings..json",
        "settings.v1.10.0.json",
        "settings.1.10.json",
        "settings.01.10.0.json",
        "settings.1.10.0+build.json",
        "settings.1.10.0.json.tmp",
        "app-background-123.png",
    ] {
        assert_eq!(
            parse_versioned_settings_filename(ignored),
            None,
            "expected '{ignored}' to be ignored"
        );
    }

    let directory = tempfile::tempdir().unwrap();
    for filename in [
        "settings.1.9.0.json",
        "settings.1.10.0-beta.1.json",
        "settings.1.10.0-beta.10.json",
        "settings.1.10.0-beta.2.json",
        "settings.1.10.0.json",
        "settings.1.11.0.json",
        "settings.json",
        "settings.bad.json",
        "notes.json",
    ] {
        std::fs::write(directory.path().join(filename), "{}").unwrap();
    }
    // Directory wearing a versioned settings filename must be ignored.
    std::fs::create_dir(directory.path().join("settings.9.9.9.json")).unwrap();

    let discovered: Vec<String> = discover_versioned_settings_files(directory.path())
        .into_iter()
        .map(|(version, _path)| version.to_string())
        .collect();
    assert_eq!(
        discovered,
        vec![
            "1.11.0",
            "1.10.0",
            "1.10.0-beta.10",
            "1.10.0-beta.2",
            "1.10.0-beta.1",
            "1.9.0",
        ]
    );
}

#[test]
fn read_only_settings_resolution_and_preferences_honor_semver_and_legacy_without_mutating() {
    let directory = tempfile::tempdir().unwrap();
    let default_reports = directory.path().join("default-reports");
    let reports_180 = directory.path().join("reports-180");
    let reports_legacy = directory.path().join("reports-legacy");
    let reports_190 = directory.path().join("reports-190");
    let reports_beta = directory.path().join("reports-beta");
    let reports_110 = directory.path().join("reports-110");
    let cli_override = directory.path().join("cli-override");

    // Empty config directory returns None and falls back to defaults.
    assert_eq!(
        resolve_settings_path_for_read_in_dir(directory.path(), "1.10.0"),
        None
    );
    assert_eq!(load_target_mode_in_dir(directory.path(), "1.10.0"), "omml");
    assert_eq!(
        resolve_error_report_dir_in_dir(
            None,
            directory.path(),
            "1.10.0",
            Some(default_reports.clone())
        ),
        Some(default_reports.clone())
    );

    // 1. Legacy settings.json acts as virtual 1.9.0 and beats 1.8.0 without renaming.
    let v180 = directory.path().join("settings.1.8.0.json");
    let legacy = directory.path().join("settings.json");
    std::fs::write(
        &v180,
        serde_json::json!({
            "target": "omml",
            "error_report_dir": reports_180.to_string_lossy()
        })
        .to_string(),
    )
    .unwrap();
    let legacy_json = serde_json::json!({
        "target": "mathtype",
        "error_report_dir": reports_legacy.to_string_lossy()
    })
    .to_string();
    std::fs::write(&legacy, &legacy_json).unwrap();

    assert_eq!(
        resolve_settings_path_for_read_in_dir(directory.path(), "1.10.0"),
        Some(legacy.clone())
    );
    assert_eq!(
        load_target_mode_in_dir(directory.path(), "1.10.0"),
        "mathtype"
    );
    assert_eq!(
        resolve_error_report_dir_in_dir(
            None,
            directory.path(),
            "1.10.0",
            Some(default_reports.clone())
        ),
        Some(reports_legacy.clone())
    );
    // Read-only guarantee: legacy settings.json is not renamed and settings.1.10.0.json is not created.
    assert!(legacy.is_file());
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), legacy_json);
    assert!(!directory.path().join("settings.1.9.0.json").exists());
    assert!(!directory.path().join("settings.1.10.0.json").exists());

    // 2. Explicit settings.1.9.0.json wins tie-break over unrenamed legacy settings.json.
    let v190 = directory.path().join("settings.1.9.0.json");
    std::fs::write(
        &v190,
        serde_json::json!({
            "target": "omml",
            "error_report_dir": reports_190.to_string_lossy()
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        resolve_settings_path_for_read_in_dir(directory.path(), "1.10.0"),
        Some(v190.clone())
    );
    assert_eq!(
        resolve_error_report_dir_in_dir(
            None,
            directory.path(),
            "1.10.0",
            Some(default_reports.clone())
        ),
        Some(reports_190)
    );

    // 3. Highest SemVer prior file (1.10.0-beta.2) wins before 1.10.0 exists.
    let vbeta = directory.path().join("settings.1.10.0-beta.2.json");
    std::fs::write(
        &vbeta,
        serde_json::json!({
            "target": "mathtype",
            "error_report_dir": reports_beta.to_string_lossy()
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        resolve_settings_path_for_read_in_dir(directory.path(), "1.10.0"),
        Some(vbeta.clone())
    );
    assert_eq!(
        load_target_mode_in_dir(directory.path(), "1.10.0"),
        "mathtype"
    );
    assert_eq!(
        resolve_error_report_dir_in_dir(
            None,
            directory.path(),
            "1.10.0",
            Some(default_reports.clone())
        ),
        Some(reports_beta)
    );
    assert!(!directory.path().join("settings.1.10.0.json").exists());

    // 4. Active version settings.<V>.json takes precedence even if a newer version also exists.
    let v110 = directory.path().join("settings.1.10.0.json");
    let v111 = directory.path().join("settings.1.11.0.json");
    std::fs::write(
        &v110,
        serde_json::json!({
            "target": "omml",
            "error_report_dir": reports_110.to_string_lossy()
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        &v111,
        serde_json::json!({
            "target": "mathtype",
            "error_report_dir": directory.path().join("reports-111").to_string_lossy()
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        resolve_settings_path_for_read_in_dir(directory.path(), "1.10.0"),
        Some(v110.clone())
    );
    assert_eq!(load_target_mode_in_dir(directory.path(), "1.10.0"), "omml");
    assert_eq!(
        resolve_error_report_dir_in_dir(
            None,
            directory.path(),
            "1.10.0",
            Some(default_reports.clone())
        ),
        Some(reports_110)
    );

    // 5. CLI override takes precedence without modifying any persisted settings file.
    let before_v110 = std::fs::read_to_string(&v110).unwrap();
    assert_eq!(
        resolve_error_report_dir_in_dir(
            Some(&cli_override),
            directory.path(),
            "1.10.0",
            Some(default_reports)
        ),
        Some(cli_override)
    );
    assert_eq!(std::fs::read_to_string(&v110).unwrap(), before_v110);
}

#[cfg(unix)]
#[test]
fn private_directory_checks_ownership_type_and_permissions() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("private");
    super::ensure_private_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let link = temp.path().join("link");
    symlink(&dir, &link).unwrap();
    assert!(super::ensure_private_dir(&link).is_err());
    assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o777, 0o755);
    super::ensure_private_dir(&dir).unwrap();
    assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o777, 0o700);
    let file = temp.path().join("file");
    std::fs::write(&file, []).unwrap();
    assert!(super::ensure_private_dir(&file).is_err());
    if !rustix::process::geteuid().is_root() {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert!(super::ensure_private_dir(&dir.join("child")).is_err());
        super::ensure_private_dir(&dir).unwrap();
    }
}

#[test]
fn symbol_notation_preferences_are_validated_independently_and_read_only() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    assert_eq!(
        load_symbol_notation_from_settings(&path),
        SymbolNotation::Textbook
    );
    for (json, expected) in [
        (
            r#"{"symbol_notation":"textbook"}"#,
            SymbolNotation::Textbook,
        ),
        (r#"{"symbol_notation":"ams"}"#, SymbolNotation::Ams),
        (
            r#"{"symbol_notation":"international"}"#,
            SymbolNotation::Ams,
        ),
        (
            r#"{"symbol_notation":"vietnamese"}"#,
            SymbolNotation::Textbook,
        ),
        ("{}", SymbolNotation::Textbook),
        (r#"{"symbol_notation":"unknown"}"#, SymbolNotation::Textbook),
        (r#"{"symbol_notation":true}"#, SymbolNotation::Textbook),
        (r#"{"symbol_notation":42}"#, SymbolNotation::Textbook),
        (r#"{"symbol_notation":null}"#, SymbolNotation::Textbook),
        ("invalid json", SymbolNotation::Textbook),
    ] {
        std::fs::write(&path, json).unwrap();
        assert_eq!(
            load_symbol_notation_from_settings(&path),
            expected,
            "{json}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), json);
    }
    let missing = temp.path().join("absent");
    assert_eq!(
        load_symbol_notation_in_dir(&missing, "1.0.0"),
        SymbolNotation::Textbook
    );
    assert!(!missing.exists());
}

#[test]
fn symbol_notation_discovery_uses_semver_and_prefers_current_version() {
    let temp = tempfile::tempdir().unwrap();
    for (filename, value) in [
        ("settings.1.9.0.json", "international"),
        ("settings.1.10.0.json", "vietnamese"),
    ] {
        std::fs::write(
            temp.path().join(filename),
            format!(r#"{{"symbol_notation":"{value}"}}"#),
        )
        .unwrap();
    }
    assert_eq!(
        load_symbol_notation_in_dir(temp.path(), "2.0.0"),
        SymbolNotation::Textbook
    );
    assert!(!temp.path().join("settings.2.0.0.json").exists());
    assert_eq!(
        load_symbol_notation_in_dir(temp.path(), "1.9.0"),
        SymbolNotation::Ams
    );
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 2);
}

#[test]
fn symbol_notation_serde_and_legacy_fallback_preserve_read_only_contract() {
    assert_eq!(SymbolNotation::default(), SymbolNotation::Textbook);
    assert_eq!(
        serde_json::to_string(&SymbolNotation::Ams).unwrap(),
        r#""ams""#
    );
    assert_eq!(
        serde_json::to_string(&SymbolNotation::Textbook).unwrap(),
        r#""textbook""#
    );
    assert_eq!(
        serde_json::from_str::<SymbolNotation>(r#""vietnamese""#).unwrap(),
        SymbolNotation::Textbook
    );
    assert_eq!(
        serde_json::from_str::<SymbolNotation>(r#""international""#).unwrap(),
        SymbolNotation::Ams
    );
    for notation in [SymbolNotation::Textbook, SymbolNotation::Ams] {
        let json = serde_json::to_string(&notation).unwrap();
        assert_eq!(
            serde_json::from_str::<SymbolNotation>(&json).unwrap(),
            notation
        );
    }
    assert!(serde_json::from_str::<SymbolNotation>(r#""Vietnamese""#).is_err());

    let temp = tempfile::tempdir().unwrap();
    let legacy = temp.path().join(LEGACY_SETTINGS_FILENAME);
    std::fs::write(&legacy, r#"{"symbol_notation":"vietnamese"}"#).unwrap();
    assert_eq!(
        load_symbol_notation_in_dir(temp.path(), "2.0.0"),
        SymbolNotation::Textbook
    );
    assert!(legacy.is_file());
    assert!(!temp.path().join("settings.2.0.0.json").exists());
    assert!(!temp.path().join("settings.1.9.0.json").exists());
}

#[test]
fn ui_language_indicator_uses_local_data_directory() {
    assert_eq!(UI_LANGUAGE_FILENAME, "ui.language");
    assert_eq!(
        ui_language_path(),
        data_local_dir().map(|directory| directory.join("ui.language"))
    );
}
