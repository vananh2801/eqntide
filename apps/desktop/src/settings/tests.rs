use super::*;
use directories::ProjectDirs;
use image::{ImageFormat, Rgba, RgbaImage};

#[test]
fn default_path_points_to_settings_json_in_eqntide_config_dir() {
    let path = Settings::default_path().expect("platform config directory");
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("settings.json")
    );
    let expected = ProjectDirs::from("com", "eqntide", "EqnTide")
        .unwrap()
        .config_dir()
        .join("settings.json");
    assert_eq!(path, expected);
}

#[test]
fn missing_or_corrupt_json_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.json");
    assert_eq!(Settings::load_from_path(&missing), Settings::default());

    let corrupt = dir.path().join("corrupt.json");
    std::fs::write(&corrupt, "{ not valid json").unwrap();
    assert_eq!(Settings::load_from_path(&corrupt), Settings::default());
}

#[test]
fn sanitize_clamps_values_and_falls_back_safely() {
    let mut palette_shortcuts = BTreeMap::new();
    palette_shortcuts.insert(r"\frac{#?}{#?}".into(), Some("Ctrl+Shift+F".into()));
    palette_shortcuts.insert(r"\overrightarrow{#?}".into(), Some("Ctrl+Alt+V".into()));
    palette_shortcuts.insert(r"\not_in_palette".into(), Some("Ctrl+K".into()));
    palette_shortcuts.insert(r"\binom{#?}{#?}".into(), Some("S".into()));
    palette_shortcuts.insert(r"\alpha".into(), Some("Ctrl+S".into()));
    palette_shortcuts.insert(r"\beta".into(), Some("Ctrl+Alt+V".into()));
    palette_shortcuts.insert(r"\gamma".into(), None);

    let raw = Settings {
        zoom: 10.0,
        theme: ThemeMode::Dark,
        background_mode: BackgroundMode::Image,
        background_image: Some("../escape.png".into()),
        background_opacity: 1.5,
        canvas_opacity: 1.8,
        background_accent_enabled: false,
        background_accent: Some([40, 140, 220]),
        startup_focus: StartupFocus::Latex,
        caret_underline: true,
        font_pt: 81.3,
        batch_font_pt: Some(999.0),
        latex_font_pt: 60.0,
        target: "latex".into(),
        category: "DoesNotExist".into(),
        sidebar_collapsed: false,
        palette_shortcuts,
        batch_target: 99,
        batch_overwrite: true,
        error_report_dir: Some("  relative/error-reports  ".into()),
    }
    .sanitized();

    assert_eq!(raw.zoom, *ZOOM_RANGE.end());
    assert_eq!(raw.theme, ThemeMode::Dark);
    assert_eq!(raw.background_mode, BackgroundMode::Solid);
    assert_eq!(raw.background_image, None);
    assert_eq!(raw.background_accent, None);
    assert!(!raw.background_accent_enabled);
    assert_eq!(raw.background_opacity, 1.0);
    assert_eq!(raw.canvas_opacity, 1.0);
    assert_eq!(raw.font_pt, *FONT_PT_RANGE.end());
    assert_eq!(raw.latex_font_pt, *LATEX_FONT_PT_RANGE.end());
    assert_eq!(raw.target, "omml");
    assert_eq!(raw.category, palette::DEFAULT_GROUP);
    assert_eq!(
        raw.palette_shortcuts,
        BTreeMap::from([
            (r"\frac{#?}{#?}".to_owned(), Some("Ctrl+Shift+F".to_owned())),
            (r"\beta".to_owned(), Some("Ctrl+Alt+V".to_owned())),
        ])
    );
    assert_eq!(raw.batch_target, 0);
    assert!(raw.batch_overwrite);
    assert_eq!(raw.error_report_dir, None);

    let non_finite = Settings {
        zoom: f32::NAN,
        font_pt: f32::INFINITY,
        latex_font_pt: f32::NEG_INFINITY,
        background_opacity: f32::NAN,
        canvas_opacity: f32::NEG_INFINITY,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(non_finite.zoom, DEFAULT_ZOOM);
    assert_eq!(non_finite.font_pt, DEFAULT_FONT_PT);
    assert_eq!(non_finite.latex_font_pt, DEFAULT_LATEX_FONT_PT);
    assert_eq!(non_finite.background_opacity, DEFAULT_BACKGROUND_OPACITY);
    assert_eq!(non_finite.canvas_opacity, DEFAULT_CANVAS_OPACITY);

    let snapped_font = Settings {
        font_pt: 13.3,
        latex_font_pt: 14.3,
        zoom: 0.5,
        background_opacity: -0.2,
        canvas_opacity: 0.25,
        background_image: Some("nested/bg.png".into()),
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(snapped_font.font_pt, 13.5);
    assert_eq!(snapped_font.latex_font_pt, 14.5);
    assert_eq!(snapped_font.zoom, *ZOOM_RANGE.start());
    assert_eq!(
        snapped_font.background_opacity,
        *BACKGROUND_OPACITY_RANGE.start()
    );
    assert_eq!(snapped_font.canvas_opacity, *CANVAS_OPACITY_RANGE.start());
    assert_eq!(snapped_font.background_image, None);
    assert_eq!(snapped_font.background_mode, BackgroundMode::Solid);

    let clamped_low_latex = Settings {
        latex_font_pt: 2.0,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(
        clamped_low_latex.latex_font_pt,
        *LATEX_FONT_PT_RANGE.start()
    );

    let snapped_zoom = Settings {
        zoom: 2.346,
        background_opacity: 0.654,
        canvas_opacity: 0.726,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(snapped_zoom.zoom, 2.35);
    assert_eq!(snapped_zoom.background_opacity, 0.65);
    assert_eq!(snapped_zoom.canvas_opacity, 0.73);
}

#[test]
fn legacy_recent_settings_fall_back_and_drop_history_on_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "category": "Recent",
            "recent_palette": ["\\alpha", "\\frac{#?}{#?}"],
            "zoom": 3.0
        }"#,
    )
    .unwrap();

    let loaded = Settings::load_from_path(&path);
    assert_eq!(loaded.zoom, 3.0);
    loaded.save_to_path(&path).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved.get("recent_palette").is_none());
    assert_eq!(loaded.category, palette::DEFAULT_GROUP);
}

