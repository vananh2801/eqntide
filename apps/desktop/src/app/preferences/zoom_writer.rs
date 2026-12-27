//! One active atomic write and at most one pending zoom snapshot.

use crate::{settings::Settings, Event, EventSender};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
};

/// Serializes rapid zoom saves without waiting for disk on the UI thread.
pub(in crate::app) struct ZoomWriter {
    latest: Arc<Mutex<Option<Settings>>>,
    wake: Option<mpsc::SyncSender<()>>,
    worker: Option<JoinHandle<()>>,
}

impl ZoomWriter {
    /// Starts an idle worker tied to one settings file.
    pub(super) fn start(path: PathBuf, events: EventSender) -> std::io::Result<Self> {
        let latest = Arc::new(Mutex::new(None::<Settings>));
        let pending = Arc::clone(&latest);
        let (wake, receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("zoom-save".into())
            .spawn(move || {
                while receiver.recv().is_ok() {
                    let snapshot = pending.lock().unwrap().take();
                    if let Some(settings) = snapshot {
                        crate::perf::diagnostics::count("preference-flush");
                        if let Err(error) = settings.sanitized().save_to_path(&path) {
                            let _ = events.send(Event::SettingsSaveError(path.clone(), error));
                        }
                    }
                }
            })?;
        Ok(Self {
            latest,
            wake: Some(wake),
            worker: Some(worker),
        })
    }

    /// A queued wake already covers any newer snapshot.
    pub(super) fn submit(&self, settings: &Settings) -> bool {
        *self.latest.lock().unwrap() = Some(settings.clone());
        matches!(
            self.wake.as_ref().unwrap().try_send(()),
            Ok(()) | Err(mpsc::TrySendError::Full(()))
        )
    }
}

impl Drop for ZoomWriter {
    fn drop(&mut self) {
        // Disconnect after the last wake. The receiver drains it before exiting.
        self.wake.take();
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                eprintln!("Zoom settings worker stopped unexpectedly");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_save_reports_the_path_and_can_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::create_dir(&path).unwrap();
        let (sender, receiver) = mpsc::channel();
        let writer = ZoomWriter::start(path.clone(), EventSender::new(sender)).unwrap();
        let settings = Settings::default();
        assert!(writer.submit(&settings));
        assert!(
            matches!(receiver.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(Event::SettingsSaveError(failed, _)) if failed == path)
        );
        std::fs::remove_dir(&path).unwrap();
        assert!(writer.submit(&settings));
        drop(writer);
        assert!(path.is_file());
    }
}
