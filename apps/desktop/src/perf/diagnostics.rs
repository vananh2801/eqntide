//! Opt-in, bounded native idle measurements exported at explicit checkpoints and after shutdown.

use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// Maximum report duration in seconds.
const MAX_SECONDS: u64 = 14_400;
/// Maximum distinct counter labels per bucket.
const MAX_LABELS: usize = 128;
/// Default trace sample limit per bucket.
const MAX_TRACES_PER_SECOND: usize = 512;
/// Trace sample limit for the scroll fixture.
const SCROLL_TRACES_PER_SECOND: usize = 8192;
static RECORDER: OnceLock<Option<Mutex<Recorder>>> = OnceLock::new();

/// Returns whether this process explicitly requested an idle diagnostic report.
pub(crate) fn enabled() -> bool {
    recorder().is_some()
}

/// Records a bounded microsecond-timestamped trace sample when diagnostics are enabled.
pub(crate) fn trace(kind: &str, duration_us: u64, detail: serde_json::Value) {
    if let Some(recorder) = recorder() {
        let mut recorder = recorder.lock().unwrap_or_else(|error| error.into_inner());
        let elapsed = recorder.started.elapsed();
        let second = elapsed.as_secs();
        if second < MAX_SECONDS {
            let limit = recorder.trace_limit;
            let traces = &mut recorder.buckets.entry(second).or_default().traces;
            if traces.len() < limit {
                traces.push(TraceSample {
                    elapsed_us: elapsed.as_micros() as u64,
                    kind: kind.to_owned(),
                    duration_us,
                    detail,
                });
            } else {
                recorder.count("trace-truncated");
            }
        }
    }
}

/// Sample only on explicit request so normal frames never construct trace payloads.
pub(crate) fn scroll_sample(kind: &str, detail: impl FnOnce() -> serde_json::Value) {
    if enabled() {
        trace(kind, 0, detail());
    }
}

/// Counts an event in a bounded, in-memory, monotonic one-second bucket.
pub(crate) fn count(label: &str) {
    if let Some(recorder) = recorder() {
        let mut recorder = recorder.lock().unwrap_or_else(|error| error.into_inner());
        recorder.count(label);
    }
}

/// Samples repaint origins and deadlines without retaining an unbounded event trace.
pub(crate) fn repaint(pass_nr: u64, delay: std::time::Duration) {
    if let Some(recorder) = recorder() {
        let mut recorder = recorder.lock().unwrap_or_else(|error| error.into_inner());
        let second = recorder.started.elapsed().as_secs();
        if second < MAX_SECONDS {
            let samples = &mut recorder.buckets.entry(second).or_default().repaints;
            if samples.len() < 64 {
                samples.push(RepaintSample {
                    pass_nr,
                    delay_ms: delay.as_secs_f64() * 1000.0,
                });
            }
        }
    }
}

/// Retains the latest developer-requested UI state for each active bucket.
pub(crate) fn state(value: serde_json::Value) {
    if let Some(recorder) = recorder() {
        let mut recorder = recorder.lock().unwrap_or_else(|error| error.into_inner());
        let second = recorder.started.elapsed().as_secs();
        if second < MAX_SECONDS {
            recorder.buckets.entry(second).or_default().state = Some(value);
        }
    }
}

/// Atomically exports the report outside measurement, at a checkpoint or application shutdown.
pub(crate) fn finish() {
    let Some(recorder) = recorder() else {
        return;
    };
    let recorder = recorder.lock().unwrap_or_else(|error| error.into_inner());
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let parent = recorder
            .path
            .parent()
            .ok_or("report needs a parent directory")?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        {
            let mut writer = BufWriter::new(staged.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, &*recorder)?;
            writer.flush()?;
        }
        staged.persist(&recorder.path)?;
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("Failed to export idle diagnostics: {error}");
    }
}

#[derive(Serialize)]
struct Recorder {
    #[serde(skip)]
    started: Instant,
    #[serde(skip)]
    path: PathBuf,
    trace_limit: usize,
    start_unix_seconds: f64,
    buckets: BTreeMap<u64, Bucket>,
}

#[derive(Default, Serialize)]
struct Bucket {
    counts: BTreeMap<String, u64>,
    state: Option<serde_json::Value>,
    repaints: Vec<RepaintSample>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    traces: Vec<TraceSample>,
}

#[derive(Serialize)]
struct RepaintSample {
    pass_nr: u64,
    delay_ms: f64,
}

#[derive(Serialize)]
struct TraceSample {
    elapsed_us: u64,
    kind: String,
    duration_us: u64,
    detail: serde_json::Value,
}

impl Recorder {
    fn count(&mut self, label: &str) {
        let second = self.started.elapsed().as_secs();
        if second >= MAX_SECONDS {
            return;
        }
        let bucket = self.buckets.entry(second).or_default();
        if bucket.counts.len() < MAX_LABELS || bucket.counts.contains_key(label) {
            *bucket.counts.entry(label.to_owned()).or_default() += 1;
        }
    }
}

fn recorder() -> Option<&'static Mutex<Recorder>> {
    RECORDER
        .get_or_init(|| {
            std::env::var_os("EQNTIDE_IDLE_REPORT").map(|path| {
                Mutex::new(Recorder {
                    started: Instant::now(),
                    trace_limit: if std::env::var_os("EQNTIDE_SCROLL_FIXTURE").is_some() {
                        SCROLL_TRACES_PER_SECOND
                    } else {
                        MAX_TRACES_PER_SECOND
                    },
                    path: PathBuf::from(path),
                    start_unix_seconds: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs_f64(),
                    buckets: BTreeMap::new(),
                })
            })
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_samples_skip_payload_creation() {
        if !enabled() {
            scroll_sample("unused", || panic!("unexpected payload allocation"));
        }
    }

    #[test]
    fn recording_is_bounded_and_does_not_write_until_export() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("diagnostics.json");
        let mut recorder = Recorder {
            started: Instant::now(),
            path: path.clone(),
            trace_limit: MAX_TRACES_PER_SECOND,
            start_unix_seconds: 0.0,
            buckets: BTreeMap::new(),
        };
        for index in 0..MAX_LABELS + 20 {
            recorder.count(&format!("event-{index}"));
        }
        recorder.count("event-0");
        assert_eq!(recorder.buckets[&0].counts.len(), MAX_LABELS);
        assert_eq!(recorder.buckets[&0].counts["event-0"], 2);
        assert!(!path.exists());
        recorder.started = Instant::now() - std::time::Duration::from_secs(MAX_SECONDS);
        recorder.count("expired");
        assert_eq!(recorder.buckets.len(), 1);
    }
}