#[test]
fn legacy_settings_migrate_background_mode_and_accent_enabled() {
    let dir = tempfile::tempdir().unwrap();
    let with_bg = dir.path().join("legacy_bg.json");
    std::fs::write(
        &with_bg,
        r#"{
            "background_image": "app-background-legacy.png",
            "background_opacity": 0.65
        }"#,
    )
    .unwrap();
    let loaded_bg = Settings::load_from_path(&with_bg);
    assert_eq!(loaded_bg.background_mode, BackgroundMode::Image);
    assert_eq!(
        loaded_bg.background_image.as_deref(),
        Some("app-background-legacy.png")
    );
    assert!(loaded_bg.background_accent_enabled);
    assert_eq!(loaded_bg.canvas_opacity, DEFAULT_CANVAS_OPACITY);

    let solid_with_saved = dir.path().join("solid_with_saved.json");
    std::fs::write(
        &solid_with_saved,
        r#"{
            "background_mode": "solid",
            "background_image": "app-background-saved.png",
            "background_accent_enabled": false,
            "background_accent": [52, 168, 235]
        }"#,
    )
    .unwrap();
    let loaded_solid = Settings::load_from_path(&solid_with_saved);
    assert_eq!(loaded_solid.background_mode, BackgroundMode::Solid);
    assert_eq!(
        loaded_solid.background_image.as_deref(),
        Some("app-background-saved.png")
    );
    assert!(!loaded_solid.background_accent_enabled);
    assert_eq!(loaded_solid.background_accent, Some([52, 168, 235]));
    assert_eq!(loaded_solid.canvas_opacity, DEFAULT_CANVAS_OPACITY);
}

#[test]
fn sanitize_batch_target_preserves_valid_indices_and_clamps_invalid_indices() {
    for (batch_target, expected) in [(0, 0), (1, 1), (2, 0), (3, 0), (99, 0)] {
        let settings = Settings {
            batch_target,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.batch_target, expected);
    }
}

#[test]
fn atomic_round_trip_saves_and_reloads_all_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("settings.json");

    let original = Settings {
        zoom: 3.25,
        theme: ThemeMode::Light,
        background_mode: BackgroundMode::Image,
        background_image: Some("app-background-123.png".into()),
        background_opacity: 0.55,
        canvas_opacity: 0.62,
        background_accent_enabled: false,
        background_accent: Some([44, 152, 224]),
        startup_focus: StartupFocus::Latex,
        caret_underline: true,
        font_pt: 16.5,
        batch_font_pt: Some(14.0),
        latex_font_pt: 19.5,
        target: "mathtype".into(),
        category: "Scripts".into(),
        sidebar_collapsed: true,
        palette_shortcuts: BTreeMap::from([
            (r"\frac{#?}{#?}".into(), None),
            (r"\overrightarrow{#?}".into(), Some("Ctrl+Alt+V".into())),
        ]),
        batch_target: 1,
        batch_overwrite: true,
        error_report_dir: Some(
            dir.path()
                .join("custom-reports")
                .to_string_lossy()
                .into_owned(),
        ),
    };
    original.save_to_path(&path).unwrap();

    let loaded = Settings::load_from_path(&path);
    assert_eq!(loaded, original);

    // No leftover temporary files remain beside settings.json.
    let entries: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["settings.json"]);
}

