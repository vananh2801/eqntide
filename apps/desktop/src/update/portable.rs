//! Safe Linux portable `.tar.gz` extraction, rollback-protected replacement, and session refresh.

use super::UpdateInstallOutcome;
use crate::{i18n::TextKey, status::StatusMessage};
#[cfg(target_os = "linux")]
use flate2::read::GzDecoder;
#[cfg(target_os = "linux")]
use std::io::Read;
use std::path::Path;
#[cfg(any(target_os = "linux", test))]
use std::path::{Component, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;

#[cfg(target_os = "linux")]
const MAX_TAR_METADATA_BYTES: u64 = 1024 * 1024;

/// Executes a verified portable `.tar.gz` update under `install_dir`.
#[cfg(not(target_os = "linux"))]
pub(super) fn run_linux_portable_install(
    _staged_archive: &Path,
    _install_dir: &Path,
) -> Result<UpdateInstallOutcome, StatusMessage> {
    Err(TextKey::UpdatePortableLinuxOnly.into())
}

/// Executes a verified portable `.tar.gz` update under `install_dir`.
#[cfg(target_os = "linux")]
pub(super) fn run_linux_portable_install(
    staged_archive: &Path,
    install_dir: &Path,
) -> Result<UpdateInstallOutcome, StatusMessage> {
    apply_portable_tar_gz_update(staged_archive, install_dir, true)
}

/// Validates an archive entry path, ensuring it stays within a single top-level directory.
#[cfg(any(target_os = "linux", test))]
pub(super) fn validate_archive_entry_path(
    raw_path: &str,
    expected_root: &mut Option<String>,
) -> Result<Option<PathBuf>, StatusMessage> {
    let clean = validate_relative_path_no_escape(raw_path)?;
    let mut parts = clean.components();
    let Some(Component::Normal(first)) = parts.next() else {
        return Err(StatusMessage::with_detail(
            TextKey::UpdatePortableMalformedPath,
            "raw_path",
            raw_path,
        ));
    };
    let top_name = first.to_string_lossy().into_owned();
    if let Some(root_name) = expected_root.as_ref() {
        if *root_name != top_name {
            return Err(StatusMessage::format(
                TextKey::UpdatePortableEscapingEntry,
                &[("raw_path", raw_path), ("root_name", root_name)],
            ));
        }
    } else {
        *expected_root = Some(top_name);
    }

    let rest: PathBuf = parts.collect();
    if rest.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(rest))
    }
}

/// Validates that a symlink target relative to `entry_rel_path`'s parent stays inside the root.
#[cfg(any(target_os = "linux", test))]
pub(super) fn validate_symlink_target(
    entry_rel_path: &Path,
    link_target: &str,
) -> Result<PathBuf, StatusMessage> {
    if link_target.is_empty() || link_target.contains('\0') || link_target.starts_with(['/', '\\'])
    {
        return Err(StatusMessage::format(
            TextKey::UpdatePortableUnsafeLink,
            &[
                ("link_target", link_target),
                ("path", &entry_rel_path.display().to_string()),
            ],
        ));
    }

    let mut stack: Vec<std::ffi::OsString> = Vec::new();
    if let Some(parent) = entry_rel_path.parent() {
        for component in parent.components() {
            if let Component::Normal(part) = component {
                stack.push(part.to_os_string());
            }
        }
    }

    for component in Path::new(link_target).components() {
        match component {
            Component::Normal(part) => stack.push(part.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.pop().is_none() {
                    return Err(StatusMessage::format(
                        TextKey::UpdatePortableEscapingLink,
                        &[
                            ("link_target", link_target),
                            ("path", &entry_rel_path.display().to_string()),
                        ],
                    ));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(StatusMessage::format(
                    TextKey::UpdatePortableRootedLink,
                    &[
                        ("link_target", link_target),
                        ("path", &entry_rel_path.display().to_string()),
                    ],
                ));
            }
        }
    }

    Ok(stack.into_iter().collect())
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct PaxOverrides {
    path: Option<String>,
    linkpath: Option<String>,
    size: Option<u64>,
}

#[cfg(target_os = "linux")]
enum PendingLink {
    Symlink {
        rel_path: PathBuf,
        raw_target: String,
        resolved_target_rel: PathBuf,
    },
    Hardlink {
        rel_path: PathBuf,
        target_rel: PathBuf,
    },
}

#[cfg(target_os = "linux")]
fn apply_portable_tar_gz_update(
    staged_archive: &Path,
    install_dir: &Path,
    run_session_refresh: bool,
) -> Result<UpdateInstallOutcome, StatusMessage> {
    let stage_temp = tempfile::Builder::new()
        .prefix(".eqntide-update-stage-")
        .tempdir_in(install_dir)
        .map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableStagingFailed, "err", err)
        })?;
    let stage_root = stage_temp.path();

    extract_portable_tar_gz(staged_archive, stage_root)?;

    let staged_desktop = stage_root.join("eqntide-desktop");
    let staged_cli = stage_root.join("eqntide-cli");
    if !staged_desktop.is_file() || !staged_cli.is_file() {
        return Err(TextKey::UpdatePortableMissingBinaries.into());
    }

    ensure_executable(&staged_desktop)?;
    ensure_executable(&staged_cli)?;
    for rel_script in [
        "install-user.sh",
        "scripts/install-addin.sh",
        "scripts/install-bridge-service.sh",
    ] {
        let candidate = stage_root.join(rel_script);
        if candidate.is_file() {
            ensure_executable(&candidate)?;
        }
    }

    swap_staged_tree_with_rollback(stage_root, install_dir)?;

    if run_session_refresh {
        refresh_portable_integrations(install_dir);
    }

    Ok(UpdateInstallOutcome::ReadyToRestart(Some(
        install_dir.join("eqntide-desktop"),
    )))
}

