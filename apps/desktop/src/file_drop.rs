//! Native file drag state, current pointer sampling, and once-only drop acceptance.

use eframe::egui::{self, Pos2, Rect};
use std::path::PathBuf;

/// A transient external drag and its pending native transfers.
#[derive(Default)]
pub(crate) struct FileDrag {
    /// Whether a native file offer is currently inside the window.
    pub(crate) active: bool,
    /// Current drag position in client-area logical coordinates.
    pub(crate) position: Option<Pos2>,
    /// Last measured toolbar-and-queue destination.
    pub(crate) target: Option<Rect>,
    /// Keyboard focus retained while covered widgets are not drawn.
    pub(crate) covered_focus: Option<egui::Id>,
    wayland_active: bool,
    pending: Vec<PendingDrop>,
}

impl FileDrag {
    /// Consume native file handles and sample current coordinates without reusing stale pointer state.
    pub(crate) fn sync_native(&mut self, ctx: &egui::Context) {
        let (hovered, paths, moved) = ctx.input_mut(|input| {
            let hovered = !input.raw.hovered_files.is_empty();
            let paths = std::mem::take(&mut input.raw.dropped_files)
                .into_iter()
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>();
            let moved = input.raw.events.iter().rev().find_map(|event| match event {
                egui::Event::PointerMoved(position) => Some(Some(*position)),
                egui::Event::PointerGone => Some(None),
                _ => None,
            });
            (hovered, paths, moved)
        });
        self.active = self.wayland_active || hovered;
        if hovered || !paths.is_empty() {
            self.position = sample_native_position(ctx).or_else(|| moved.flatten());
            if !paths.is_empty() {
                self.pending.push(PendingDrop {
                    #[cfg(target_os = "linux")]
                    transfer: None,
                    position: self.position,
                    accepted: None,
                    paths: Some(paths),
                });
                self.active = false;
            }
        } else if !self.wayland_active {
            self.position = None;
        }
        if self.active {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    /// Capture eligibility at drop time and return each completed accepted transfer once.
    pub(crate) fn take_paths(&mut self, target: Option<Rect>, enabled: bool) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        self.pending.retain_mut(|drop| {
            let accepted = *drop.accepted.get_or_insert_with(|| {
                enabled
                    && target
                        .zip(drop.position)
                        .is_some_and(|(rect, position)| rect.contains(position))
            });
            if !accepted {
                return false;
            }
            if let Some(completed) = drop.paths.take() {
                paths.extend(completed);
                false
            } else {
                true
            }
        });
        paths
    }

    /// Receive surface-local Wayland notifications from the existing clipboard connection.
    #[cfg(target_os = "linux")]
    pub(crate) fn handle_wayland(&mut self, event: smithay_clipboard::file_drag::Event, zoom: f32) {
        use smithay_clipboard::file_drag::Event;
        match event {
            Event::Hover { x, y } => {
                self.wayland_active = true;
                self.position = Some(Pos2::new(x as f32 / zoom, y as f32 / zoom));
            }
            Event::Leave => {
                self.wayland_active = false;
                self.position = None;
            }
            Event::DropStarted { transfer, x, y } => {
                self.wayland_active = false;
                self.position = None;
                self.pending.push(PendingDrop {
                    transfer: Some(transfer),
                    position: Some(Pos2::new(x as f32 / zoom, y as f32 / zoom)),
                    accepted: None,
                    paths: None,
                });
            }
            Event::Data { transfer, uris } => {
                if let Some(drop) = self
                    .pending
                    .iter_mut()
                    .find(|drop| drop.transfer == Some(transfer))
                {
                    drop.paths = Some(parse_uri_list(&uris));
                }
            }
        }
        self.active = self.wayland_active;
    }
}

/// A native drop whose permission is captured before asynchronous data completes.
struct PendingDrop {
    #[cfg(target_os = "linux")]
    transfer: Option<u64>,
    position: Option<Pos2>,
    accepted: Option<bool>,
    paths: Option<Vec<PathBuf>>,
}

/// Sample global native coordinates only when the backend exposes a client origin.
fn sample_native_position(ctx: &egui::Context) -> Option<Pos2> {
    let origin = ctx.input(|input| input.viewport().inner_rect)?.min;
    let global = sample_global_position()?;
    Some(client_position(global, origin, ctx.pixels_per_point()))
}

fn client_position(global: [f32; 2], origin: Pos2, pixels_per_point: f32) -> Pos2 {
    Pos2::new(global[0] / pixels_per_point, global[1] / pixels_per_point) - origin.to_vec2()
}

#[cfg(target_os = "windows")]
fn sample_global_position() -> Option<[f32; 2]> {
    match mouse_position::mouse_position::Mouse::get_mouse_position() {
        mouse_position::mouse_position::Mouse::Position { x, y } => Some([x as f32, y as f32]),
        mouse_position::mouse_position::Mouse::Error => None,
    }
}

#[cfg(target_os = "linux")]
fn sample_global_position() -> Option<[f32; 2]> {
    use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    let pointer = connection.query_pointer(root).ok()?.reply().ok()?;
    pointer
        .same_screen
        .then_some([pointer.root_x as f32, pointer.root_y as f32])
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn sample_global_position() -> Option<[f32; 2]> {
    None
}

#[cfg(target_os = "linux")]
fn parse_uri_list(uris: &str) -> Vec<PathBuf> {
    uris.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| url::Url::parse(line.trim()).ok()?.to_file_path().ok())
        .collect()
}

#[cfg(test)]
mod tests;