#[test]
fn palette_shortcuts_persist_explicit_null_and_sanitize_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "palette_shortcuts": {
                "\\frac{#?}{#?}": null,
                "\\sqrt{#?}": "Ctrl+F",
                "\\unknown": "Ctrl+Q",
                "\\overrightarrow{#?}": "F4",
                "\\binom{#?}{#?}": "f4",
                "\\alpha": "Ctrl+Z",
                "\\beta": "K"
            }
        }"#,
    )
    .unwrap();

    let loaded = Settings::load_from_path(&path);
    let map = shortcuts::ShortcutMap::from_overrides(&loaded.palette_shortcuts);
    // Explicit null keeps \frac{#?}{#?} unassigned across restarts.
    assert_eq!(map.binding_for(r"\frac{#?}{#?}"), None);
    // \sqrt{#?} took Ctrl+F cleanly after \frac{#?}{#?} was cleared.
    assert_eq!(
        map.binding_for(r"\sqrt{#?}"),
        shortcuts::ShortcutChord::parse("Ctrl+F")
    );
    // One of \binom or \overrightarrow wins F4 (BTreeMap visits \binom first); the duplicate drops.
    assert_eq!(
        map.source_for(shortcuts::ShortcutChord::parse("F4").unwrap()),
        Some(r"\binom{#?}{#?}")
    );
    assert_eq!(map.binding_for(r"\overrightarrow{#?}"), None);
    // System-reserved and bare keys are rejected.
    assert_eq!(map.binding_for(r"\alpha"), None);
    assert_eq!(map.binding_for(r"\beta"), None);
}

#[test]
fn unknown_canvas_presets_in_json_fall_back_without_discarding_other_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "zoom": 2.5,
            "canvas_light": "neon-green",
            "canvas_dark": "pure-white",
            "background_fit": "tile",
            "background_opacity": 0.42
        }"#,
    )
    .unwrap();

    let loaded = Settings::load_from_path(&path);
    assert_eq!(loaded.zoom, 2.5);
    assert_eq!(loaded.latex_font_pt, DEFAULT_LATEX_FONT_PT);
    assert!((loaded.background_opacity - 0.42).abs() < 1e-6);
    assert_eq!(loaded.canvas_opacity, 1.0);
    assert_eq!(loaded.startup_focus, StartupFocus::Canvas);
    assert!(!loaded.caret_underline);
    assert!(loaded.palette_shortcuts.is_empty());
}

#[test]
fn unknown_startup_focus_in_json_falls_back_to_canvas() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "zoom": 3.0,
            "startup_focus": "sidebar"
        }"#,
    )
    .unwrap();

    let loaded = Settings::load_from_path(&path);
    assert_eq!(loaded.zoom, 3.0);
    assert_eq!(loaded.startup_focus, StartupFocus::Canvas);
    assert!(!loaded.caret_underline);
}

#[test]
fn background_accent_extraction_handles_chromatic_and_grayscale_images() {
    let teal = RgbaImage::from_pixel(32, 32, Rgba([32, 180, 170, 255]));
    let extracted = extract_background_accent(teal.as_raw(), 32, 32)
        .expect("chromatic teal image should yield accent seed");
    assert!(extracted[1] > extracted[0] && extracted[2] > extracted[0]);

    let gray = RgbaImage::from_pixel(32, 32, Rgba([128, 128, 128, 255]));
    assert_eq!(extract_background_accent(gray.as_raw(), 32, 32), None);
}

