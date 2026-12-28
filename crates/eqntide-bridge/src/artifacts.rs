//! Atomic publication and caller-owned lifetime of add-in preview artifacts.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use eqntide::service::{ArtifactKind, ConvertSnippetResponse, ServiceError, ServiceErrorKind};

use super::protocol;

/// Resolve the per-user directory for temporary `.emf`, `.png`, and `.pptx` preview files.
#[cfg(test)]
pub(crate) fn preview_dir_path() -> PathBuf {
    preview_dir_path_with(eqntide::config::data_local_dir(), &std::env::temp_dir())
}

/// Ensure the per-user preview directory exists with private (`0700` on Unix) permissions.
pub(crate) fn ensure_preview_dir() -> io::Result<PathBuf> {
    #[cfg(unix)]
    {
        ensure_preview_dir_with(
            eqntide::config::data_local_dir(),
            &std::env::temp_dir(),
            eqntide::config::effective_uid(),
        )
    }
    #[cfg(not(unix))]
    {
        let dir = preview_dir_path_with(eqntide::config::data_local_dir(), &std::env::temp_dir());
        eqntide::config::ensure_private_dir(&dir)?;
        Ok(dir)
    }
}

/// Publish encoded snippet artifacts and keep completed paths alive for the host.
pub(super) fn publish_snippet(
    output: ConvertSnippetResponse,
) -> Result<protocol::ConvertSnippetResponse, ServiceError> {
    let directory = ensure_preview_dir().map_err(|error| ServiceError {
        kind: ServiceErrorKind::Execution,
        message: format!("failed to prepare preview directory: {error}"),
    })?;
    let stem = format!("eqntide_snippet_{}", uuid::Uuid::new_v4());
    publish_snippet_in(&directory, &stem, output)
}

