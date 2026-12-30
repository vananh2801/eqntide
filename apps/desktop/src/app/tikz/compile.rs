//! Runs cancellable TeX and PNG preparation jobs and delivers results to the UI thread.

use super::source::{preview_error_status, PrepareFailure, PreparedPreview};
use crate::{app::App, i18n::TextKey, status::StatusMessage, Event, EventSender};
use eframe::egui;
use eqntide::tikz::{self, TikzCompileError, TikzCompileRequest, TikzSourceMetadata};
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
const MAX_RETIRING_JOBS: usize = 4;

/// Test replacement signature for `tikz::compile_tikz_png`.
#[cfg(test)]
pub(super) type TexCompileOverride = Arc<
    dyn Fn(&TikzCompileRequest, &AtomicBool) -> Result<tikz::TikzCompileOutput, TikzCompileError>
        + Send
        + Sync,
>;

/// The requested action after compilation or preview preparation.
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

/// Result of one TeX or PNG preparation job, tagged with its cancellation token.
pub(crate) struct CompileCompletion {
    cancel: Arc<AtomicBool>,
    outcome: Result<Compiled, Failure>,
}

/// In-flight or queued compilation/preparation job, joined on shutdown so workers exit cleanly.
pub(super) struct CompileJob {
    /// What to do with a successful result.
    pub(super) purpose: CompilePurpose,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    queued: Option<QueuedTask>,
}