#[test]
fn managed_background_import_supports_formats_resizes_survives_source_delete_and_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("cfg").join("settings.json");

    // Import oversized JPEG (long edge > 2560) and verify proportional downscale + JPEG decode.
    let src_jpg = dir.path().join("source.jpg");
    let large = RgbaImage::from_pixel(3200, 1600, Rgba([40, 120, 200, 255]));
    image::DynamicImage::ImageRgba8(large)
        .to_rgb8()
        .save_with_format(&src_jpg, ImageFormat::Jpeg)
        .unwrap();

    let first = import_background_image(&src_jpg, &settings_path, None).unwrap();
    let first_path = resolve_managed_background_path(&settings_path, &first.filename).unwrap();
    assert_eq!(first.width, MAX_BACKGROUND_EDGE);
    assert_eq!(first.height, MAX_BACKGROUND_EDGE / 2);
    assert!(first.accent.is_some());
    assert!(first_path.exists());

    // Deleting external source does not break loading the managed copy.
    std::fs::remove_file(&src_jpg).unwrap();
    let loaded = load_managed_background(&settings_path, &first.filename).unwrap();
    assert_eq!(loaded.width, first.width);
    assert_eq!(loaded.height, first.height);
    assert!(loaded.accent.is_some());

    // Import a WebP image and verify the previous managed PNG is cleaned up.
    let src_webp = dir.path().join("second.webp");
    let small = RgbaImage::from_pixel(64, 48, Rgba([220, 80, 60, 255]));
    image::DynamicImage::ImageRgba8(small)
        .save_with_format(&src_webp, ImageFormat::WebP)
        .unwrap();
    let second = import_background_image(&src_webp, &settings_path, Some(&first.filename)).unwrap();
    let second_path = resolve_managed_background_path(&settings_path, &second.filename).unwrap();
    assert_eq!(second.width, 64);
    assert_eq!(second.height, 48);
    assert!(second.accent.is_some());
    assert!(!first_path.exists());
    assert!(second_path.exists());

    // Corrupt image is rejected without removing the active managed file.
    let corrupt = dir.path().join("broken.png");
    std::fs::write(&corrupt, b"not a valid image").unwrap();
    assert!(import_background_image(&corrupt, &settings_path, Some(&second.filename)).is_err());
    assert!(second_path.exists());

    // Clearing removes the managed file.
    remove_managed_background_file(&settings_path, &second.filename);
    assert!(!second_path.exists());
}

#[test]
fn error_report_dir_round_trip_and_invalid_path_sanitization() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let custom_dir = dir.path().join("my-error-reports");

    // 1. Default omits error_report_dir when serialized and resolves to platform default.
    let default_settings = Settings::default();
    assert_eq!(default_settings.error_report_dir, None);
    assert_eq!(
        default_settings.resolved_error_report_dir(),
        Settings::default_error_report_dir()
    );
    let default_json = serde_json::to_string(&default_settings).unwrap();
    assert!(!default_json.contains("error_report_dir"));

    // 2. Valid absolute path persists atomically and restores across restarts.
    let saved = Settings {
        error_report_dir: Some(format!("  {}  ", custom_dir.display())),
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(
        saved.error_report_dir.as_deref(),
        Some(custom_dir.to_string_lossy().as_ref())
    );
    assert_eq!(saved.resolved_error_report_dir(), Some(custom_dir.clone()));
    saved.save_to_path(&settings_path).unwrap();

    let reloaded = Settings::load_from_path(&settings_path);
    assert_eq!(reloaded.error_report_dir, saved.error_report_dir);
    assert_eq!(reloaded.resolved_error_report_dir(), Some(custom_dir));

    // 3. Blank, relative, or null-byte stored paths normalize safely to None.
    let with_null = format!("{}/bad\\u0000dir", dir.path().display());
    for raw_json in [
        r#"{"error_report_dir": ""}"#.to_owned(),
        r#"{"error_report_dir": "   \t  "}"#.to_owned(),
        r#"{"error_report_dir": "relative/error-reports"}"#.to_owned(),
        format!(r#"{{"error_report_dir": "{with_null}"}}"#),
    ] {
        std::fs::write(&settings_path, &raw_json).unwrap();
        let loaded = Settings::load_from_path(&settings_path);
        assert_eq!(
            loaded.error_report_dir, None,
            "expected None for {raw_json}"
        );
        assert_eq!(
            loaded.resolved_error_report_dir(),
            Settings::default_error_report_dir()
        );
    }
}
#[test]
fn batch_size_sanitizes_and_roundtrips_independently() {
    for (size, expected) in [
        (None, None),
        (Some(14.0), Some(14.0)),
        (Some(13.3), Some(13.5)),
        (Some(999.0), Some(72.0)),
        (Some(0.0), Some(*FONT_PT_RANGE.start())),
        (Some(f32::NAN), None),
        (Some(f32::INFINITY), None),
    ] {
        let settings = Settings {
            batch_font_pt: size,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.batch_font_pt, expected);
        assert_eq!(settings.font_pt, DEFAULT_FONT_PT);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        settings.save_to_path(&path).unwrap();
        assert_eq!(Settings::load_from_path(&path).batch_font_pt, expected);
    }
}