#[cfg(target_os = "linux")]
fn ensure_executable(path: &Path) -> Result<(), StatusMessage> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = std::fs::metadata(path).map_err(|err| {
        StatusMessage::format(
            TextKey::UpdatePortableReadPermissions,
            &[
                ("path", &path.display().to_string()),
                ("err", &err.to_string()),
            ],
        )
    })?;
    let mut perms = metadata.permissions();
    let mode = perms.mode();
    if mode & 0o111 == 0 {
        perms.set_mode(mode | 0o755);
        std::fs::set_permissions(path, perms).map_err(|err| {
            StatusMessage::format(
                TextKey::UpdatePortableExecutablePermissions,
                &[
                    ("path", &path.display().to_string()),
                    ("err", &err.to_string()),
                ],
            )
        })?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn swap_staged_tree_with_rollback(
    stage_root: &Path,
    install_dir: &Path,
) -> Result<(), StatusMessage> {
    let backup_temp = tempfile::Builder::new()
        .prefix(".eqntide-update-backup-")
        .tempdir_in(install_dir)
        .map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableBackupDirectory, "err", err)
        })?;
    let backup_root = backup_temp.path();

    let mut staged_names = Vec::new();
    let entries = std::fs::read_dir(stage_root).map_err(|err| {
        StatusMessage::with_detail(TextKey::UpdatePortableReadStaging, "err", err)
    })?;
    for entry in entries {
        let entry = entry.map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableReadEntry, "err", err)
        })?;
        staged_names.push(entry.file_name());
    }
    staged_names.sort();

    let mut swapped: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for name in staged_names {
        let src = stage_root.join(&name);
        let dst = install_dir.join(&name);
        let backup = if dst.exists() || dst.symlink_metadata().is_ok() {
            let backup_path = backup_root.join(&name);
            if let Err(err) = std::fs::rename(&dst, &backup_path) {
                rollback_swapped(&swapped);
                return Err(StatusMessage::format(
                    TextKey::UpdatePortableBackupFailed,
                    &[
                        ("path", &dst.display().to_string()),
                        ("err", &err.to_string()),
                    ],
                ));
            }
            Some(backup_path)
        } else {
            None
        };

        if let Err(err) = std::fs::rename(&src, &dst) {
            if let Some(ref backup_path) = backup {
                let _ = std::fs::rename(backup_path, &dst);
            }
            rollback_swapped(&swapped);
            return Err(StatusMessage::format(
                TextKey::UpdatePortableInstallFailed,
                &[
                    ("path", &dst.display().to_string()),
                    ("err", &err.to_string()),
                ],
            ));
        }
        swapped.push((dst, backup));
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn rollback_swapped(swapped: &[(PathBuf, Option<PathBuf>)]) {
    for (dst, backup) in swapped.iter().rev() {
        if dst.is_dir() && !dst.is_symlink() {
            let _ = std::fs::remove_dir_all(dst);
        } else {
            let _ = std::fs::remove_file(dst);
        }
        if let Some(backup_path) = backup {
            let _ = std::fs::rename(backup_path, dst);
        }
    }
}

#[cfg(target_os = "linux")]
fn refresh_portable_integrations(install_dir: &Path) {
    let addin_script = install_dir.join("scripts/install-addin.sh");
    if addin_script.is_file() {
        let _ = Command::new("bash").arg(&addin_script).output();
    }

    let service_script = install_dir.join("scripts/install-bridge-service.sh");
    if service_script.is_file() && has_user_bridge_service_unit() {
        let _ = Command::new("bash")
            .arg(&service_script)
            .arg("--ensure")
            .output();
    }
}

#[cfg(target_os = "linux")]
fn has_user_bridge_service_unit() -> bool {
    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|val| !val.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    config_root.is_some_and(|root| root.join("systemd/user/eqntide.service").is_file())
}

#[cfg(target_os = "linux")]
fn extract_portable_tar_gz(archive_path: &Path, stage_root: &Path) -> Result<(), StatusMessage> {
    use std::os::unix::fs::PermissionsExt;

    let file = std::fs::File::open(archive_path).map_err(|err| {
        StatusMessage::with_detail(TextKey::UpdatePortableOpenArchive, "err", err)
    })?;
    let mut decoder = GzDecoder::new(file);

    let mut expected_root: Option<String> = None;
    let mut pax_overrides = PaxOverrides::default();
    let mut gnu_long_name: Option<String> = None;
    let mut gnu_long_link: Option<String> = None;
    let mut pending_links: Vec<PendingLink> = Vec::new();

    loop {
        let mut header = [0_u8; 512];
        if !read_exact_or_eof(&mut decoder, &mut header)? {
            break;
        }
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        verify_tar_checksum(&header)?;

        let type_flag = header[156];
        let mut size = parse_tar_size(&header[124..136])?;
        if let Some(pax_size) = pax_overrides.size.take() {
            size = pax_size;
        }

        let mut raw_name = parse_ustar_name(&header);
        if let Some(long_name) = gnu_long_name.take() {
            raw_name = long_name;
        }
        if let Some(pax_path) = pax_overrides.path.take() {
            raw_name = pax_path;
        }

        let mut link_name = parse_cstr(&header[157..257]);
        if let Some(long_link) = gnu_long_link.take() {
            link_name = long_link;
        }
        if let Some(pax_link) = pax_overrides.linkpath.take() {
            link_name = pax_link;
        }

        let mode = parse_tar_octal(&header[100..108]).unwrap_or(0o644) as u32 & 0o777;

        match type_flag {
            b'x' => {
                let data = read_tar_metadata_padded(&mut decoder, size)?;
                pax_overrides = parse_pax_records(&data)?;
                continue;
            }
            b'g' => {
                let _ = read_tar_metadata_padded(&mut decoder, size)?;
                continue;
            }
            b'L' => {
                let data = read_tar_metadata_padded(&mut decoder, size)?;
                gnu_long_name = Some(
                    String::from_utf8_lossy(&data)
                        .trim_end_matches('\0')
                        .to_string(),
                );
                continue;
            }
            b'K' => {
                let data = read_tar_metadata_padded(&mut decoder, size)?;
                gnu_long_link = Some(
                    String::from_utf8_lossy(&data)
                        .trim_end_matches('\0')
                        .to_string(),
                );
                continue;
            }
            _ => {}
        }

        let Some(rel_path) = validate_archive_entry_path(&raw_name, &mut expected_root)? else {
            if size > 0 {
                let _ = read_tar_metadata_padded(&mut decoder, size)?;
            }
            continue;
        };
        ensure_no_symlink_ancestors(stage_root, &rel_path)?;
        let dest_path = stage_root.join(&rel_path);

        match type_flag {
            b'5' => {
                if size > 0 {
                    let _ = read_tar_metadata_padded(&mut decoder, size)?;
                }
                std::fs::create_dir_all(&dest_path).map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableCreateDirectory,
                        &[
                            ("path", &dest_path.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
            }
            b'0' | 0 => {
                if let Some(parent) = dest_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        StatusMessage::format(
                            TextKey::UpdatePortableCreateParent,
                            &[
                                ("path", &parent.display().to_string()),
                                ("err", &err.to_string()),
                            ],
                        )
                    })?;
                }
                let mut out_file = std::fs::File::create(&dest_path).map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableCreateFile,
                        &[
                            ("path", &dest_path.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
                copy_tar_data_padded(&mut decoder, size, &mut out_file)?;
                let effective_mode = if mode == 0 { 0o644 } else { mode };
                std::fs::set_permissions(
                    &dest_path,
                    std::fs::Permissions::from_mode(effective_mode),
                )
                .map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableSetPermissions,
                        &[
                            ("path", &dest_path.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
            }
            b'2' => {
                if size > 0 {
                    let _ = read_tar_metadata_padded(&mut decoder, size)?;
                }
                let resolved_target_rel = validate_symlink_target(&rel_path, &link_name)?;
                pending_links.push(PendingLink::Symlink {
                    rel_path,
                    raw_target: link_name,
                    resolved_target_rel,
                });
            }
            b'1' => {
                if size > 0 {
                    let _ = read_tar_metadata_padded(&mut decoder, size)?;
                }
                let Some(target_rel) = validate_archive_entry_path(&link_name, &mut expected_root)?
                else {
                    return Err(StatusMessage::with_detail(
                        TextKey::UpdatePortableHardlinkRoot,
                        "link_name",
                        link_name,
                    ));
                };
                pending_links.push(PendingLink::Hardlink {
                    rel_path,
                    target_rel,
                });
            }
            other => {
                return Err(StatusMessage::format(
                    TextKey::UpdatePortableUnsupportedType,
                    &[
                        ("entry_type", &char::from(other).to_string()),
                        ("path", &raw_name),
                    ],
                ));
            }
        }
    }

    for link in pending_links {
        match link {
            PendingLink::Symlink {
                rel_path,
                raw_target,
                resolved_target_rel,
            } => {
                ensure_no_symlink_ancestors(stage_root, &rel_path)?;
                ensure_no_symlink_ancestors(stage_root, &resolved_target_rel)?;
                let dest_path = stage_root.join(&rel_path);
                if let Some(parent) = dest_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        StatusMessage::format(
                            TextKey::UpdatePortableCreateLinkParent,
                            &[
                                ("path", &parent.display().to_string()),
                                ("err", &err.to_string()),
                            ],
                        )
                    })?;
                }
                std::os::unix::fs::symlink(&raw_target, &dest_path).map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableCreateSymlink,
                        &[
                            ("path", &dest_path.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
            }
            PendingLink::Hardlink {
                rel_path,
                target_rel,
            } => {
                ensure_no_symlink_ancestors(stage_root, &rel_path)?;
                ensure_no_symlink_ancestors(stage_root, &target_rel)?;
                let target_path = stage_root.join(&target_rel);
                let target_meta = std::fs::symlink_metadata(&target_path).map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableHardlinkMissing,
                        &[
                            ("path", &target_rel.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
                if !target_meta.file_type().is_file() {
                    return Err(StatusMessage::with_detail(
                        TextKey::UpdatePortableHardlinkNonregular,
                        "path",
                        target_rel.display(),
                    ));
                }
                let dest_path = stage_root.join(&rel_path);
                if let Some(parent) = dest_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        StatusMessage::format(
                            TextKey::UpdatePortableCreateLinkParent,
                            &[
                                ("path", &parent.display().to_string()),
                                ("err", &err.to_string()),
                            ],
                        )
                    })?;
                }
                std::fs::hard_link(&target_path, &dest_path).map_err(|err| {
                    StatusMessage::format(
                        TextKey::UpdatePortableCreateHardlink,
                        &[
                            ("path", &dest_path.display().to_string()),
                            ("err", &err.to_string()),
                        ],
                    )
                })?;
            }
        }
    }

    let _ = decoder.read(&mut [0_u8; 1]);
    Ok(())
}

#[cfg(target_os = "linux")]
fn ensure_no_symlink_ancestors(stage_root: &Path, rel_path: &Path) -> Result<(), StatusMessage> {
    let mut current = stage_root.to_path_buf();
    for component in rel_path.components() {
        current.push(component);
        if let Ok(metadata) = std::fs::symlink_metadata(&current) {
            if metadata.file_type().is_symlink() {
                return Err(StatusMessage::with_detail(
                    TextKey::UpdatePortableSymlinkComponent,
                    "path",
                    current.display(),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn parse_pax_records(data: &[u8]) -> Result<PaxOverrides, StatusMessage> {
    let text = std::str::from_utf8(data)
        .map_err(|_| StatusMessage::from(TextKey::UpdatePortablePaxUtf8))?;
    let mut overrides = PaxOverrides::default();
    let mut rest = text;
    while !rest.is_empty() {
        let Some((len_str, _after_space)) = rest.split_once(' ') else {
            return Err(TextKey::UpdatePortablePaxRecord.into());
        };
        let record_len: usize = len_str
            .parse()
            .map_err(|_| StatusMessage::from(TextKey::UpdatePortablePaxLength))?;
        if record_len <= len_str.len() + 1 || record_len > rest.len() {
            return Err(TextKey::UpdatePortablePaxBounds.into());
        }
        let record_body = &rest[len_str.len() + 1..record_len];
        let trimmed = record_body.strip_suffix('\n').unwrap_or(record_body);
        if let Some((key, value)) = trimmed.split_once('=') {
            match key {
                "path" => overrides.path = Some(value.to_string()),
                "linkpath" => overrides.linkpath = Some(value.to_string()),
                "size" => {
                    overrides.size = Some(
                        value
                            .parse()
                            .map_err(|_| StatusMessage::from(TextKey::UpdatePortablePaxSize))?,
                    );
                }
                _ => {}
            }
        }
        rest = &rest[record_len..];
    }
    Ok(overrides)
}

#[cfg(target_os = "linux")]
fn read_exact_or_eof(reader: &mut impl Read, buf: &mut [u8]) -> Result<bool, StatusMessage> {
    let mut filled = 0;
    while filled < buf.len() {
        let count = reader.read(&mut buf[filled..]).map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableReadArchive, "err", err)
        })?;
        if count == 0 {
            if filled == 0 {
                return Ok(false);
            }
            return Err(TextKey::UpdatePortableUnexpectedEof.into());
        }
        filled += count;
    }
    Ok(true)
}

#[cfg(target_os = "linux")]
fn verify_tar_checksum(header: &[u8; 512]) -> Result<(), StatusMessage> {
    let expected = parse_tar_octal(&header[148..156])
        .ok_or_else(|| StatusMessage::from(TextKey::UpdatePortableChecksumField))?;
    let mut actual: u64 = 0;
    for (idx, byte) in header.iter().enumerate() {
        let effective = if (148..156).contains(&idx) {
            b' '
        } else {
            *byte
        };
        actual += u64::from(effective);
    }
    if actual != expected {
        return Err(TextKey::UpdatePortableChecksumCorrupt.into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn parse_tar_octal(field: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(field).ok()?;
    let trimmed = text.trim_matches(|ch| ch == '\0' || ch == ' ');
    if trimmed.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(trimmed, 8).ok()
}

#[cfg(target_os = "linux")]
fn parse_tar_size(field: &[u8]) -> Result<u64, StatusMessage> {
    if field[0] & 0x80 != 0 {
        let mut value: u64 = u64::from(field[0] & 0x7F);
        for byte in &field[1..] {
            value = (value << 8) | u64::from(*byte);
        }
        return Ok(value);
    }
    parse_tar_octal(field).ok_or_else(|| StatusMessage::from(TextKey::UpdatePortableTarSize))
}

#[cfg(target_os = "linux")]
fn parse_cstr(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

#[cfg(target_os = "linux")]
fn parse_ustar_name(header: &[u8; 512]) -> String {
    let name = parse_cstr(&header[0..100]);
    let prefix = parse_cstr(&header[345..500]);
    if prefix.is_empty() {
        name
    } else {
        format!("{prefix}/{name}")
    }
}

#[cfg(target_os = "linux")]
fn read_tar_metadata_padded(reader: &mut impl Read, size: u64) -> Result<Vec<u8>, StatusMessage> {
    if size > MAX_TAR_METADATA_BYTES {
        return Err(StatusMessage::with_detail(
            TextKey::UpdatePortableMetadataLimit,
            "limit",
            MAX_TAR_METADATA_BYTES,
        ));
    }
    let size_usize = usize::try_from(size)
        .map_err(|_| StatusMessage::from(TextKey::UpdatePortableMemoryLimit))?;
    let mut data = vec![0_u8; size_usize];
    reader.read_exact(&mut data).map_err(|err| {
        StatusMessage::with_detail(TextKey::UpdatePortableReadPayload, "err", err)
    })?;
    skip_tar_padding(reader, size)?;
    Ok(data)
}

#[cfg(target_os = "linux")]
fn copy_tar_data_padded(
    reader: &mut impl Read,
    size: u64,
    writer: &mut impl std::io::Write,
) -> Result<(), StatusMessage> {
    let mut remaining = size;
    let mut buf = [0_u8; 16 * 1024];
    while remaining > 0 {
        let to_read = remaining.min(buf.len() as u64) as usize;
        reader.read_exact(&mut buf[..to_read]).map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableReadFile, "err", err)
        })?;
        writer.write_all(&buf[..to_read]).map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableWriteFile, "err", err)
        })?;
        remaining -= to_read as u64;
    }
    skip_tar_padding(reader, size)
}

#[cfg(target_os = "linux")]
fn skip_tar_padding(reader: &mut impl Read, size: u64) -> Result<(), StatusMessage> {
    let remainder = (size % 512) as usize;
    if remainder > 0 {
        let pad_len = 512 - remainder;
        let mut pad = [0_u8; 512];
        reader.read_exact(&mut pad[..pad_len]).map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdatePortableSkipPadding, "err", err)
        })?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", test))]
fn validate_relative_path_no_escape(raw_path: &str) -> Result<PathBuf, StatusMessage> {
    if raw_path.is_empty() || raw_path.contains('\0') || raw_path.starts_with(['/', '\\']) {
        return Err(StatusMessage::with_detail(
            TextKey::UpdatePortableUnsafePath,
            "raw_path",
            raw_path,
        ));
    }
    let mut clean = PathBuf::new();
    for component in Path::new(raw_path).components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(StatusMessage::with_detail(
                    TextKey::UpdatePortableTraversal,
                    "raw_path",
                    raw_path,
                ));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(StatusMessage::with_detail(
            TextKey::UpdatePortableEmptyPath,
            "raw_path",
            raw_path,
        ));
    }
    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_path_and_symlink_target_validation_rejects_escapes() {
        let mut root = None;
        assert_eq!(
            validate_archive_entry_path("eqntide-1.11.0-linux-x64/", &mut root).unwrap(),
            None
        );
        assert_eq!(
            validate_archive_entry_path("eqntide-1.11.0-linux-x64/eqntide-desktop", &mut root)
                .unwrap(),
            Some(PathBuf::from("eqntide-desktop"))
        );
        assert!(validate_archive_entry_path("../evil", &mut root).is_err());
        assert!(validate_archive_entry_path("/etc/passwd", &mut root).is_err());
        assert!(validate_archive_entry_path("other-root/file", &mut root).is_err());

        assert!(validate_symlink_target(Path::new("bin/app"), "../lib/foo").is_ok());
        assert!(validate_symlink_target(Path::new("bin/app"), "../../etc/passwd").is_err());
        assert!(validate_symlink_target(Path::new("bin/app"), "/etc/passwd").is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn portable_tar_gz_rejects_symlink_chain_hardlink_escape_and_performs_atomic_swap() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        fn append_tar_entry(
            tar: &mut Vec<u8>,
            path: &str,
            type_flag: u8,
            data: &[u8],
            link_name: &str,
            mode: u32,
        ) {
            let mut header = [0_u8; 512];
            let name_bytes = path.as_bytes();
            header[..name_bytes.len()].copy_from_slice(name_bytes);
            header[100..108].copy_from_slice(format!("{mode:07o}\0").as_bytes());
            header[108..116].copy_from_slice(b"0000000\0");
            header[116..124].copy_from_slice(b"0000000\0");
            header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
            header[136..148].copy_from_slice(b"00000000000\0");
            header[148..156].fill(b' ');
            header[156] = type_flag;
            let link_bytes = link_name.as_bytes();
            header[157..157 + link_bytes.len()].copy_from_slice(link_bytes);
            header[257..263].copy_from_slice(b"ustar\0");
            header[263..265].copy_from_slice(b"00");
            let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
            header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());

            tar.extend_from_slice(&header);
            tar.extend_from_slice(data);
            let rem = data.len() % 512;
            if rem != 0 {
                tar.resize(tar.len() + (512 - rem), 0);
            }
        }

        fn build_tgz(entries: &[(&str, u8, &[u8], &str, u32)]) -> Vec<u8> {
            let mut tar = Vec::new();
            for (path, type_flag, data, link_name, mode) in entries {
                append_tar_entry(&mut tar, path, *type_flag, data, link_name, *mode);
            }
            tar.resize(tar.len() + 1024, 0);
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&tar).unwrap();
            encoder.finish().unwrap()
        }

        let dir = tempfile::tempdir().unwrap();
        let install_dir = dir.path().join("portable");
        std::fs::create_dir_all(install_dir.join("scripts")).unwrap();
        std::fs::write(install_dir.join("eqntide-desktop"), b"old-desktop").unwrap();
        std::fs::write(install_dir.join("eqntide-cli"), b"old-cli").unwrap();
        std::fs::write(install_dir.join("scripts/install-addin.sh"), b"old-script").unwrap();

        // 1. Escaping symlink must fail without modifying install_dir.
        let evil_tgz = dir.path().join("evil.tar.gz");
        std::fs::write(
            &evil_tgz,
            build_tgz(&[
                ("eqntide-1.11.0-linux-x64/", b'5', b"", "", 0o755),
                (
                    "eqntide-1.11.0-linux-x64/evil-link",
                    b'2',
                    b"",
                    "../../etc/passwd",
                    0o777,
                ),
            ]),
        )
        .unwrap();
        let err = apply_portable_tar_gz_update(&evil_tgz, &install_dir, false).unwrap_err();
        assert!(err.to_string().contains("escaping"));

        // 2. Symlink-chain escape (a/b -> .. then a/b/c -> ../..) must fail.
        let chain_tgz = dir.path().join("chain.tar.gz");
        std::fs::write(
            &chain_tgz,
            build_tgz(&[
                ("eqntide-1.11.0-linux-x64/", b'5', b"", "", 0o755),
                ("eqntide-1.11.0-linux-x64/a/", b'5', b"", "", 0o755),
                ("eqntide-1.11.0-linux-x64/a/b", b'2', b"", "..", 0o777),
                ("eqntide-1.11.0-linux-x64/a/b/c", b'2', b"", "../..", 0o777),
            ]),
        )
        .unwrap();
        let chain_err = apply_portable_tar_gz_update(&chain_tgz, &install_dir, false).unwrap_err();
        assert!(chain_err.to_string().contains("symlink"));

        // 3. Valid archive with regular files + valid intra-bundle hardlink swaps cleanly.
        let valid_tgz = dir.path().join("valid.tar.gz");
        std::fs::write(
            &valid_tgz,
            build_tgz(&[
                ("eqntide-1.11.0-linux-x64/", b'5', b"", "", 0o755),
                (
                    "eqntide-1.11.0-linux-x64/eqntide-desktop",
                    b'0',
                    b"new-desktop",
                    "",
                    0o755,
                ),
                (
                    "eqntide-1.11.0-linux-x64/eqntide-cli",
                    b'0',
                    b"new-cli",
                    "",
                    0o755,
                ),
                ("eqntide-1.11.0-linux-x64/scripts/", b'5', b"", "", 0o755),
                (
                    "eqntide-1.11.0-linux-x64/scripts/install-addin.sh",
                    b'0',
                    b"new-script",
                    "",
                    0o755,
                ),
                (
                    "eqntide-1.11.0-linux-x64/scripts/cli-link",
                    b'1',
                    b"",
                    "eqntide-1.11.0-linux-x64/eqntide-cli",
                    0o755,
                ),
            ]),
        )
        .unwrap();
        let outcome = apply_portable_tar_gz_update(&valid_tgz, &install_dir, false).unwrap();
        assert_eq!(
            outcome,
            UpdateInstallOutcome::ReadyToRestart(Some(install_dir.join("eqntide-desktop")))
        );
        assert_eq!(
            std::fs::read(install_dir.join("eqntide-desktop")).unwrap(),
            b"new-desktop"
        );
        assert_eq!(
            std::fs::read(install_dir.join("scripts/cli-link")).unwrap(),
            b"new-cli"
        );
    }
}
