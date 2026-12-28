//! Output paths for standalone and folder-grouped conversions.

use super::*;

/// Format a [`SystemTime`] in UTC as `YYYYMMDD_HHMMSS` for output directory names.
pub(crate) fn format_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    let hour = day_secs / 3_600;
    let minute = (day_secs % 3_600) / 60;
    let second = day_secs % 60;

    // Civil-from-days algorithm (Howard Hinnant) in UTC.
    let shifted_days = days + 719_468;
    let era = shifted_days.div_euclid(146_097);
    let doe = shifted_days.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let base_year = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = base_year + i64::from(month <= 2);

    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}")
}

/// Return the current UTC timestamp formatted as `YYYYMMDD_HHMMSS`.
pub(crate) fn timestamp_now() -> String {
    format_timestamp(SystemTime::now())
}

/// Compute the sibling timestamped output root for a batch directory conversion.
pub(crate) fn folder_output_dir(root: &Path, target: &str, timestamp: &str) -> PathBuf {
    let resolved = if root.file_name().is_some() {
        root.to_path_buf()
    } else {
        root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
    };
    let name = resolved
        .file_name()
        .map(|file_name| file_name.to_string_lossy().into_owned())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| "output".to_owned());
    resolved.with_file_name(format!("{name}_{target}_{timestamp}"))
}

/// Compute the suffixed output `.docx` path next to a standalone `input` file.
pub(crate) fn output_path(input: &Path, target: &str) -> PathBuf {
    let mut name = input.file_stem().unwrap_or_default().to_os_string();
    name.push(format!("_{target}.docx"));
    input.with_file_name(name)
}

/// Resolve the final destination path for `item`, respecting overwrite and folder hierarchy settings.
pub(crate) fn item_output_path(
    item: &BatchItem,
    target: &str,
    overwrite: bool,
    timestamp: &str,
) -> PathBuf {
    if overwrite {
        return item.input.clone();
    }
    if let Some(root) = &item.source_root {
        let out_dir = folder_output_dir(root, target, timestamp);
        let relative = item
            .input
            .strip_prefix(root)
            .unwrap_or_else(|_| Path::new(item.input.file_name().unwrap_or_default()));
        return out_dir.join(relative);
    }
    output_path(&item.input, target)
}
