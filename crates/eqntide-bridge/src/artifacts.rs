//! Atomic publication and caller-owned lifetime of add-in preview artifacts.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use eqntide::service::{ArtifactKind, ConvertSnippetResponse, ServiceError, ServiceErrorKind};

use super::protocol;

/// Publish encoded snippet artifacts and keep completed paths alive for the host.
pub(super) fn publish_snippet(
    output: ConvertSnippetResponse,
) -> Result<protocol::ConvertSnippetResponse, ServiceError> {
    let stem = format!("eqntide_snippet_{}", uuid::Uuid::new_v4());
    publish_snippet_in(&std::env::temp_dir(), &stem, output)
}

/// Replace a session artifact atomically without exposing incomplete bytes.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "artifact requires a parent directory",
        )
    })?)?;
    staged.write_all(bytes)?;
    staged.flush()?;
    staged.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn publish_snippet_in(
    directory: &Path,
    stem: &str,
    output: ConvertSnippetResponse,
) -> Result<protocol::ConvertSnippetResponse, ServiceError> {
    let mut response = protocol::ConvertSnippetResponse {
        status: "ok".into(),
        result: output.result,
        target_mode: output.target_mode,
        emf_path: None,
        png_path: None,
        pptx_path: None,
        omml: output.omml,
        mathml: output.mathml,
        latex: output.latex,
        width_pt: output.width_pt,
        height_pt: output.height_pt,
        depth_pt: output.depth_pt,
    };
    let mut published: Vec<PathBuf> = Vec::new();
    for artifact in output.artifacts {
        let path = directory.join(format!("{stem}.{}", artifact.kind.extension()));
        if let Err(error) = publish_new(&path, &artifact.bytes) {
            if artifact.best_effort {
                response.width_pt = None;
                response.height_pt = None;
                response.depth_pt = None;
                continue;
            }
            for previous in published {
                let _ = std::fs::remove_file(previous);
            }
            return Err(ServiceError {
                kind: ServiceErrorKind::Execution,
                message: format!(
                    "failed to write {}: {error}",
                    artifact.kind.extension().to_ascii_uppercase()
                ),
            });
        }
        let serialized = path.to_string_lossy().into_owned();
        match artifact.kind {
            ArtifactKind::Emf => response.emf_path = Some(serialized),
            ArtifactKind::Png => response.png_path = Some(serialized),
            ArtifactKind::Pptx => response.pptx_path = Some(serialized),
        }
        published.push(path);
    }
    if response.result.is_empty() && response.target_mode.as_deref() == Some("mathtype") {
        if let Some(path) = &response.emf_path {
            response.result.clone_from(path);
        }
    }
    Ok(response)
}

fn publish_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "artifact requires a parent directory",
        )
    })?)?;
    staged.write_all(bytes)?;
    staged.flush()?;
    staged
        .persist_noclobber(path)
        .map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eqntide::service::GeneratedArtifact;

    fn picture() -> ConvertSnippetResponse {
        ConvertSnippetResponse {
            target_mode: Some("mathtype".into()),
            artifacts: vec![
                GeneratedArtifact {
                    kind: ArtifactKind::Emf,
                    bytes: b"vector".to_vec(),
                    best_effort: false,
                },
                GeneratedArtifact {
                    kind: ArtifactKind::Png,
                    bytes: b"raster".to_vec(),
                    best_effort: false,
                },
            ],
            width_pt: Some(12.0),
            ..Default::default()
        }
    }

    #[test]
    fn published_paths_survive_return_and_expiry_removes_only_owned_files() {
        let directory = tempfile::tempdir().unwrap();
        let unrelated = directory.path().join("unrelated.txt");
        std::fs::write(&unrelated, b"keep").unwrap();
        let response =
            publish_snippet_in(directory.path(), "eqntide_snippet_test", picture()).unwrap();
        assert_eq!(
            std::fs::read(response.emf_path.as_ref().unwrap()).unwrap(),
            b"vector"
        );
        assert_eq!(
            std::fs::read(response.png_path.as_ref().unwrap()).unwrap(),
            b"raster"
        );
        assert_eq!(response.result, *response.emf_path.as_ref().unwrap());
        super::super::session::sweep_stale_snippet_files_in(
            directory.path(),
            std::time::Duration::ZERO,
        );
        assert!(!Path::new(response.emf_path.as_ref().unwrap()).exists());
        assert!(!Path::new(response.png_path.as_ref().unwrap()).exists());
        assert_eq!(std::fs::read(unrelated).unwrap(), b"keep");
    }

    #[test]
    fn failed_second_artifact_rolls_back_only_new_files() {
        let directory = tempfile::tempdir().unwrap();
        let collision = directory.path().join("eqntide_snippet_test.png");
        std::fs::create_dir(&collision).unwrap();
        let error =
            publish_snippet_in(directory.path(), "eqntide_snippet_test", picture()).unwrap_err();
        assert_eq!(error.kind, ServiceErrorKind::Execution);
        assert!(error.message.starts_with("failed to write PNG:"));
        assert!(!directory.path().join("eqntide_snippet_test.emf").exists());
        assert!(collision.is_dir());
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn optional_publication_failure_keeps_the_flat_opc_result() {
        let directory = tempfile::tempdir().unwrap();
        let unavailable = directory.path().join("not-a-directory");
        std::fs::write(&unavailable, b"keep").unwrap();
        let output = ConvertSnippetResponse {
            result: "flat-opc".into(),
            width_pt: Some(12.0),
            artifacts: vec![GeneratedArtifact {
                kind: ArtifactKind::Emf,
                bytes: vec![1],
                best_effort: true,
            }],
            ..Default::default()
        };
        let response = publish_snippet_in(&unavailable, "eqntide_snippet_test", output).unwrap();
        assert_eq!(response.result, "flat-opc");
        assert!(response.emf_path.is_none());
        assert!(response.width_pt.is_none());
    }
}
