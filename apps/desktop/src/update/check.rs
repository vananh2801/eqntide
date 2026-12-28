//! GitHub Releases metadata fetch, SemVer comparison, and platform asset matching.

mod fetch;

use super::{InstallMode, UpdateAsset, UpdateRelease};
use crate::{i18n::TextKey, status::StatusMessage};
use eqntide::version::SemVer;

pub(super) use self::fetch::{
    check_latest_release, GITHUB_LATEST_RELEASE_URL, GITHUB_RELEASES_URL,
};

const GITHUB_NEW_ISSUE_URL: &str = "https://github.com/vananh2801/eqntide/issues/new";
const ALLOWED_RELEASE_URL_PREFIX: &str = "https://github.com/vananh2801/eqntide/";
const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";
const MAX_GITHUB_ISSUE_URL_LEN: usize = 1500;

/// Result returned by a completed GitHub Release update check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    /// Installed version matches or exceeds the selected eligible releases.
    UpToDate,
    /// A strictly newer eligible release is available on GitHub.
    Available(UpdateRelease),
}

/// Returns `true` when `url` is a clean HTTPS link under the EqnTide GitHub repository.
pub fn is_trusted_release_url(url: &str) -> bool {
    url.starts_with(ALLOWED_RELEASE_URL_PREFIX) && !url.chars().any(char::is_whitespace)
}

/// Builds a percent-encoded pre-filled GitHub new-issue URL validated as a trusted EqnTide link.
pub fn build_github_issue_url(version: &str, os: &str, arch: &str) -> String {
    let safe_version = truncate_chars(version.trim(), 64);
    let safe_os = truncate_chars(os.trim(), 32);
    let safe_arch = truncate_chars(arch.trim(), 32);
    let title = format!("Bug report (EqnTide {safe_version})");
    let body = format!(
        "**Environment**\n\
         - EqnTide version: {safe_version}\n\
         - OS / Arch: {safe_os} ({safe_arch})\n\n\
         **Steps to reproduce**\n\
         1. \n\
         2. \n\n\
         **Expected vs actual behavior**\n\n\n\
         **Error report bundle**\n\
         If EqnTide saved a bundle in About -> Error Reports, please zip and attach the relevant folder."
    );
    let url = format!(
        "{GITHUB_NEW_ISSUE_URL}?title={}&body={}",
        percent_encode_query_component(&title),
        percent_encode_query_component(&body),
    );
    debug_assert!(is_trusted_release_url(&url));
    debug_assert!(url.len() < MAX_GITHUB_ISSUE_URL_LEN);
    url
}

/// Evaluates a GitHub Release JSON payload against `current_version` and `install_mode`.
pub(super) fn evaluate_release_payload(
    payload: &serde_json::Value,
    current_version: &str,
    install_mode: InstallMode,
    is_windows: bool,
    include_prerelease: bool,
) -> Result<UpdateCheckOutcome, StatusMessage> {
    let current_semver = parse_release_version(current_version).ok_or_else(|| {
        StatusMessage::with_detail(
            TextKey::UpdateInvalidVersion,
            "current_version",
            current_version,
        )
    })?;
    if payload["draft"].as_bool() == Some(true)
        || (!include_prerelease && payload["prerelease"].as_bool() == Some(true))
    {
        return Ok(UpdateCheckOutcome::UpToDate);
    }
    let raw_tag = payload["tag_name"]
        .as_str()
        .ok_or_else(|| StatusMessage::from(TextKey::UpdateMissingTag))?;
    let remote_semver = parse_release_version(raw_tag)
        .ok_or_else(|| StatusMessage::with_detail(TextKey::UpdateInvalidTag, "raw_tag", raw_tag))?;
    if (!include_prerelease && remote_semver.is_prerelease()) || remote_semver <= current_semver {
        return Ok(UpdateCheckOutcome::UpToDate);
    }

    let release_url = payload["html_url"]
        .as_str()
        .filter(|url| is_trusted_release_url(url))
        .ok_or_else(|| StatusMessage::from(TextKey::UpdateReleaseUrlRejected))?
        .to_string();

    let windows_setup = select_matching_asset(payload, "-windows-x64-setup.exe")
        .or_else(|| select_matching_asset(payload, "-setup.exe"));
    let download_url = if is_windows {
        windows_setup
            .as_ref()
            .map(|item| item.url.clone())
            .unwrap_or_else(|| release_url.clone())
    } else {
        release_url.clone()
    };

    let version = remote_semver.to_string();
    let asset = match &install_mode {
        InstallMode::MacOsPkg => {
            let name = format!("eqntide-{version}-macos-arm64.pkg");
            select_exact_asset_url(payload, &name).map(|url| UpdateAsset { name, url })
        }
        InstallMode::WindowsNsis { .. } => windows_setup,
        InstallMode::LinuxDeb { .. } => select_matching_asset(payload, "-linux-x64.deb")
            .or_else(|| select_matching_asset(payload, ".deb")),
        InstallMode::LinuxRpm { .. } => select_matching_asset(payload, "-linux-x64.rpm")
            .or_else(|| select_matching_asset(payload, ".rpm")),
        InstallMode::LinuxPortableTarGz { .. } => {
            select_matching_asset(payload, "-linux-x64.tar.gz")
                .or_else(|| select_matching_asset(payload, ".tar.gz"))
        }
        InstallMode::ManualFallback => None,
    };
    let checksums_url = select_exact_asset_url(payload, CHECKSUMS_ASSET_NAME);

    Ok(UpdateCheckOutcome::Available(UpdateRelease {
        version,
        release_url,
        download_url,
        asset,
        checksums_url,
        install_mode,
    }))
}

/// Parses a release identity after removing the optional tag prefix.
pub(super) fn parse_release_version(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    SemVer::parse(
        trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed),
    )
}

fn select_matching_asset(payload: &serde_json::Value, suffix: &str) -> Option<UpdateAsset> {
    let assets = payload["assets"].as_array()?;
    assets.iter().find_map(|asset| {
        let name = asset["name"].as_str()?;
        let url = asset["browser_download_url"].as_str()?;
        if name.ends_with(suffix) && is_trusted_release_url(url) {
            Some(UpdateAsset {
                name: name.to_string(),
                url: url.to_string(),
            })
        } else {
            None
        }
    })
}

fn select_exact_asset_url(payload: &serde_json::Value, exact_name: &str) -> Option<String> {
    let assets = payload["assets"].as_array()?;
    assets.iter().find_map(|asset| {
        let name = asset["name"].as_str()?;
        let url = asset["browser_download_url"].as_str()?;
        if name == exact_name && is_trusted_release_url(url) {
            Some(url.to_string())
        } else {
            None
        }
    })
}

fn truncate_chars(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => &text[..idx],
        None => text,
    }
}

fn percent_encode_query_component(text: &str) -> String {
    use std::fmt::Write;
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests;