/// Publish a new TikZ preview under the same lifetime policy as equation snippets.
pub(crate) fn publish_tikz_png(bytes: &[u8]) -> io::Result<String> {
    let directory = ensure_preview_dir()?;
    let path = directory.join(format!("eqntide_snippet_{}.png", uuid::Uuid::new_v4()));
    publish_new(&path, bytes)?;
    Ok(path.to_string_lossy().into_owned())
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

fn preview_dir_path_with(data_local: Option<PathBuf>, temp_root: &Path) -> PathBuf {
    if let Some(dir) = data_local {
        return dir.join("previews");
    }
    #[cfg(unix)]
    {
        temp_root.join(format!(
            "eqntide-previews-{}",
            eqntide::config::effective_uid()
        ))
    }
    #[cfg(not(unix))]
    {
        let user_tag = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .ok()
            .map(|raw| {
                raw.chars()
                    .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
                    .take(32)
                    .collect::<String>()
            })
            .filter(|sanitized| !sanitized.is_empty())
            .unwrap_or_else(|| format!("pid-{}", std::process::id()));
        temp_root.join(format!("eqntide-previews-{user_tag}"))
    }
}

#[cfg(unix)]
fn ensure_preview_dir_with(
    data_local: Option<PathBuf>,
    temp_root: &Path,
    expected_uid: u32,
) -> io::Result<PathBuf> {
    let dir = preview_dir_path_with(data_local, temp_root);
    eqntide::config::ensure_private_dir_with_owner(&dir, expected_uid)?;
    Ok(dir)
}

fn publish_snippet_in(
    directory: &Path,
    stem: &str,
    output: ConvertSnippetResponse,
) -> Result<protocol::ConvertSnippetResponse, ServiceError> {
    let mut response = protocol::ConvertSnippetResponse {
        status: "ok".into(),
        result: output.result,
        output: protocol::SnippetOutput {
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
        },
    };
    let mut published: Vec<PathBuf> = Vec::new();
    for artifact in output.artifacts {
        let path = directory.join(format!("{stem}.{}", artifact.kind.extension()));
        if let Err(error) = publish_new(&path, &artifact.bytes) {
            if artifact.best_effort {
                response.output.width_pt = None;
                response.output.height_pt = None;
                response.output.depth_pt = None;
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
            ArtifactKind::Emf => response.output.emf_path = Some(serialized),
            ArtifactKind::Png => response.output.png_path = Some(serialized),
            ArtifactKind::Pptx => response.output.pptx_path = Some(serialized),
        }
        published.push(path);
    }
    if response.result.is_empty() && response.output.target_mode.as_deref() == Some("mathtype") {
        if let Some(path) = &response.output.emf_path {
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
            std::fs::read(response.output.emf_path.as_ref().unwrap()).unwrap(),
            b"vector"
        );
        assert_eq!(
            std::fs::read(response.output.png_path.as_ref().unwrap()).unwrap(),
            b"raster"
        );
        assert_eq!(response.result, *response.output.emf_path.as_ref().unwrap());
        super::super::session::sweep_stale_snippet_files_in(
            directory.path(),
            std::time::Duration::ZERO,
        );
        assert!(!Path::new(response.output.emf_path.as_ref().unwrap()).exists());
        assert!(!Path::new(response.output.png_path.as_ref().unwrap()).exists());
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
        assert!(response.output.emf_path.is_none());
        assert!(response.output.width_pt.is_none());
    }

    #[test]
    fn preview_dir_is_private_and_not_root_temp_dir() {
        let root = tempfile::tempdir().unwrap();
        let data_dir = root.path().join("eqntide-data");
        let resolved = preview_dir_path_with(Some(data_dir), root.path());
        assert_ne!(resolved, std::env::temp_dir());
        eqntide::config::ensure_private_dir(&resolved).expect("create preview dir");
        assert!(resolved.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&resolved).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "expected 0700 preview dir, got {mode:o}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_preview_fallback_verifies_ownership_type_and_permissions_before_publish_or_sweep() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let uid = eqntide::config::effective_uid();
        let other_uid = if uid == 0 { 1 } else { 0 };

        // 1. Owned fallback directory is created / tightened to 0700 before publish and sweep.
        let owned_temp = tempfile::tempdir().unwrap();
        let fallback_owned = preview_dir_path_with(None, owned_temp.path());
        std::fs::create_dir_all(&fallback_owned).unwrap();
        std::fs::set_permissions(&fallback_owned, std::fs::Permissions::from_mode(0o755)).unwrap();
        let verified = ensure_preview_dir_with(None, owned_temp.path(), uid).unwrap();
        assert_eq!(verified, fallback_owned);
        assert_eq!(
            std::fs::metadata(&verified).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let published = publish_snippet_in(&verified, "eqntide_snippet_owned", picture()).unwrap();
        assert!(Path::new(published.output.emf_path.as_ref().unwrap()).is_file());
        super::super::session::sweep_stale_snippet_files_in(&verified, std::time::Duration::ZERO);
        assert!(!Path::new(published.output.emf_path.as_ref().unwrap()).exists());

        // 2. Symlink at fallback path aborts before publish or sweep without modifying target.
        let symlink_temp = tempfile::tempdir().unwrap();
        let target_dir = symlink_temp.path().join("target");
        std::fs::create_dir(&target_dir).unwrap();
        std::fs::set_permissions(&target_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let victim_file = target_dir.join("eqntide_snippet_victim.emf");
        std::fs::write(&victim_file, b"keep").unwrap();
        let fallback_link = preview_dir_path_with(None, symlink_temp.path());
        symlink(&target_dir, &fallback_link).unwrap();
        assert!(ensure_preview_dir_with(None, symlink_temp.path(), uid).is_err());
        assert_eq!(
            std::fs::metadata(&target_dir).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(std::fs::read(&victim_file).unwrap(), b"keep");

        // 3. Regular file at fallback path is rejected.
        let file_temp = tempfile::tempdir().unwrap();
        let fallback_file = preview_dir_path_with(None, file_temp.path());
        std::fs::write(&fallback_file, b"not-a-dir").unwrap();
        assert!(ensure_preview_dir_with(None, file_temp.path(), uid).is_err());

        // 4. Foreign ownership is rejected with PermissionDenied without altering permissions.
        let foreign_temp = tempfile::tempdir().unwrap();
        let fallback_foreign = preview_dir_path_with(None, foreign_temp.path());
        std::fs::create_dir(&fallback_foreign).unwrap();
        std::fs::set_permissions(&fallback_foreign, std::fs::Permissions::from_mode(0o750))
            .unwrap();
        let foreign_err = ensure_preview_dir_with(None, foreign_temp.path(), other_uid)
            .expect_err("foreign owner must fail");
        assert_eq!(foreign_err.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            std::fs::metadata(&fallback_foreign)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o750
        );

        // 5. Permission failure creating fallback directory propagates cleanly.
        if uid != 0 {
            let readonly_temp = tempfile::tempdir().unwrap();
            let unwritable_root = readonly_temp.path().join("readonly");
            std::fs::create_dir(&unwritable_root).unwrap();
            std::fs::set_permissions(&unwritable_root, std::fs::Permissions::from_mode(0o500))
                .unwrap();
            assert!(ensure_preview_dir_with(None, &unwritable_root, uid).is_err());
            std::fs::set_permissions(&unwritable_root, std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
    }
}
