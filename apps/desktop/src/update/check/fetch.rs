//! Release API requests, paginated candidate selection, and inline transport errors.

use super::{evaluate_release_payload, parse_release_version, InstallMode, UpdateCheckOutcome};
use crate::{i18n::TextKey, status::StatusMessage};
use std::collections::HashSet;
use std::time::Duration;

/// Stable-only endpoint used unless the user opts into prereleases.
pub(in crate::update) const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/vananh2801/eqntide/releases/latest";
/// Published release listing used when prereleases are enabled.
pub(in crate::update) const GITHUB_RELEASES_URL: &str =
    "https://api.github.com/repos/vananh2801/eqntide/releases?per_page=100";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Fetches the latest stable release or the highest eligible version across all pages.
pub(in crate::update) fn check_latest_release(
    api_url: &str,
    current_version: &str,
    install_mode: InstallMode,
    is_windows: bool,
    include_prerelease: bool,
) -> Result<UpdateCheckOutcome, StatusMessage> {
    check_with_timeout(
        api_url,
        current_version,
        install_mode,
        is_windows,
        include_prerelease,
        REQUEST_TIMEOUT,
    )
}

fn check_with_timeout(
    api_url: &str,
    current_version: &str,
    install_mode: InstallMode,
    is_windows: bool,
    include_prerelease: bool,
    timeout: Duration,
) -> Result<UpdateCheckOutcome, StatusMessage> {
    let current = parse_release_version(current_version).ok_or_else(|| {
        StatusMessage::with_detail(
            TextKey::UpdateInvalidVersion,
            "current_version",
            current_version,
        )
    })?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .into();
    let user_agent = format!("eqntide-desktop/{current_version}");
    let mut next_url = Some(api_url.to_owned());
    let mut visited = HashSet::new();
    let mut selected = None;
    while let Some(url) = next_url.take() {
        if !visited.insert(url.clone()) {
            return Err(TextKey::UpdatePaginationRepeated.into());
        }
        let mut response = agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", &user_agent)
            .call()
            .map_err(|err| {
                StatusMessage::with_detail(TextKey::UpdateGithubUnreachable, "err", err)
            })?;
        match response.status().as_u16() {
            200 => {}
            403 | 429 => return Err(TextKey::UpdateApiRateLimit.into()),
            404 if !include_prerelease => return Err(TextKey::UpdateNoStable.into()),
            status => {
                return Err(StatusMessage::with_detail(
                    TextKey::UpdateCheckFailed,
                    "status",
                    status,
                ))
            }
        }
        if include_prerelease {
            next_url = parse_next_page(response.headers(), api_url)?;
        }
        let payload: serde_json::Value = response.body_mut().read_json().map_err(|err| {
            StatusMessage::with_detail(TextKey::UpdateInvalidResponse, "err", err)
        })?;
        if !include_prerelease {
            return evaluate_release_payload(
                &payload,
                current_version,
                install_mode,
                is_windows,
                false,
            );
        }
        let releases = payload
            .as_array()
            .ok_or_else(|| StatusMessage::from(TextKey::UpdateExpectedList))?;
        for release in releases {
            if release["draft"].as_bool() == Some(true) {
                continue;
            }
            let Some(version) = release["tag_name"].as_str().and_then(parse_release_version) else {
                continue;
            };
            if version > current && selected.as_ref().is_none_or(|(best, _)| version > *best) {
                selected = Some((version, release.clone()));
            }
        }
    }
    match selected {
        Some((_, payload)) => {
            evaluate_release_payload(&payload, current_version, install_mode, is_windows, true)
        }
        None => Ok(UpdateCheckOutcome::UpToDate),
    }
}

fn parse_next_page(
    headers: &ureq::http::HeaderMap,
    api_url: &str,
) -> Result<Option<String>, StatusMessage> {
    for header in headers.get_all("link") {
        let header = header
            .to_str()
            .map_err(|_| StatusMessage::from(TextKey::UpdatePaginationHeader))?;
        for link in header.split(',') {
            let mut parts = link.trim().split(';');
            let target = parts.next().unwrap_or_default().trim();
            let is_next = parts.any(|part| {
                part.trim().strip_prefix("rel=").is_some_and(|relation| {
                    relation
                        .trim_matches('"')
                        .split_ascii_whitespace()
                        .any(|name| name == "next")
                })
            });
            if !is_next {
                continue;
            }
            let url = target
                .strip_prefix('<')
                .and_then(|text| text.strip_suffix('>'))
                .ok_or_else(|| StatusMessage::from(TextKey::UpdatePaginationUrl))?;
            let base: ureq::http::Uri = api_url
                .parse()
                .map_err(|_| StatusMessage::from(TextKey::UpdateApiUrl))?;
            let next: ureq::http::Uri = url
                .parse()
                .map_err(|_| StatusMessage::from(TextKey::UpdatePaginationUrl))?;
            if next.scheme() != base.scheme()
                || next.authority() != base.authority()
                || next.path() != base.path()
                || url.chars().any(char::is_whitespace)
                || url.contains('#')
            {
                return Err(TextKey::UpdatePaginationRejected.into());
            }
            return Ok(Some(url.to_owned()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
