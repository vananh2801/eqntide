//! Optional file drag notifications on the existing clipboard data device.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

type Handler = Arc<dyn Fn(Event) + Send + Sync>;
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);
static TRANSFER: AtomicU64 = AtomicU64::new(1);

/// A native surface-local file drag notification.
#[derive(Debug, Clone)]
pub enum Event {
    /// A file offer entered or moved in the surface, in logical surface units.
    Hover { x: f64, y: f64 },
    /// The offer left the surface or was cancelled.
    Leave,
    /// The user dropped the offer; capture eligibility before reading its data.
    DropStarted { transfer: u64, x: f64, y: f64 },
    /// URI data received asynchronously on the clipboard queue for a previously started transfer.
    Data { transfer: u64, uris: String },
}

/// Installs the process-local receiver without creating a second data device.
pub fn set_handler(handler: impl Fn(Event) + Send + Sync + 'static) {
    *HANDLER.lock().unwrap() = Some(Arc::new(handler));
}

pub(crate) fn emit(event: Event) {
    let handler = HANDLER.lock().unwrap().clone();
    if let Some(handler) = handler {
        handler(event);
    }
}

pub(crate) fn next_transfer() -> u64 {
    TRANSFER.fetch_add(1, Ordering::Relaxed)
}
