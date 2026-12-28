//! Standalone add-in notices: bounded stdin -> localized notice -> software popup.

mod resolve;
mod runner;
mod ui;

use crate::settings::{self, BackgroundMode, Settings};
use eqntide_bridge::DialogNotifyRequest;
use std::io::{self, Read};
use std::path::Path;

const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// Reads one sanitized notice before starting any graphical services.
pub(crate) fn run_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let request = read_request(io::stdin().lock())?;
    let settings_path = eqntide::config::resolve_settings_path_for_read();
    let settings = load_settings(settings_path.as_deref());
    let accent_seed = resolve_active_accent(&settings, settings_path.as_deref());
    runner::run(request, settings, accent_seed)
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
    let image = settings::load_managed_background(settings_path?, filename).ok()?;
    loaded_settings.active_background_accent(true, image.accent)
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

fn load_settings(path: Option<&Path>) -> Settings {
    // Dialogs read the active settings without performing a migration or writing to disk.
    path.map(Settings::load_from_path)
        .unwrap_or_default()
        .sanitized()
}

#[cfg(test)]
mod tests;
