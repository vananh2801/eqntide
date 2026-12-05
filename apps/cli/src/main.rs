//! Command-line conversion and headless Office bridge entry point.
#![forbid(unsafe_code)]

mod cli;

fn main() {
    std::process::exit(cli::run(std::env::args_os()));
}
