use super::*;
use StandaloneSaveFormat::{Emf, Mathml, Png};
use SymbolNotation::{Ams, Textbook};

#[test]
fn png_has_transparent_background_and_black_ink() {
    let math = eqntide::latex::parse_latex_to_mathml(r"\frac{x}{2}").unwrap();
    let png = encode_standalone_export(&math, 12.0, Textbook, Png).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let pixels = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(pixels.get_pixel(0, 0)[3], 0);
    assert!(pixels.pixels().any(|pixel| pixel.0 == [0, 0, 0, 255]));
    assert!(pixels
        .pixels()
        .filter(|pixel| pixel[3] != 0)
        .all(|pixel| pixel.0[..3] == [0, 0, 0]));
}

#[test]
fn emf_contains_filled_vector_paths_and_round_trippable_mtef() {
    let math = eqntide::latex::parse_latex_to_mathml(r"\frac{x}{2}").unwrap();
    let emf = encode_standalone_export(&math, 12.0, Textbook, Emf).unwrap();
    assert_eq!(&emf[40..44], b" EMF");
    let mut records = emf.as_slice();
    let mut has_fill_path = false;
    while !records.is_empty() {
        let kind = u32::from_le_bytes(records[..4].try_into().unwrap());
        let size = u32::from_le_bytes(records[4..8].try_into().unwrap()) as usize;
        assert!(size >= 8);
        has_fill_path |= kind == 62; // EMR_FILLPATH
        records = &records[size..];
    }
    assert!(has_fill_path);
    let mtef = eqntide::extract_mtef_from_emf(&emf).unwrap();
    assert_eq!(
        eqntide::mtef_to_mathml(&mtef).unwrap().to_latex(),
        math.to_latex()
    );
}

#[test]
fn image_exports_honor_symbol_notation_and_font_size() {
    let math = eqntide::latex::parse_latex_to_mathml(r"AB \parallel CD").unwrap();
    for format in [Png, Emf] {
        let ams = encode_standalone_export(&math, 12.0, Ams, format).unwrap();
        let textbook = encode_standalone_export(&math, 12.0, Textbook, format).unwrap();
        let larger = encode_standalone_export(&math, 18.0, Textbook, format).unwrap();
        assert_ne!(ams, textbook);
        assert_ne!(larger, textbook);
    }
    let projected = eqntide::apply_symbol_notation(&math, Textbook);
    assert_eq!(
        encode_standalone_export(&math, 18.0, Textbook, Png).unwrap(),
        eqntide::render_preview(&projected, 18.0).unwrap().png
    );
    assert_eq!(
        encode_standalone_export(&math, 18.0, Textbook, Emf).unwrap(),
        eqntide::render_emf(&projected, 18.0).unwrap().emf
    );
}

#[test]
fn mathml_serializes_the_unmodified_equation() {
    let math = eqntide::latex::parse_latex_to_mathml(r"AB \parallel CD").unwrap();
    let bytes = encode_standalone_export(&math, 18.0, Textbook, Mathml).unwrap();
    assert_eq!(bytes, math.to_xml().as_bytes());
}

#[test]
fn completes_only_missing_extensions() {
    for (format, expected) in [
        (Png, "formula.png"),
        (Emf, "formula.emf"),
        (Mathml, "formula.mathml"),
    ] {
        assert_eq!(
            ensure_export_extension("formula".into(), format),
            Path::new(expected)
        );
        assert_eq!(
            ensure_export_extension("formula.custom".into(), format),
            Path::new("formula.custom")
        );
    }
}

#[test]
fn export_replaces_files_atomically_and_cleans_up_on_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("formula.mathml");
    std::fs::write(&path, "original").unwrap();

    let math = MathNode::parse("<math><mi>x</mi></math>").unwrap();
    assert!(export_standalone(path.clone(), &math, f32::NAN, Ams, Emf).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");

    let blocked_path = dir.path().join("blocked.mathml");
    std::fs::create_dir(&blocked_path).unwrap();
    assert!(write_export_atomically(&blocked_path, b"replacement").is_err());
    assert!(blocked_path.is_dir());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);

    export_standalone(dir.path().join("formula"), &math, 12.0, Ams, Mathml).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), math.to_xml());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
