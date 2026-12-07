//! Stable EqnTide directory identity and managed state locations.

use std::path::PathBuf;

/// Default subdirectory for privacy-safe reports.
pub const ERROR_REPORTS_DIR_NAME: &str = "error-reports";

/// Platform configuration directory, retaining the original application identity.
pub fn config_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|directories| directories.config_dir().to_path_buf())
}

/// Platform local-data directory for tokens, logs, IPC and reports.
pub fn data_local_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|directories| directories.data_local_dir().to_path_buf())
}

/// Return the shared `settings.json` path used by Desktop, Bridge, and CLI.
pub fn settings_json_path() -> Option<PathBuf> {
    config_dir().map(|directory| directory.join("settings.json"))
}

/// Return the default per-user error report directory (`<data_local_dir>/error-reports`).
pub fn default_error_report_dir() -> Option<PathBuf> {
    data_local_dir().map(|directory| directory.join(ERROR_REPORTS_DIR_NAME))
}

/// Return the effective Unix user ID of the current process.
#[cfg(unix)]
pub fn effective_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// Create a private application directory and verify the opened directory before use.
pub fn ensure_private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        ensure_private_dir_with_owner(dir, effective_uid())
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(dir)
}

/// Create or open `dir` without following symlinks, verify `expected_uid`, and enforce mode `0700`.
#[cfg(unix)]
pub fn ensure_private_dir_with_owner(
    dir: &std::path::Path,
    expected_uid: u32,
) -> std::io::Result<()> {
    use rustix::fs::{open, Mode, OFlags};
    use std::os::unix::fs::DirBuilderExt;

    if let Ok(metadata) = std::fs::symlink_metadata(dir) {
        if metadata.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "private directory path must not be a symlink",
            ));
        }
        if !metadata.file_type().is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "private directory path is not a directory",
            ));
        }
    }

    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let directory = std::fs::File::from(open(
        dir,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    restrict_owned_directory(&directory, rustix::process::Uid::from_raw(expected_uid))
}

#[cfg(unix)]
fn restrict_owned_directory(
    directory: &std::fs::File,
    owner: rustix::process::Uid,
) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if directory.metadata()?.uid() != owner.as_raw() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "private directory belongs to another user",
        ));
    }
    directory.set_permissions(std::fs::Permissions::from_mode(0o700))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn mismatched_owner_is_rejected_before_chmod() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let directory = std::fs::File::open(temp.path()).unwrap();
        let metadata = directory.metadata().unwrap();
        let other = if metadata.uid() == 0 {
            rustix::process::Uid::from_raw(1)
        } else {
            rustix::process::Uid::ROOT
        };
        directory
            .set_permissions(std::fs::Permissions::from_mode(0o750))
            .unwrap();
        assert_eq!(
            restrict_owned_directory(&directory, other)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(directory.metadata().unwrap().mode() & 0o777, 0o750);
    }
}
