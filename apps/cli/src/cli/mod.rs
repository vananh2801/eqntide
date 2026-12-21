//! Command-line interface for `eqntide-cli`.

use std::ffi::OsString;
use std::io::Write;
use std::net::ToSocketAddrs;
use std::path::PathBuf;

use clap::Parser;

mod conversion;
mod dispatch;
mod paths;

use conversion::convert_single_file_with_diagnostics;
use dispatch::run_conversion;
use paths::{collect_docx_files_recursive, default_dir_output, default_file_output, is_docx_file};

static LOGGER: StderrLogger = StderrLogger;

/// Convert equations in a .docx file or directory between OMML and MathType OLE objects.
#[derive(Parser, Debug)]
#[cfg_attr(target_os = "macos", command(version = eqntide::version::release_version()))]
#[cfg_attr(not(target_os = "macos"), command(version))]
#[command(
    name = "eqntide-cli",
    about = "Convert equations in a .docx file or directory (recursively) between OMML and MathType OLE objects."
)]
pub(super) struct Args {
    /// Input .docx file or directory containing .docx files (scanned recursively)
    #[cfg_attr(not(target_os = "macos"), arg(required_unless_present = "server"))]
    #[cfg_attr(target_os = "macos", arg(required_unless_present_any = ["server","wps"]))]
    input: Option<PathBuf>,

    /// Repair WPS registration, manage the independent Ribbon test, or remove both.
    #[cfg(target_os = "macos")]
    #[arg(long, conflicts_with_all=["server","input"], value_parser=["repair","probe","remove-probe","remove"])]
    wps: Option<String>,

    /// Start the local loopback HTTP bridge server (127.0.0.1:17890) for Office/WPS Add-ins and the native desktop
    #[arg(long, short = 's')]
    server: bool,

    /// Loopback host address to bind the bridge server to (127.0.0.1, ::1, or localhost; default: 127.0.0.1)
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Port to bind the bridge server to (default: 17890)
    #[arg(long, default_value_t = 17890)]
    port: u16,

    /// Output .docx file or directory path (default: <input>_mathtype[.docx] or <input>_omml[.docx])
    #[arg(short, long, value_name = "PATH")]
    output: Option<PathBuf>,

    /// Convert MathType OLE / WMF equations in the .docx to Word OMML (<m:oMath>)
    #[arg(short = 'r', long = "to-omml")]
    to_omml: bool,

    /// Target format for all supported equations (default: mathtype)
    #[arg(long, value_enum, conflicts_with = "to_omml")]
    to: Option<TargetArg>,

    /// Optional font name (e.g. "Cambria Math") to apply to OMML runs when using --to-omml
    #[arg(long, value_name = "FONT")]
    math_font: Option<String>,

    /// Show per-equation progress
    #[arg(short, long, conflicts_with = "quiet")]
    verbose: bool,

    /// Only show errors
    #[arg(short, long)]
    quiet: bool,

    /// Keep the original OMML visible and store the MathType objects unseen
    /// (the pre-0.2 behaviour); by default each equation becomes a visible
    /// MathType object with a rendered preview picture
    #[arg(long)]
    omml_fallback: bool,

    /// Picture format of the equation previews: emf is vector (sharp at any
    /// zoom), png is raster. Ignored with --omml-fallback
    #[arg(long, value_enum, default_value_t = PreviewArg::Emf)]
    preview: PreviewArg,

    /// Geometry symbol notation for rendered MathType EMF/PNG previews (textbook or ams)
    #[arg(long, value_enum, default_value_t = SymbolNotationArg::Textbook)]
    symbol_notation: SymbolNotationArg,

    /// Contextual Auto sizing or a fixed equation size in points for both targets
    #[arg(long, value_name = "auto|PT", default_value = "auto", value_parser = parse_font_size)]
    font_size: FontSizeArg,

    /// Maximum parallel worker threads for batch and equation conversion (default: all CPU cores)
    #[arg(short = 'j', long, value_name = "N", value_parser = parse_jobs)]
    jobs: Option<usize>,

    /// Directory where error report bundles are saved on conversion failure
    #[arg(long, value_name = "DIR")]
    error_report_dir: Option<PathBuf>,
}

/// Smart document conversion targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, Default)]
pub(super) enum TargetArg {
    /// Normalize all supported sources to Modern MathType OLE.
    #[default]
    Mathtype,
    /// Normalize MathType and legacy sources to native Word equations.
    Omml,
}

impl Args {
    /// Resolve the explicit target or its reverse-conversion shorthand.
    fn target(&self) -> TargetArg {
        if self.to_omml {
            TargetArg::Omml
        } else {
            self.to.unwrap_or_default()
        }
    }
}

/// `--preview` values.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub(super) enum PreviewArg {
    Emf,
    Png,
}

/// `--symbol-notation` values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, Default)]
pub(super) enum SymbolNotationArg {
    /// Curled lazy-S similarity and slanted parallel relations.
    #[default]
    #[value(alias = "vietnamese")]
    Textbook,
    /// Standard AMS similarity and vertical parallel relations.
    #[value(alias = "international")]
    Ams,
}

impl From<SymbolNotationArg> for eqntide::SymbolNotation {
    fn from(arg: SymbolNotationArg) -> Self {
        match arg {
            SymbolNotationArg::Textbook => Self::Textbook,
            SymbolNotationArg::Ams => Self::Ams,
        }
    }
}

/// Run the CLI with the process's real stdout / stderr. Returns the exit code.
pub(super) fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_with_io(args, &mut std::io::stdout(), &mut std::io::stderr())
}