impl CompileJob {
    /// Represents an active preview without starting a TeX process in a layout test.
    #[cfg(test)]
    pub(super) fn pending_preview() -> Self {
        Self {
            purpose: CompilePurpose::Preview,
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
            queued: None,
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

    /// Asks the engine or preparation worker to terminate without blocking the UI thread.
    pub(super) fn cancel(&self) {
        let active_worker = self
            .worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished());
        let was_cancelled = self.cancel.swap(true, Ordering::Relaxed);
        if !was_cancelled && (active_worker || self.queued.is_some()) {
            crate::perf::diagnostics::count("tikz-stop");
        }
        if let Some(queued) = &self.queued {
            if !queued.notified.swap(true, Ordering::AcqRel) {
                let _ = queued
                    .tx
                    .send(Event::TikzCompiled(Box::new(CompileCompletion {
                        cancel: Arc::clone(&self.cancel),
                        outcome: Err(Failure::cancelled()),
                    })));
            }
        }
    }

    /// Retires this job on figure switch or retry without joining an unfinished worker on the UI thread.
    pub(super) fn retire_into(mut self, retiring: &mut Vec<CompileJob>) {
        self.queued = None;
        if self.worker.as_ref().is_none_or(JoinHandle::is_finished) {
            self.cancel.store(true, Ordering::Relaxed);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
            return;
        }
        self.cancel();
        retiring.push(self);
    }

    fn finish(mut self) -> CompilePurpose {
        self.queued = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        std::mem::replace(&mut self.purpose, CompilePurpose::Preview)
    }
}

impl Drop for CompileJob {
    fn drop(&mut self) {
        self.queued = None;
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Optional worker test hooks for deterministic pause and TeX invocation counting.
#[cfg(test)]
#[derive(Clone, Default)]
pub(super) struct WorkerHooks {
    /// Total TeX compile invocations observed by the worker.
    pub(super) tex_calls: Arc<std::sync::atomic::AtomicUsize>,
    /// Optional replacement for `tikz::compile_tikz_png` in tests.
    pub(super) tex_override: Option<TexCompileOverride>,
    /// Optional barrier executed before image preparation starts.
    pub(super) prepare_gate: Option<Arc<TestGate>>,
}

/// Synchronization gate that pauses a worker between stages until released by a test.
#[cfg(test)]
pub(super) struct TestGate {
    entered_tx: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
    released: std::sync::Mutex<bool>,
    condvar: std::sync::Condvar,
}

#[cfg(test)]
impl TestGate {
    /// Creates a paused worker gate and returns `(gate, entered_rx)` for the test thread.
    pub(super) fn new() -> (Arc<Self>, std::sync::mpsc::Receiver<()>) {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let gate = Arc::new(Self {
            entered_tx: std::sync::Mutex::new(Some(entered_tx)),
            released: std::sync::Mutex::new(false),
            condvar: std::sync::Condvar::new(),
        });
        (gate, entered_rx)
    }

    /// Releases any worker paused at this gate.
    pub(super) fn release(&self) {
        let mut released = self.released.lock().unwrap_or_else(|err| err.into_inner());
        *released = true;
        self.condvar.notify_all();
    }

    fn wait(&self) {
        if let Some(sender) = self
            .entered_tx
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
        {
            let _ = sender.send(());
        }
        let mut released = self.released.lock().unwrap_or_else(|err| err.into_inner());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while !*released {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let (guard, result) = self
                .condvar
                .wait_timeout(released, remaining)
                .unwrap_or_else(|err| err.into_inner());
            released = guard;
            if result.timed_out() {
                break;
            }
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
        if self.tikz.job.as_ref().is_none_or(CompileJob::is_stopping)
            && !self.tikz.source.code.trim().is_empty()
            && !self.has_blocking_modal()
        {
            self.start_tikz_compile(CompilePurpose::Preview);
        }
    }

    /// Starts a cancellable worker for the current source snapshot.
    pub(super) fn start_tikz_compile(&mut self, purpose: CompilePurpose) {
        if self.tikz.job.as_ref().is_some_and(|job| !job.is_stopping()) {
            return;
        }
        if self.tikz.job.is_some() {
            self.tikz.retire_active_job();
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
        let max_texture_side = self.tikz.effective_max_texture_side();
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
        let svg = matches!(purpose, CompilePurpose::Svg(_));
        self.start_tikz_job(
            purpose,
            JobTask::Compile {
                request,
                svg,
                max_texture_side,
                #[cfg(test)]
                hooks: self.tikz.worker_hooks.clone(),
            },
        );
    }

    /// Starts off-thread Base64 decoding, metadata check/tagging, and pixel preparation for a supplied PNG.
    pub(super) fn start_tikz_supplied_png_prepare(
        &mut self,
        encoded: String,
        source: TikzSourceMetadata,
    ) {
        if self.tikz.job.is_some() {
            self.tikz.retire_active_job();
        }
        let max_texture_side = self.tikz.effective_max_texture_side();
        self.start_tikz_job(
            CompilePurpose::Preview,
            JobTask::SuppliedPng {
                encoded,
                source,
                max_texture_side,
                #[cfg(test)]
                hooks: self.tikz.worker_hooks.clone(),
            },
        );
    }

    /// Applies the active worker result and completes any explicit save action.
    pub(in crate::app) fn handle_tikz_compile(
        &mut self,
        ctx: &egui::Context,
        completion: CompileCompletion,
    ) {
        let current_limit = self.tikz.update_max_texture_side(ctx);
        if let Some(index) = self
            .tikz
            .retiring_jobs
            .iter()
            .position(|job| Arc::ptr_eq(&job.cancel, &completion.cancel))
        {
            let retired = self.tikz.retiring_jobs.swap_remove(index);
            let _ = retired.finish();
            self.promote_queued_tikz_job();
            return;
        }
        reap_finished_jobs(&mut self.tikz.retiring_jobs);
        let Some(job) = self
            .tikz
            .job
            .take_if(|job| Arc::ptr_eq(&job.cancel, &completion.cancel))
        else {
            self.promote_queued_tikz_job();
            return;
        };
        let stopped = job.is_stopping();
        let purpose = job.finish();
        self.promote_queued_tikz_job();
        match completion.outcome {
            _ if stopped => self.tikz.set_notice(TextKey::TikzCancelled),
            Err(failure) if failure.cancelled => self.tikz.set_notice(TextKey::TikzCancelled),
            Err(failure) => self.handle_tikz_compile_failure(&purpose, failure.status, failure.log),
            Ok(Compiled::Svg(bytes)) => {
                if let CompilePurpose::Svg(path) = purpose {
                    self.write_tikz_export(path, bytes.as_bytes());
                }
            }
            Ok(Compiled::Png(prepared)) => {
                if prepared.needs_reprepare(current_limit) {
                    let (png, source) = prepared.into_reprepare_inputs();
                    self.start_tikz_reprepare(purpose, png, source, current_limit);
                    return;
                }
                let preview = prepared.upload(ctx);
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

    fn start_tikz_reprepare(
        &mut self,
        purpose: CompilePurpose,
        png: Arc<[u8]>,
        source: TikzSourceMetadata,
        max_texture_side: u32,
    ) {
        self.start_tikz_job(
            purpose,
            JobTask::Reprepare {
                png,
                source,
                max_texture_side,
                #[cfg(test)]
                hooks: self.tikz.worker_hooks.clone(),
            },
        );
    }

    fn start_tikz_job(&mut self, purpose: CompilePurpose, task: JobTask) {
        reap_finished_jobs(&mut self.tikz.retiring_jobs);
        let cancel = Arc::new(AtomicBool::new(false));
        let tx = self.tx.clone();
        self.tikz.notice = None;
        self.tikz.error_log = None;
        let job = if self.tikz.retiring_jobs.len() >= MAX_RETIRING_JOBS {
            CompileJob {
                purpose,
                cancel,
                worker: None,
                queued: Some(QueuedTask {
                    task,
                    tx,
                    notified: AtomicBool::new(false),
                }),
            }
        } else {
            let worker = spawn_task_worker(task, Arc::clone(&cancel), tx);
            CompileJob {
                purpose,
                cancel,
                worker: Some(worker),
                queued: None,
            }
        };
        self.tikz.job = Some(job);
    }

    fn promote_queued_tikz_job(&mut self) {
        reap_finished_jobs(&mut self.tikz.retiring_jobs);
        if self.tikz.retiring_jobs.len() >= MAX_RETIRING_JOBS {
            return;
        }
        let Some(job) = self.tikz.job.as_mut() else {
            return;
        };
        if job.is_stopping() {
            return;
        }
        if let Some(queued) = job.queued.take() {
            job.worker = Some(spawn_task_worker(
                queued.task,
                Arc::clone(&job.cancel),
                queued.tx,
            ));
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

/// Joins and removes any retired worker handles that have already finished.
pub(super) fn reap_finished_jobs(retiring: &mut Vec<CompileJob>) {
    let mut index = 0;
    while index < retiring.len() {
        let finished = retiring[index]
            .worker
            .as_ref()
            .is_none_or(JoinHandle::is_finished);
        if finished {
            let job = retiring.swap_remove(index);
            let _ = job.finish();
        } else {
            index += 1;
        }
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

enum JobTask {
    Compile {
        request: TikzCompileRequest,
        svg: bool,
        max_texture_side: u32,
        #[cfg(test)]
        hooks: Option<WorkerHooks>,
    },
    SuppliedPng {
        encoded: String,
        source: TikzSourceMetadata,
        max_texture_side: u32,
        #[cfg(test)]
        hooks: Option<WorkerHooks>,
    },
    Reprepare {
        png: Arc<[u8]>,
        source: TikzSourceMetadata,
        max_texture_side: u32,
        #[cfg(test)]
        hooks: Option<WorkerHooks>,
    },
}

struct QueuedTask {
    task: JobTask,
    tx: EventSender<Event>,
    notified: AtomicBool,
}

enum Compiled {
    Png(PreparedPreview),
    Svg(String),
}

struct Failure {
    status: StatusMessage,
    log: Option<String>,
    cancelled: bool,
}

impl Failure {
    fn cancelled() -> Self {
        Self {
            status: TextKey::TikzCancelled.into(),
            log: None,
            cancelled: true,
        }
    }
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
            cancelled: error.cancelled,
        }
    }
}

fn spawn_task_worker(
    task: JobTask,
    worker_cancel: Arc<AtomicBool>,
    tx: EventSender<Event>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let outcome = run_task(task, &worker_cancel);
        let _ = tx.send(Event::TikzCompiled(Box::new(CompileCompletion {
            cancel: worker_cancel,
            outcome,
        })));
    })
}

fn run_task(task: JobTask, cancel: &AtomicBool) -> Result<Compiled, Failure> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::cancelled());
    }
    match task {
        JobTask::Compile {
            request,
            svg,
            max_texture_side,
            #[cfg(test)]
            hooks,
        } => run_compile(
            &request,
            cancel,
            svg,
            max_texture_side,
            #[cfg(test)]
            hooks.as_ref(),
        ),
        JobTask::SuppliedPng {
            encoded,
            source,
            max_texture_side,
            #[cfg(test)]
            hooks,
        } => run_supplied_png(
            &encoded,
            source,
            max_texture_side,
            cancel,
            #[cfg(test)]
            hooks.as_ref(),
        ),
        JobTask::Reprepare {
            png,
            source,
            max_texture_side,
            #[cfg(test)]
            hooks,
        } => finish_prepare(
            png,
            source,
            max_texture_side,
            cancel,
            None,
            #[cfg(test)]
            hooks.as_ref(),
        ),
    }
}

fn run_compile(
    request: &TikzCompileRequest,
    cancel: &AtomicBool,
    svg: bool,
    max_texture_side: u32,
    #[cfg(test)] hooks: Option<&WorkerHooks>,
) -> Result<Compiled, Failure> {
    if svg {
        return Ok(Compiled::Svg(
            tikz::compile_tikz_svg(request, Some(cancel))?.svg,
        ));
    }
    let output = {
        let _timer = super::metrics::Stage::start("tikz-compile");
        compile_png_with_hooks(
            request,
            cancel,
            #[cfg(test)]
            hooks,
        )?
    };
    finish_prepare(
        Arc::from(output.png),
        output.metadata,
        max_texture_side,
        cancel,
        Some(&output.log),
        #[cfg(test)]
        hooks,
    )
}

fn run_supplied_png(
    encoded: &str,
    source: TikzSourceMetadata,
    max_texture_side: u32,
    cancel: &AtomicBool,
    #[cfg(test)] hooks: Option<&WorkerHooks>,
) -> Result<Compiled, Failure> {
    let png = eqntide::base64_decode(encoded).ok_or_else(|| Failure {
        status: TextKey::TikzInvalidPreview.into(),
        log: None,
        cancelled: false,
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::cancelled());
    }
    let embedded = tikz::extract_tikz_metadata_from_png(&png).map_err(|error| Failure {
        status: preview_error_status(error),
        log: None,
        cancelled: false,
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::cancelled());
    }
    let (metadata, png) = match embedded {
        Some(metadata) => (metadata, png),
        None => {
            let tagged =
                tikz::embed_tikz_metadata_in_png(&png, &source).map_err(|error| Failure {
                    status: preview_error_status(error),
                    log: None,
                    cancelled: false,
                })?;
            (source, tagged)
        }
    };
    finish_prepare(
        Arc::from(png),
        metadata,
        max_texture_side,
        cancel,
        None,
        #[cfg(test)]
        hooks,
    )
}

fn finish_prepare(
    png: Arc<[u8]>,
    source: TikzSourceMetadata,
    max_texture_side: u32,
    cancel: &AtomicBool,
    error_log: Option<&str>,
    #[cfg(test)] hooks: Option<&WorkerHooks>,
) -> Result<Compiled, Failure> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::cancelled());
    }
    #[cfg(test)]
    if let Some(gate) = hooks.and_then(|hook| hook.prepare_gate.as_ref()) {
        gate.wait();
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::cancelled());
    }
    PreparedPreview::prepare(png, source, max_texture_side, cancel)
        .map(Compiled::Png)
        .map_err(|failure| match failure {
            PrepareFailure::Cancelled => Failure::cancelled(),
            PrepareFailure::Invalid(status) => Failure {
                status,
                log: error_log.map(|raw| extract_error_excerpt(raw, "")),
                cancelled: false,
            },
        })
}

fn compile_png_with_hooks(
    request: &TikzCompileRequest,
    cancel: &AtomicBool,
    #[cfg(test)] hooks: Option<&WorkerHooks>,
) -> Result<tikz::TikzCompileOutput, TikzCompileError> {
    #[cfg(test)]
    if let Some(hooks) = hooks {
        hooks.tex_calls.fetch_add(1, Ordering::Relaxed);
        if let Some(override_fn) = &hooks.tex_override {
            return override_fn(request, cancel);
        }
    }
    tikz::compile_tikz_png(request, Some(cancel))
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
