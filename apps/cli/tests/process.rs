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
            assert_eq!(
                stdout,
                format!("eqntide-cli {}\n", env!("CARGO_PKG_VERSION"))
            );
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
    for (target, converted) in [("mathtype", 3), ("omml", 2)] {
        let destination = directory.path().join(format!("{target}.custom-extension"));
        let output = Command::new(env!("CARGO_BIN_EXE_eqntide-cli"))
            .arg(&source)
            .args(["--to", target, "--output"])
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