/// Like [`run`], with explicit output streams (used by the tests).
///
/// Exit codes: `0` success, `1` error or any failed equation, `2` bad usage.
fn run_with_io<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args = match Args::try_parse_from(args) {
        Ok(parsed) => parsed,
        Err(parse_err) => {
            let text = parse_err.render().to_string();
            if parse_err.use_stderr() {
                let _ = write!(err, "{text}");
            } else {
                let _ = write!(out, "{text}");
            }
            return parse_err.exit_code();
        }
    };

    configure_logging(args.verbose, args.quiet);

    #[cfg(target_os = "macos")]
    if let Some(command) = args.wps.as_deref() {
        use eqntide_bridge::macos_wps::{configure, Action};
        let action = match command {
            "repair" => Action::Repair,
            "probe" => Action::Probe,
            "remove-probe" => Action::RemoveProbe,
            "remove" => Action::Remove,
            _ => return 2,
        };
        return match configure(action) {
            Ok(0) => {
                let _ = writeln!(out, "No matching WPS profile. Open WPS first and retry.");
                0
            }
            Ok(count) => {
                let _ = writeln!(
                    out,
                    "Updated {count} WPS profile(s). Fully quit and reopen WPS."
                );
                0
            }
            Err(error) => {
                let _ = writeln!(err, "WPS setup failed: {error}");
                1
            }
        };
    }

    // ── Server Mode ───────────────────────────────────────────────────────────
    if args.server {
        let addr = format_bind_addr(&args.host, args.port);
        if let Err(bind_err) = validate_loopback_host(&addr) {
            let _ = writeln!(err, "Error: {bind_err}");
            return 1;
        }
        let _ = writeln!(out, "Starting local bridge server on http://{addr} ...");
        match eqntide_bridge::start_bridge_server(&addr) {
            Ok(handle) => {
                if let Some(ref dir) = args.error_report_dir {
                    if let Some(resolved) =
                        eqntide::config::resolve_error_report_dir(Some(dir.as_path()))
                    {
                        handle
                            .session_manager()
                            .set_error_report_dir(Some(resolved));
                    }
                }
                let _ = writeln!(
                    out,
                    "Bridge server running on http://{addr}. Press Ctrl+C to stop."
                );
                #[cfg(target_os = "macos")]
                let installed = installed_bridge_identity();
                #[cfg(target_os = "macos")]
                if let Err(error) =
                    eqntide_bridge::macos_wps::configure(eqntide_bridge::macos_wps::Action::Startup)
                {
                    let _ = writeln!(err, "WPS setup failed: {error}");
                }
                while handle.addr().port() != 0 {
                    #[cfg(target_os = "macos")]
                    if installed.is_some() && installed_bridge_identity() != installed {
                        // Let the updated app start its own bridge after replacement or removal.
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                return 0;
            }
            Err(server_err) => {
                let _ = writeln!(err, "Error: failed to start bridge server: {server_err}");
                return 1;
            }
        }
    }

    run_conversion(&args, out, err)
}

/// Parsed Auto or fixed preview size.
#[derive(Debug, Clone, Copy)]
struct FontSizeArg(Option<f32>);

struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }
    fn flush(&self) {}
}

fn format_bind_addr(host: &str, port: u16) -> String {
    let trimmed = host.trim();
    if trimmed.contains(':') && !trimmed.starts_with('[') && !trimmed.ends_with(']') {
        format!("[{trimmed}]:{port}")
    } else {
        format!("{trimmed}:{port}")
    }
}

fn validate_loopback_host(addr: &str) -> Result<(), String> {
    let resolved: Vec<_> = addr
        .to_socket_addrs()
        .map_err(|err| format!("invalid bridge bind address '{addr}': {err}"))?
        .collect();
    if resolved.is_empty() {
        return Err(format!(
            "bridge bind address '{addr}' did not resolve to any loopback address"
        ));
    }
    if let Some(non_loopback) = resolved.iter().find(|sock| !sock.ip().is_loopback()) {
        return Err(format!(
            "refusing to bind plaintext HTTP bridge to non-loopback address {} (from '{addr}'); only loopback addresses (127.0.0.1, ::1, localhost) are allowed",
            non_loopback.ip()
        ));
    }
    Ok(())
}

fn parse_jobs(raw: &str) -> Result<usize, String> {
    let count: usize = raw
        .parse()
        .map_err(|_| format!("'{raw}' is not a positive integer"))?;
    if count >= 1 {
        Ok(count)
    } else {
        Err("jobs must be at least 1".into())
    }
}

fn parse_font_size(raw: &str) -> Result<FontSizeArg, String> {
    if raw.eq_ignore_ascii_case("auto") {
        return Ok(FontSizeArg(None));
    }
    let size: f32 = raw
        .parse()
        .map_err(|_| format!("'{raw}' is not a number"))?;
    if (4.0..=72.0).contains(&size) {
        Ok(FontSizeArg(Some(size)))
    } else {
        Err("font size must be between 4 and 72 points".into())
    }
}

fn log_level(verbose: bool, quiet: bool) -> log::LevelFilter {
    if quiet {
        log::LevelFilter::Error
    } else if verbose {
        log::LevelFilter::Info
    } else {
        log::LevelFilter::Warn
    }
}

fn configure_logging(verbose: bool, quiet: bool) {
    // set_logger fails if already installed (e.g. repeated calls in tests); fine.
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log_level(verbose, quiet));
}

#[cfg(target_os = "macos")]
fn installed_bridge_identity() -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let path = std::path::Path::new("/Applications/EqnTide.app/Contents/MacOS/eqntide-cli");
    if std::env::current_exe().ok()? != path {
        return None;
    }
    let metadata = path.metadata().ok()?;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(test)]
mod tests;
