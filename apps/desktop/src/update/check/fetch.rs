//! Release API requests, paginated candidate selection, and inline transport errors.

use super::{evaluate_release_payload, parse_release_version, InstallMode, UpdateCheckOutcome};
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
) -> Result<UpdateCheckOutcome, String> {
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
) -> Result<UpdateCheckOutcome, String> {
    let current = parse_release_version(current_version)
        .ok_or_else(|| format!("Invalid application version: '{current_version}'."))?;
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
            return Err("GitHub release pagination repeated a page.".into());
        }
        let mut response = agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", &user_agent)
            .call()
            .map_err(|err| format!("Could not reach GitHub: {err}"))?;
        match response.status().as_u16() {
            200 => {}
            403 | 429 => {
                return Err(
                    "GitHub API rate limit reached. Try again later or open GitHub Releases."
                        .into(),
                )
            }
            404 if !include_prerelease => {
                return Err("No published stable release found yet.".into())
            }
            status => return Err(format!("Update check failed (HTTP {status}).")),
        }
        if include_prerelease {
            next_url = parse_next_page(response.headers(), api_url)?;
        }
        let payload: serde_json::Value = response
            .body_mut()
            .read_json()
            .map_err(|err| format!("Invalid GitHub release response: {err}"))?;
        if !include_prerelease {
            return evaluate_release_payload(
                &payload,
                current_version,
                install_mode,
                is_windows,
                false,
            );
        }
        let releases = payload.as_array().ok_or_else(|| {
            "Invalid GitHub release response: expected a release list.".to_string()
        })?;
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
) -> Result<Option<String>, String> {
    for header in headers.get_all("link") {
        let header = header
            .to_str()
            .map_err(|_| "Invalid GitHub pagination header.".to_string())?;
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
                .ok_or_else(|| "Invalid GitHub pagination URL.".to_string())?;
            let base: ureq::http::Uri = api_url
                .parse()
                .map_err(|_| "Invalid GitHub API URL.".to_string())?;
            let next: ureq::http::Uri = url
                .parse()
                .map_err(|_| "Invalid GitHub pagination URL.".to_string())?;
            if next.scheme() != base.scheme()
                || next.authority() != base.authority()
                || next.path() != base.path()
                || url.chars().any(char::is_whitespace)
                || url.contains('#')
            {
                return Err("GitHub pagination URL failed validation.".into());
            }
            return Ok(Some(url.to_owned()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
