//! Runs cancellable TeX jobs and delivers their results to the UI thread.

use super::source::Raster;
use crate::{app::App, i18n::TextKey, status::StatusMessage, Event};
use eframe::egui;
use eqntide::tikz::{self, TikzCompileError, TikzCompileRequest};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
};

const MAX_EXCERPT_LINES: usize = 24;
const MAX_EXCERPT_LINE_CHARS: usize = 240;

/// The requested action after compilation.
pub(super) enum CompilePurpose {
    /// Display a raster preview.
    Preview,
    /// Save a raster preview to this path.
    Png(PathBuf),
    /// Compile a vector diagram for this path.
    Svg(PathBuf),
    /// Publish the raster preview to the active Office session.
    Office,
}

/// Result of one TeX job, tagged with its cancellation token.
pub(crate) struct CompileCompletion {
    cancel: Arc<AtomicBool>,
    outcome: Result<Compiled, Failure>,
}

/// In-flight compilation, joined on close so TeX can terminate.
pub(super) struct CompileJob {
    /// What to do with a successful result.
    pub(super) purpose: CompilePurpose,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl CompileJob {
    /// Represents an active preview without starting a TeX process in a layout test.
    #[cfg(test)]
    pub(super) fn pending_preview() -> Self {
        Self {
            purpose: CompilePurpose::Preview,
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    /// Reports whether Stop has already been requested.
    pub(super) fn is_stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Reports whether source editing would race a pending save.
    pub(super) fn is_saving(&self) -> bool {
        !matches!(self.purpose, CompilePurpose::Preview)
    }

    /// Asks the engine to terminate the active process.
    pub(super) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn finish(mut self) -> CompilePurpose {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        std::mem::replace(&mut self.purpose, CompilePurpose::Preview)
    }
}

impl Drop for CompileJob {
    fn drop(&mut self) {
        self.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl App {
    /// Reports whether the code editor can accept edits during the current job.
    pub(in crate::app) fn is_tikz_saving(&self) -> bool {
        self.tikz.job.as_ref().is_some_and(CompileJob::is_saving)
    }

    /// Reports whether the active TikZ job is winding down after cancellation.
    pub(in crate::app) fn is_tikz_stopping(&self) -> bool {
        self.tikz.job.as_ref().is_some_and(CompileJob::is_stopping)
    }

    /// Compiles the current source when explicitly requested.
    pub(in crate::app) fn start_tikz_preview(&mut self) {
        self.dismiss_tikz_completion();
        if let Some(draft) = &self.tikz.template_draft {
            if !super::template_modal::has_active_tikz_placeholder(draft) {
                self.tikz.template_missing_placeholder_warning = true;
                return;
            }
        }
        if self.tikz.job.is_none()
            && !self.tikz.source.code.trim().is_empty()
            && !self.has_blocking_modal()
        {
            self.start_tikz_compile(CompilePurpose::Preview);
        }
    }

    /// Starts a cancellable worker for the current source snapshot.
    pub(super) fn start_tikz_compile(&mut self, purpose: CompilePurpose) {
        if self.tikz.job.is_some() {
            return;
        }
        let template = match purpose {
            CompilePurpose::Preview => self
                .tikz
                .template_draft
                .as_deref()
                .unwrap_or(&self.tikz.source.template)
                .to_owned(),
            _ => self.tikz.source.template.clone(),
        };
        let source = &mut self.tikz.source;
        source.dpi = source.dpi.clamp(72, 600);
        let request = TikzCompileRequest {
            code: source.code.clone(),
            template: Some(template),
            engine: source.engine,
            dpi: source.dpi,
            background: source.background,
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let tx = self.tx.clone();
        let svg = matches!(purpose, CompilePurpose::Svg(_));
        let worker = thread::spawn(move || {
            let outcome = run_compile(&request, &worker_cancel, svg);
            let _ = tx.send(Event::TikzCompiled(Box::new(CompileCompletion {
                cancel: worker_cancel,
                outcome,
            })));
        });
        self.tikz.notice = None;
        self.tikz.error_log = None;
        self.tikz.job = Some(CompileJob {
            purpose,
            cancel,
            worker: Some(worker),
        });
    }

    /// Applies the active worker result and completes any explicit save action.
    pub(in crate::app) fn handle_tikz_compile(
        &mut self,
        ctx: &egui::Context,
        completion: CompileCompletion,
    ) {
        let Some(job) = self
            .tikz
            .job
            .take_if(|job| Arc::ptr_eq(&job.cancel, &completion.cancel))
        else {
            return;
        };
        let stopped = job.is_stopping();
        let purpose = job.finish();
        match completion.outcome {
            _ if stopped => self.tikz.set_notice(TextKey::TikzCancelled),
            Err(failure) => self.handle_tikz_compile_failure(&purpose, failure.status, failure.log),
            Ok(Compiled::Svg(bytes)) => {
                if let CompilePurpose::Svg(path) = purpose {
                    self.write_tikz_export(path, bytes.as_bytes());
                }
            }
            Ok(Compiled::Png(raster)) => {
                let preview = raster.upload(ctx);
                self.tikz.preview = Some(preview);
                match purpose {
                    CompilePurpose::Preview => {}
                    CompilePurpose::Png(path) => self.save_cached_tikz_png(path),
                    CompilePurpose::Office => self.submit_tikz_session(),
                    CompilePurpose::Svg(_) => unreachable!("a raster job cannot export SVG"),
                }
            }
        }
    }

    fn handle_tikz_compile_failure(
        &mut self,
        purpose: &CompilePurpose,
        status: StatusMessage,
        log: Option<String>,
    ) {
        if !matches!(purpose, CompilePurpose::Preview) {
            self.office.pending = None;
        }
        self.tikz.notice = Some(status);
        self.tikz.error_log = log;
    }
}

/// Keeps only non-redundant error context beyond what is already in `summary`.
pub(super) fn extract_error_excerpt(raw: &str, summary: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let excerpt = if let Some(first_bang) = lines.iter().position(|line| line.starts_with('!')) {
        let first_error = lines[first_bang].trim();
        let mut kept: Vec<String> = Vec::new();
        let mut previous_blank = false;
        let mut saw_line_context = false;
        for (offset, line) in lines[first_bang..].iter().enumerate() {
            let trimmed = line.trim();
            if offset > 0
                && (trimmed == first_error
                    || trimmed.starts_with("Here is how much of TeX's memory")
                    || trimmed.starts_with("Transcript written on")
                    || trimmed.starts_with("!  ==> Fatal error occurred")
                    || trimmed == "! Emergency stop."
                    || trimmed.starts_with("This error message was generated by")
                    || trimmed.starts_with("The control sequence at the end")
                    || trimmed.starts_with("I have just deleted")
                    || trimmed.starts_with("Try typing"))
            {
                break;
            }
            if trimmed == "Type  H <return>  for immediate help."
                || trimmed == "..."
                || (trimmed.starts_with("See the ")
                    && trimmed.ends_with("documentation for explanation."))
            {
                continue;
            }
            if trimmed.is_empty() {
                if saw_line_context {
                    break;
                }
                if !previous_blank && !kept.is_empty() {
                    kept.push(String::new());
                    previous_blank = true;
                }
                continue;
            }
            if trimmed.starts_with("l.") {
                saw_line_context = true;
            }
            previous_blank = false;
            kept.push(truncate_log_line(line));
            if kept.len() >= MAX_EXCERPT_LINES {
                break;
            }
        }
        while kept.last().is_some_and(String::is_empty) {
            kept.pop();
        }
        // Drop the excerpt when every remaining line is already shown in the error summary.
        let has_extra_context = kept.iter().any(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !summary.contains(trimmed.strip_prefix('!').map_or(trimmed, str::trim))
        });
        if has_extra_context {
            if kept.first().is_some_and(|line| {
                line.trim()
                    .strip_prefix('!')
                    .is_some_and(|message| summary.contains(message.trim()))
            }) {
                kept.remove(0);
                while kept.first().is_some_and(String::is_empty) {
                    kept.remove(0);
                }
            }
            kept
        } else {
            Vec::new()
        }
    } else {
        let non_empty: Vec<&str> = lines
            .into_iter()
            .filter(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty() && !summary.contains(trimmed)
            })
            .collect();
        let start = non_empty.len().saturating_sub(MAX_EXCERPT_LINES);
        non_empty[start..]
            .iter()
            .map(|line| truncate_log_line(line))
            .collect()
    };
    excerpt.join("\n")
}

enum Compiled {
    Png(Raster),
    Svg(String),
}

struct Failure {
    status: StatusMessage,
    log: Option<String>,
}

impl From<TikzCompileError> for Failure {
    fn from(error: TikzCompileError) -> Self {
        let status = if error.cancelled {
            TextKey::TikzCancelled.into()
        } else if error.timed_out {
            TextKey::TikzTimedOut.into()
        } else if let Some(tool) = error.missing_tool {
            StatusMessage::format(TextKey::TikzMissingTool, &[("tool", &tool)])
        } else {
            StatusMessage::format(TextKey::TikzCompileError, &[("error", &error.summary)])
        };
        Self {
            status,
            log: Some(extract_error_excerpt(&error.log, &error.summary)),
        }
    }
}

fn truncate_log_line(line: &str) -> String {
    let mut chars = line.chars();
    let truncated: String = chars.by_ref().take(MAX_EXCERPT_LINE_CHARS).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn run_compile(
    request: &TikzCompileRequest,
    cancel: &AtomicBool,
    svg: bool,
) -> Result<Compiled, Failure> {
    if svg {
        return Ok(Compiled::Svg(
            tikz::compile_tikz_svg(request, Some(cancel))?.svg,
        ));
    }
    let output = tikz::compile_tikz_png(request, Some(cancel))?;
    Raster::decode(output.png, output.metadata)
        .map(Compiled::Png)
        .map_err(|status| Failure {
            status,
            log: Some(extract_error_excerpt(&output.log, "")),
        })
}
