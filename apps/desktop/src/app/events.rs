//! Background event draining, debounced LaTeX parsing, and background work routing.

use super::App;
use crate::Event;
use eframe::egui;

impl App {
    /// Services nonvisual work without depending on an OS redraw being delivered.
    pub(crate) fn process_background(&mut self, ctx: &egui::Context) {
        if ctx.current_pass_index() != 0 {
            return;
        }
        self.process_events(ctx);
        if ctx.input(|input| {
            !input.raw.focused
                || input.viewport().minimized == Some(true)
                || input.viewport().occluded == Some(true)
        }) {
            self.canvas_input.caret_blink = None;
            self.request_latex_parse(ctx);
        }
        self.drain_before_close(ctx);
    }

    /// Drains all queued background and IPC [`Event`] messages for the current frame.
    pub(super) fn process_events(&mut self, ctx: &egui::Context) {
        self.tx.clear_native_wake();
        while let Ok(event) = self.rx.try_recv() {
            crate::perf::diagnostics::count("background-event");
            match event {
                Event::SettingsSaveError(path, error) => self.report_settings_error(&path, &error),
                Event::Launch(args) => self.handle_launch_event(args, ctx),
                Event::Window(request) => self.handle_window_event(request, ctx),
                Event::Bridge(result) => self.handle_bridge_event(result, ctx),
                Event::Latex(generation, result) => self.handle_latex_event(generation, result),
                Event::Session(id, result) => self.handle_session_event(id, result, ctx),
                Event::TikzCompiled(result) => self.handle_tikz_compile(ctx, *result),
                Event::TikzVocabLoaded(update) => self.handle_tikz_vocab_loaded(*update),
                Event::TikzCwlPaths(paths) => self.handle_tikz_cwl_paths(paths),
                Event::Finished(result) => self.handle_finish_event(result, ctx),
                Event::Paths(paths) => self.add_files(paths),
                #[cfg(target_os = "linux")]
                Event::FileDrag(event) => self
                    .batch
                    .file_drag
                    .handle_wayland(event, ctx.zoom_factor()),
                #[cfg(test)]
                Event::BackgroundImage(path) => self.set_background_image_from_path(&path, ctx),
                Event::BackgroundImportStarted(seq) => self.handle_background_import_started(seq),
                Event::BackgroundImported(seq, result) => {
                    self.finish_background_import(seq, result, ctx);
                }
                Event::Batch(item_idx, result) => self.handle_batch_item_event(item_idx, result),
                Event::BatchReportSaved(path) => {
                    self.batch.batch_run.error_report_path = Some(path);
                }
                Event::BatchDone => self.handle_batch_done(),
                Event::UpdateCheck(seq, result) => self.handle_update_check(seq, result),
                Event::UpdateDownloadProgress(seq, progress) => {
                    self.handle_update_progress(seq, progress)
                }
                Event::UpdateVerifying(seq) => self.handle_update_verifying(seq),
                Event::UpdateInstalling(seq) => self.handle_update_installing(seq),
                Event::UpdateInstallFinished(seq, result) => {
                    self.handle_update_finished(seq, result, ctx)
                }
                Event::ErrorReportDir(path) => self.handle_error_report_dir(path),
            }
        }
    }

    /// Returns whether a native background notification still needs service.
    pub(crate) fn has_background_wake(&self) -> bool {
        self.tx.has_native_wake()
    }
}
