//! Native Rust desktop. No webview, JavaScript runtime, or MathLive dependency.
#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod batch;
mod commands;
mod dialog;
mod file_drop;
mod i18n;
mod idle_diagnostics;
mod instance;
mod palette;
mod platform_input;
mod runtime;
mod settings;
mod shortcuts;
mod software_painter;
mod theme;
mod ui;
mod update;
mod version;
mod wgpu_runner;

mod bootstrap;
mod events;
mod renderer;

use bootstrap::log_file_path;
use events::{Event, EventSender, Rendered};

fn main() {
    bootstrap::run_main();
    idle_diagnostics::finish();
}
