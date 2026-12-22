//! Standalone add-in notices: bounded stdin -> localized notice -> software popup.

mod resolve;
mod runner;
mod ui;

use crate::settings::{self, BackgroundMode, Settings};
use eqntide_bridge::DialogNotifyRequest;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// Reads one sanitized notice before starting any graphical services.
pub(crate) fn run_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let request = read_request(io::stdin().lock())?;
    let (loaded_settings, settings_path) = load_settings();
    let accent_seed = resolve_active_accent(&loaded_settings, settings_path.as_deref());
    runner::run(request, loaded_settings, accent_seed)
}

pub(super) fn resolve_active_accent(
    loaded_settings: &Settings,
    settings_path: Option<&Path>,
) -> Option<[u8; 3]> {
    if loaded_settings.background_mode != BackgroundMode::Image
        || !loaded_settings.background_accent_enabled
    {
        return None;
    }
    let filename = loaded_settings.background_image.as_deref()?;
    if let Some(path) = settings_path {
        let image_path = settings::resolve_managed_background_path(path, filename)?;
        if !image_path.is_file() {
            return None;
        }
        return loaded_settings.background_accent.or_else(|| {
            settings::load_managed_background(path, filename)
                .ok()
                .and_then(|loaded| loaded.accent)
        });
    }
    loaded_settings.background_accent
}

fn read_request(reader: impl Read) -> io::Result<DialogNotifyRequest> {
    let mut bytes = Vec::new();
    reader
        .take((MAX_PAYLOAD_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Dialog payload exceeds 64 KiB",
        ));
    }
    let value = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if !value.is_object() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Dialog payload must be a JSON object",
        ));
    }
    serde_json::from_value::<DialogNotifyRequest>(value)
        .map(DialogNotifyRequest::sanitize)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn load_settings() -> (Settings, Option<PathBuf>) {
    // Read directly: the normal desktop loader can migrate and write settings.
    let path = eqntide::config::resolve_settings_path_for_read();
    let loaded = path
        .as_deref()
        .and_then(|file_path| std::fs::read(file_path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    (loaded, path)
}

#[cfg(test)]
mod tests;
