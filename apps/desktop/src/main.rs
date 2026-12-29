//! Native Rust desktop. No webview, JavaScript runtime, or MathLive dependency.
#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod batch;
mod commands;
mod dialog;
mod file_drop;
mod i18n;
mod instance;
mod palette;
mod perf;
mod runtime;
mod settings;
mod shortcuts;
mod software_painter;
mod status;
mod theme;
mod ui;
mod update;
mod version;
mod wgpu_runner;
mod window;

mod bootstrap;
mod events;
mod renderer;

use bootstrap::log_file_path;
use events::{Event, EventSender, Rendered};

fn main() {
    bootstrap::run_main();
    perf::diagnostics::finish();
}
