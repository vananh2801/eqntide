//! Time-bounded tool execution with logs captured into temporary files.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::{failure, join_logs, TikzCompileError};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_LOG_BYTES: u64 = 128 * 1024;

/// Share cancellation and a single time budget across subprocesses.
pub(super) struct ProcessControl<'a> {
    begin: Instant,
    timeout: Duration,
    cancel: Option<&'a AtomicBool>,
}

impl<'a> ProcessControl<'a> {
    /// Start timing a compilation.
    pub(super) fn new(timeout: Duration, cancel: Option<&'a AtomicBool>) -> Self {
        Self {
            begin: Instant::now(),
            timeout,
            cancel,
        }
    }

    /// Stop on cancellation or when the common time budget expires.
    pub(super) fn check(&self) -> Result<(), TikzCompileError> {
        if self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(TikzCompileError {
                cancelled: true,
                ..failure("TikZ compilation cancelled", String::new())
            });
        }
        if self.begin.elapsed() >= self.timeout {
            return Err(TikzCompileError {
                timed_out: true,
                ..failure("TikZ compilation timed out", String::new())
            });
        }
        Ok(())
    }

    /// Return elapsed time for the whole compilation.
    pub(super) fn elapsed_ms(&self) -> u64 {
        self.begin
            .elapsed()
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX)
    }

    /// Run one tool and collect its output without blocking on pipes.
    pub(super) fn run(
        &self,
        command: &mut Command,
        dir: &Path,
    ) -> Result<String, TikzCompileError> {
        self.check()?;
        let stdout = tool_log(dir)?;
        let stderr = tool_log(dir)?;
        let program = command.get_program().to_string_lossy().into_owned();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(clone_log(&stdout)?))
            .stderr(Stdio::from(clone_log(&stderr)?))
            .spawn()
            .map_err(|error| {
                let missing_tool =
                    (error.kind() == io::ErrorKind::NotFound).then(|| program.clone());
                TikzCompileError {
                    missing_tool,
                    ..failure(format!("could not start {program}: {error}"), String::new())
                }
            })?;
        let status = self.wait(&mut child, &program);
        let log = join_logs(&read_log(stdout), &read_log(stderr));
        match status {
            Ok(status) if status.success() => Ok(log),
            Ok(status) => Err(failure(format!("{program} exited with {status}"), log)),
            Err(mut error) => {
                error.log = log;
                Err(error)
            }
        }
    }

    fn wait(&self, child: &mut Child, program: &str) -> Result<ExitStatus, TikzCompileError> {
        loop {
            if let Err(error) = self.check() {
                stop_child(child);
                return Err(error);
            }
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) => std::thread::sleep(
                    POLL_INTERVAL.min(self.timeout.saturating_sub(self.begin.elapsed())),
                ),
                Err(error) => {
                    stop_child(child);
                    return Err(failure(
                        format!("could not wait for {program}: {error}"),
                        String::new(),
                    ));
                }
            }
        }
    }
}

/// Read the bounded tail of a tool log, tolerating non-UTF-8 output.
pub(super) fn read_log(mut file: File) -> String {
    let result = (|| -> io::Result<Vec<u8>> {
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(MAX_LOG_BYTES)))?;
        let mut bytes = Vec::new();
        file.take(MAX_LOG_BYTES).read_to_end(&mut bytes)?;
        Ok(bytes)
    })();
    result
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn tool_log(dir: &Path) -> Result<File, TikzCompileError> {
    tempfile::tempfile_in(dir)
        .map_err(|error| failure(format!("could not create tool log: {error}"), String::new()))
}

fn clone_log(log: &File) -> Result<File, TikzCompileError> {
    log.try_clone()
        .map_err(|error| failure(format!("could not open tool log: {error}"), String::new()))
}

fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
