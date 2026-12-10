//! Desktop event contracts and repaint-aware delivery.

use crate::{settings, update};
use eqntide::render::InteractivePreview;
use eqntide_bridge::{DesktopWindowRequest, ServerHandle};
use std::sync::{mpsc, Arc};

/// Thread-safe event sender that optionally triggers an egui repaint upon delivery.
pub(crate) struct EventSender<T = Event> {
    pub(crate) channel: mpsc::Sender<T>,
    pub(crate) repaint: Arc<std::sync::OnceLock<eframe::egui::Context>>,
}

impl<T> Clone for EventSender<T> {
    fn clone(&self) -> Self {
        Self {
            channel: self.channel.clone(),
            repaint: self.repaint.clone(),
        }
    }
}

impl<T> EventSender<T> {
    /// Deliver events or configure repaint notifications.
    pub(crate) fn new(channel: mpsc::Sender<T>) -> Self {
        Self {
            channel,
            repaint: Default::default(),
        }
    }

    /// Deliver events or configure repaint notifications.
    pub(crate) fn send(&self, event: T) -> Result<(), mpsc::SendError<T>> {
        self.channel.send(event)?;
        if let Some(ctx) = self.repaint.get() {
            ctx.request_repaint();
        }
        Ok(())
    }

    /// Deliver events or configure repaint notifications.
    pub(crate) fn send_local(&self, event: T) -> Result<(), mpsc::SendError<T>> {
        self.channel.send(event)
    }

    /// Deliver events or configure repaint notifications.
    pub(crate) fn attach(&self, ctx: eframe::egui::Context) {
        let _ = self.repaint.set(ctx);
    }
}

/// Completed interactive equation render payload for the canvas.
pub(crate) struct Rendered {
    pub(crate) placeholders: Vec<eqntide::render::HitRegion>,
    pub(crate) preview: InteractivePreview,
    pub(crate) image: eframe::egui::ColorImage,
}

/// Background-thread events delivered to the desktop UI event loop.
pub(crate) enum Event {
    Launch(Vec<String>),
    Window(DesktopWindowRequest),
    Bridge(Result<Option<ServerHandle>, String>),
    Render(u64, Result<Rendered, String>),
    Latex(u64, Result<eqntide::MathNode, String>),
    Session(String, Result<serde_json::Value, String>),
    Finished(Result<(), String>),
    Paths(Vec<std::path::PathBuf>),
    #[cfg(target_os = "linux")]
    FileDrag(smithay_clipboard::file_drag::Event),
    #[cfg(test)]
    BackgroundImage(std::path::PathBuf),
    BackgroundImportStarted(u64),
    BackgroundImported(u64, Result<settings::PreparedBackground, String>),
    Batch(usize, Result<crate::batch::ConvertDocumentResponse, String>),
    BatchReportSaved(std::path::PathBuf),
    BatchDone,
    UpdateCheck(u64, Result<update::UpdateCheckOutcome, String>),
    ErrorReportDir(std::path::PathBuf),
}
