//! Authentication token management, constant-time verification, and Host/Origin checks.

use std::io::Write;
use std::path::{Path, PathBuf};

const WPS_JSADDON_DIR_NAMES: &[&str] = &[
    "EqnTide",
    "EqnTide_1.0.0",
    "EqnTideSlides",
    "EqnTideSlides_1.0.0",
];

/// Return the per-user local data directory for EqnTide state and tokens.
pub fn user_data_dir() -> Option<PathBuf> {
    eqntide::config::data_local_dir()
}

/// Return the path to the per-user bridge authentication token file.
pub fn bridge_token_path() -> Option<PathBuf> {
    user_data_dir().map(|dir| dir.join("bridge.token"))
}

/// Load or create the persistent per-user bridge authentication token and sync it
/// to any installed per-user WPS JS Add-in directory.
pub fn load_or_create_bridge_token() -> eqntide::error::Result<String> {
    let dir = user_data_dir().ok_or_else(|| {
        eqntide::error::Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "could not resolve per-user EqnTide data directory",
        ))
    })?;
    let token = load_or_create_bridge_token_in(&dir)?;
    sync_wps_addin_token(&token);
    Ok(token)
}

/// Load or create the persistent per-user bridge token inside `dir`.
pub fn load_or_create_bridge_token_in(dir: &Path) -> eqntide::error::Result<String> {
    eqntide::config::ensure_private_dir(dir)?;
    let path = dir.join("bridge.token");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        let trimmed = raw.trim();
        if is_valid_token_format(trimmed) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            }
            return Ok(trimmed.to_owned());
        }
    }
    let token = generate_random_token();
    write_private_file_in(dir, &path, format!("{token}\n").as_bytes())?;
    Ok(token)
}

/// Return the per-user offline UI language indicator path.
pub fn ui_language_path() -> Option<PathBuf> {
    eqntide::config::ui_language_path()
}

/// Atomically synchronize the UI language to per-user state and installed WPS add-ins.
pub fn sync_ui_language(language_code: &str) -> eqntide::error::Result<()> {
    let directory = user_data_dir().ok_or_else(|| {
        eqntide::error::Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "could not resolve per-user EqnTide data directory",
        ))
    })?;
    sync_ui_language_in(&directory, &wps_jsaddons_install_dirs(), language_code)
}

/// Atomically synchronize language state using explicit data and WPS directories.
///
/// Codes must contain 2–16 lowercase ASCII letters, digits, underscores, or hyphens.
/// Invalid codes fall back to English. Missing WPS directories are left untouched.
pub fn sync_ui_language_in(
    data_dir: &Path,
    wps_dirs: &[PathBuf],
    language_code: &str,
) -> eqntide::error::Result<()> {
    let language_code = if (2..=16).contains(&language_code.len())
        && language_code.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        }) {
        language_code
    } else {
        "en"
    };
    eqntide::config::ensure_private_dir(data_dir)?;
    write_private_file_in(
        data_dir,
        &data_dir.join(eqntide::config::UI_LANGUAGE_FILENAME),
        format!("{language_code}\n").as_bytes(),
    )?;
    let payload = format!(
        "// Generated per-user EqnTide UI language\nwindow.EQNTIDE_UI_LANGUAGE = \"{language_code}\";\n"
    );
    for directory in wps_dirs {
        if directory.is_dir() {
            write_private_file_in(
                directory,
                &directory.join("ui-language.js"),
                payload.as_bytes(),
            )?;
        }
    }
    Ok(())
}

/// Validate that the `Host` header resolves strictly to local loopback (anti-DNS-rebinding).
pub fn is_valid_host(host: &str) -> bool {
    let host_trimmed = host.trim();
    let host_part = if host_trimmed.starts_with('[') {
        if let Some(end) = host_trimmed.find(']') {
            &host_trimmed[1..end]
        } else {
            host_trimmed
        }
    } else {
        host_trimmed.split(':').next().unwrap_or(host_trimmed)
    };

    matches!(host_part, "127.0.0.1" | "localhost" | "::1")
}

/// Validate that the `Origin` header matches localhost, HTTPS Office Add-in, or WPS origins.
pub fn is_allowed_origin(origin: &str) -> bool {
    let origin = origin.trim();
    if origin.is_empty() || origin.eq_ignore_ascii_case("null") {
        return false;
    }
    // Allow custom local schemes used by WPS Add-in WebViews.
    if origin.starts_with("file://") || origin.starts_with("wps-addon:") {
        return true;
    }

    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    let host_and_port = rest.split('/').next().unwrap_or("").trim();
    let host = if host_and_port.starts_with('[') {
        if let Some(end) = host_and_port.find(']') {
            &host_and_port[1..end]
        } else {
            host_and_port
        }
    } else {
        host_and_port.split(':').next().unwrap_or(host_and_port)
    };
    let host = host.to_ascii_lowercase();

    // 1. Localhost origins (HTTP or HTTPS)
    if matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") {
        return scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    }

    // Remote Office/WPS origins must use HTTPS.
    if !scheme.eq_ignore_ascii_case("https") {
        return false;
    }

    // 2. Microsoft Office Add-in origins (avoid overly broad *.microsoft.com / *.live.com)
    if host == "appsforoffice.microsoft.com"
        || host.ends_with(".office.com")
        || host == "office.com"
        || host.ends_with(".office365.com")
        || host == "office365.com"
        || host.ends_with(".officeapps.live.com")
    {
        return true;
    }

    // 3. WPS Office Add-in origins
    if host.ends_with(".wps.cn")
        || host == "wps.cn"
        || host.ends_with(".wps.com")
        || host == "wps.com"
    {
        return true;
    }

    false
}

pub(super) fn generate_random_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

pub(super) fn is_valid_token_format(token: &str) -> bool {
    token.len() >= 16 && token.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(super) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&left_byte, &right_byte) in left.iter().zip(right.iter()) {
        diff |= left_byte ^ right_byte;
    }
    diff == 0
}

/// Append all supported WPS Writer and WPS Presentation add-in target directories under `base`.
pub(super) fn push_jsaddons_dirs(base: &Path, out: &mut Vec<PathBuf>) {
    for name in WPS_JSADDON_DIR_NAMES {
        out.push(base.join(name));
    }
}

/// Write `bridge-token.js` into every existing WPS add-in directory in `dirs`.
pub(super) fn sync_wps_addin_token_in_dirs(token: &str, dirs: &[PathBuf]) {
    let payload = format!(
        "// Generated per-user EqnTide bridge token\nwindow.EQNTIDE_BRIDGE_TOKEN = \"{token}\";\n"
    );
    for dir in dirs {
        if dir.is_dir() {
            let target = dir.join("bridge-token.js");
            let _ = write_private_file(&target, payload.as_bytes());
        }
    }
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent_dir| !parent_dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    ensure_private_dir(parent)?;
    write_private_file_in(parent, path, bytes)
}

fn write_private_file_in(parent: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        staged
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    staged.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn wps_jsaddons_install_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(appdata).join("Kingsoft/wps/jsaddons");
        push_jsaddons_dirs(&base, &mut out);
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        for sub in [
            ".local/share/Kingsoft/wps/jsaddons",
            ".local/share/Kingsoft/wps_intl/jsaddons",
        ] {
            let base = home.join(sub);
            push_jsaddons_dirs(&base, &mut out);
        }
    }
    out
}

fn sync_wps_addin_token(token: &str) {
    let dirs = wps_jsaddons_install_dirs();
    sync_wps_addin_token_in_dirs(token, &dirs);
}
