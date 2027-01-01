//! Executable-level CLI contracts across argument parsing and document conversion.

use std::process::Command;

#[test]
fn help_version_and_usage_keep_their_stream_and_exit_contracts() {
    for flag in ["--help", "--version"] {
        let output = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).unwrap();
        if flag == "--help" {
            assert!(stdout.contains("Usage:"));
            assert!(stdout.contains("--server"));
        } else {
            let version = eqntide::version::release_version();
            assert_eq!(stdout, format!("eqntide-cli {version}\n"));
        }
    }
    let output = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr).unwrap().contains("Usage:"));
}

#[test]
fn executable_converts_both_targets_and_preserves_explicit_output_paths() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("mixed.docx");
    std::fs::write(&source, eqntide::docx::test_support::mixed_document()).unwrap();
    for (target, font_size, converted) in [("mathtype", "1.0", 3), ("omml", "200.0", 2)] {
        let destination = directory.path().join(format!("{target}.custom-extension"));
        let output = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
            .arg(&source)
            .args(["--to", target, "--font-size", font_size, "--output"])
            .arg(&destination)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8(output.stdout)
            .unwrap()
            .contains(&format!("Converted {converted}/{converted}")));
        assert!(destination.is_file());
        let mut archive = zip::ZipArchive::new(std::fs::File::open(destination).unwrap()).unwrap();
        assert!(archive.by_name("word/document.xml").is_ok());
    }
}

#[test]
fn executable_rejects_font_sizes_outside_the_service_bounds() {
    for size in ["0.5", "201"] {
        let output = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
            .args(["input.docx", "--font-size", size])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .contains("font size must be between 1.0 and 200.0 points"));
    }
}

#[test]
fn physics_worksheet_from_cli() {
    let dir = tempfile::tempdir().unwrap();
    let mut input = dir.path().join("Vật lý.docx");
    std::fs::write(&input, eqntide::docx::test_support::physics_worksheet()).unwrap();
    for (target, found) in [("mathtype", 4), ("omml", 3)] {
        let output = dir.path().join(format!("{target}.docx"));
        let result = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
            .arg(&input)
            .args(["--to", target, "--output"])
            .arg(&output)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stdout).contains(&format!("Converted 3/{found}")),
            "{result:?}"
        );
        eqntide::docx::test_support::assert_physics_worksheet(
            &std::fs::read(&output).unwrap(),
            target,
        );
        input = output;
    }
}
