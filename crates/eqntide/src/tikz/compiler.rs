//! Compile TikZ in a temporary directory and convert the resulting PDF.
//!
//! TeX source -> selected TeX engine -> PDF -> rasterizer or dvisvgm

mod process;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::{
    compose_tex_document, embed_tikz_metadata_in_png, load_tikz_template, read_png_dimensions,
    TikzBackground, TikzEngine, TikzSourceMetadata, DEFAULT_TIKZ_DPI, DEFAULT_TIKZ_TIMEOUT,
    TIKZ_METADATA_VERSION,
};
use process::{read_log, ProcessControl};

const TEX_FILE: &str = "diagram.tex";
const PDF_FILE: &str = "diagram.pdf";
const DVI_FILE: &str = "diagram.dvi";
const XDV_FILE: &str = "diagram.xdv";
const PNG_FILE: &str = "diagram.png";
const SVG_FILE: &str = "diagram.svg";
const DVISVGM_DRIVER_DEF: &str = "\\def\\pgfsysdriver{pgfsys-dvisvgm.def}\n";
#[cfg(windows)]
const GHOSTSCRIPT_NAMES: &[&str] = &["gswin64c", "mgs", "rungs"];
#[cfg(not(windows))]
const GHOSTSCRIPT_NAMES: &[&str] = &["gs"];

/// Source and settings for a single compilation.
#[derive(Debug, Clone)]
pub struct TikzCompileRequest {
    /// TikZ fragment or complete TeX source.
    pub code: String,
    /// Optional per-request document template.
    pub template: Option<String>,
    /// Engine used for PDF compilation.
    pub engine: TikzEngine,
    /// Requested raster resolution, clamped to 72–600 DPI.
    pub dpi: u32,
    /// Raster background.
    pub background: TikzBackground,
    /// Combined time budget for subprocesses.
    pub timeout: Duration,
}

impl Default for TikzCompileRequest {
    fn default() -> Self {
        Self {
            code: String::new(),
            template: None,
            engine: TikzEngine::default(),
            dpi: DEFAULT_TIKZ_DPI,
            background: TikzBackground::default(),
            timeout: DEFAULT_TIKZ_TIMEOUT,
        }
    }
}

/// Compilation, rendering, or subprocess failure.
#[derive(Debug, Default)]
pub struct TikzCompileError {
    /// Concise explanation for display in the editor.
    pub summary: String,
    /// Captured tool output, subject to a size limit.
    pub log: String,
    /// Whether cancellation stopped the operation.
    pub cancelled: bool,
    /// Whether the time budget expired.
    pub timed_out: bool,
    /// Executable name when a required tool could not be started.
    pub missing_tool: Option<String>,
}

impl fmt::Display for TikzCompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.summary)
    }
}

impl std::error::Error for TikzCompileError {}

/// Compiled picture with its physical dimensions and editable source.
#[derive(Debug)]
pub struct TikzCompileOutput {
    /// PNG bytes including the source metadata chunk.
    pub png: Vec<u8>,
    /// Raster width in pixels.
    pub width_px: u32,
    /// Raster height in pixels.
    pub height_px: u32,
    /// Width in typographic points.
    pub width_pt: f32,
    /// Height in typographic points.
    pub height_pt: f32,
    /// Source and effective raster options used for this compile.
    pub metadata: TikzSourceMetadata,
    /// Captured compilation and rasterization output.
    pub log: String,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Compiled SVG picture.
#[derive(Debug)]
pub struct TikzSvgOutput {
    /// UTF-8 SVG with glyphs converted to paths.
    pub svg: String,
    /// Captured compilation and conversion output.
    pub log: String,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Compile a TikZ diagram into a PNG with embedded source.
pub fn compile_tikz_png(
    req: &TikzCompileRequest,
    cancel: Option<&AtomicBool>,
) -> Result<TikzCompileOutput, TikzCompileError> {
    let control = ProcessControl::new(req.timeout, cancel);
    let compiled = compile_tex(req, &control, TexOutputMode::Pdf)?;
    let dpi = req.dpi.clamp(72, 600);
    let raster_log = rasterize_png(compiled.dir.path(), dpi, req.background, &control)?;
    let log = join_logs(&compiled.log, &raster_log);
    let png = std::fs::read(compiled.dir.path().join(PNG_FILE)).map_err(|error| {
        failure(
            format!("could not read rasterized PNG: {error}"),
            log.clone(),
        )
    })?;
    let (width_px, height_px) = read_png_dimensions(&png)
        .map_err(|error| failure(format!("invalid rasterized PNG: {error}"), log.clone()))?;
    let metadata = TikzSourceMetadata {
        v: TIKZ_METADATA_VERSION,
        code: req.code.clone(),
        template: compiled.template,
        engine: req.engine,
        dpi,
        background: req.background,
    };
    let png = embed_tikz_metadata_in_png(&png, &metadata)
        .map_err(|error| failure(format!("could not embed TikZ source: {error}"), log.clone()))?;
    control.check().map_err(|error| add_log(error, &log))?;
    Ok(TikzCompileOutput {
        png,
        width_px,
        height_px,
        width_pt: width_px as f32 * 72.0 / dpi as f32,
        height_pt: height_px as f32 * 72.0 / dpi as f32,
        metadata,
        log,
        elapsed_ms: control.elapsed_ms(),
    })
}

/// Compile a TikZ diagram into SVG via native DVI/XDV and dvisvgm, with a pdftocairo fallback.
pub fn compile_tikz_svg(
    req: &TikzCompileRequest,
    cancel: Option<&AtomicBool>,
) -> Result<TikzSvgOutput, TikzCompileError> {
    let control = ProcessControl::new(req.timeout, cancel);
    let compiled = compile_tex(req, &control, TexOutputMode::Dvi)?;
    let mut dvisvgm = Command::new("dvisvgm");
    dvisvgm.args([
        "--no-fonts",
        "--exact-bbox",
        "-o",
        SVG_FILE,
        compiled.output_file,
    ]);
    let dvisvgm_error = match control.run(&mut dvisvgm, compiled.dir.path()) {
        Ok(svg_log) => {
            let log = join_logs(&compiled.log, &svg_log);
            let svg =
                std::fs::read_to_string(compiled.dir.path().join(SVG_FILE)).map_err(|error| {
                    failure(format!("could not read rendered SVG: {error}"), log.clone())
                })?;
            return Ok(TikzSvgOutput {
                svg,
                log,
                elapsed_ms: control.elapsed_ms(),
            });
        }
        Err(error) if error.cancelled || error.timed_out => return Err(error),
        Err(error) => error,
    };
    // Fall back to PDF + pdftocairo when dvisvgm is unavailable or cannot convert the DVI.
    let pdf = match compile_tex(req, &control, TexOutputMode::Pdf) {
        Ok(pdf) => pdf,
        Err(error) if error.cancelled || error.timed_out => return Err(error),
        Err(_) => return Err(dvisvgm_error),
    };
    let mut cairo = Command::new("pdftocairo");
    cairo.args(["-svg", PDF_FILE, SVG_FILE]);
    let cairo_log = match control.run(&mut cairo, pdf.dir.path()) {
        Ok(log) => log,
        Err(error) if error.cancelled || error.timed_out => return Err(error),
        Err(_) => return Err(dvisvgm_error),
    };
    let log = join_logs(&pdf.log, &cairo_log);
    let svg = std::fs::read_to_string(pdf.dir.path().join(SVG_FILE))
        .map_err(|error| failure(format!("could not read rendered SVG: {error}"), log.clone()))?;
    Ok(TikzSvgOutput {
        svg,
        log,
        elapsed_ms: control.elapsed_ms(),
    })
}

/// List TeX engines with executables on the current PATH.
pub fn detect_available_tex_engines() -> Vec<TikzEngine> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let directories: Vec<_> = std::env::split_paths(&path).collect();
    [
        TikzEngine::Pdflatex,
        TikzEngine::Xelatex,
        TikzEngine::Lualatex,
    ]
    .into_iter()
    .filter(|engine| {
        directories
            .iter()
            .any(|dir| is_executable(dir.join(engine.executable_name())))
    })
    .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TexOutputMode {
    Pdf,
    Dvi,
}

struct CompiledTex {
    dir: tempfile::TempDir,
    template: String,
    log: String,
    output_file: &'static str,
}

fn compile_tex(
    req: &TikzCompileRequest,
    control: &ProcessControl<'_>,
    mode: TexOutputMode,
) -> Result<CompiledTex, TikzCompileError> {
    if req.code.trim().is_empty() {
        return Err(failure("TikZ source is empty", String::new()));
    }
    control.check()?;
    let dir = tempfile::tempdir().map_err(|error| {
        failure(
            format!("could not create temporary TeX directory: {error}"),
            String::new(),
        )
    })?;
    let template = req.template.clone().unwrap_or_else(load_tikz_template);
    let mut document = compose_tex_document(&req.code, &template);
    if mode == TexOutputMode::Dvi && !document.contains("pgfsysdriver") {
        document.insert_str(0, DVISVGM_DRIVER_DEF);
    }
    std::fs::write(dir.path().join(TEX_FILE), document).map_err(|error| {
        failure(
            format!("could not write TikZ source: {error}"),
            String::new(),
        )
    })?;

    let mut command = Command::new(req.engine.executable_name());
    command
        .env("openin_any", "p")
        .env("openout_any", "p")
        .env("TEXMFOUTPUT", dir.path())
        .args([
            "-interaction=nonstopmode",
            "-halt-on-error",
            "--no-shell-escape",
        ]);
    if req.engine == TikzEngine::Lualatex {
        command.arg("--safer");
    }
    let output_file = match (mode, req.engine) {
        (TexOutputMode::Pdf, _) => PDF_FILE,
        (TexOutputMode::Dvi, TikzEngine::Pdflatex) => {
            command.arg("-output-format=dvi");
            DVI_FILE
        }
        (TexOutputMode::Dvi, TikzEngine::Xelatex) => {
            command.arg("-no-pdf");
            XDV_FILE
        }
        (TexOutputMode::Dvi, TikzEngine::Lualatex) => {
            command.arg("--output-format=dvi");
            DVI_FILE
        }
    };
    command
        .arg("-output-directory")
        .arg(dir.path())
        .arg(TEX_FILE);

    let log_path = dir.path().join("diagram.log");
    let log = match control.run(&mut command, dir.path()) {
        Ok(log) => log,
        Err(mut error) => {
            let tex_log = std::fs::File::open(log_path)
                .map(read_log)
                .unwrap_or_default();
            if !error.cancelled && !error.timed_out && error.missing_tool.is_none() {
                if let Some(summary) =
                    tex_error_summary(&tex_log).or_else(|| tex_error_summary(&error.log))
                {
                    error.summary = summary;
                }
            }
            return Err(add_log(error, &tex_log));
        }
    };
    if !dir.path().join(output_file).is_file() {
        return Err(failure(format!("TeX did not produce {output_file}"), log));
    }
    Ok(CompiledTex {
        dir,
        template,
        log,
        output_file,
    })
}

fn rasterize_png(
    dir: &Path,
    dpi: u32,
    background: TikzBackground,
    control: &ProcessControl<'_>,
) -> Result<String, TikzCompileError> {
    let resolution = dpi.to_string();
    let transparent = background == TikzBackground::Transparent;
    let mut cairo = Command::new("pdftocairo");
    cairo.args(["-png", "-singlefile", "-r", &resolution]);
    if transparent {
        cairo.arg("-transp");
    }
    cairo.args([PDF_FILE, "diagram"]);

    let mut ppm = Command::new("pdftoppm");
    ppm.args([
        "-png",
        "-singlefile",
        "-r",
        &resolution,
        PDF_FILE,
        "diagram",
    ]);

    let mut commands = vec![cairo];
    for name in GHOSTSCRIPT_NAMES {
        let mut ghostscript = Command::new(name);
        ghostscript.args([
            "-dSAFER",
            "-dBATCH",
            "-dNOPAUSE",
            "-dFirstPage=1",
            "-dLastPage=1",
            if transparent {
                "-sDEVICE=pngalpha"
            } else {
                "-sDEVICE=png16m"
            },
            &format!("-r{dpi}"),
            "-sOutputFile=diagram.png",
            PDF_FILE,
        ]);
        commands.push(ghostscript);
    }
    commands.push(ppm);

    let mut failures = String::new();
    let mut last = None;
    for mut command in commands {
        let output = dir.join(PNG_FILE);
        match std::fs::remove_file(&output) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(failure(
                    format!("could not clear raster output: {error}"),
                    failures,
                ))
            }
        }
        let error = match control.run(&mut command, dir) {
            Ok(log) if output.is_file() => return Ok(log),
            Ok(log) => failure(
                format!(
                    "{} did not produce a PNG",
                    command.get_program().to_string_lossy()
                ),
                log,
            ),
            Err(error) if error.cancelled || error.timed_out => {
                return Err(add_log(error, &failures))
            }
            Err(error) => error,
        };
        failures.push_str(&format!("{}\n{}\n", error.summary, error.log));
        if last
            .as_ref()
            .is_none_or(|previous: &TikzCompileError| previous.missing_tool.is_some())
            || error.missing_tool.is_none()
        {
            last = Some(error);
        }
    }
    let mut error = last.expect("at least one rasterizer");
    if error.missing_tool.is_some() {
        error.summary = "no PDF rasterizer found (pdftocairo, Ghostscript, or pdftoppm)".into();
    }
    error.log = failures;
    Err(error)
}

fn tex_error_summary(log: &str) -> Option<String> {
    let mut lines = log.lines();
    let message = lines.find_map(|line| line.strip_prefix('!'))?.trim();
    let context = lines
        .take(12)
        .take_while(|line| !line.starts_with('!'))
        .find(|line| line.starts_with("l."));
    let summary = match context {
        Some(line) => format!("{message} ({})", line.trim()),
        None => message.to_owned(),
    };
    Some(summary.chars().take(512).collect())
}

fn failure(summary: impl Into<String>, log: String) -> TikzCompileError {
    TikzCompileError {
        summary: summary.into(),
        log,
        ..TikzCompileError::default()
    }
}

fn add_log(mut error: TikzCompileError, previous: &str) -> TikzCompileError {
    error.log = join_logs(previous, &error.log);
    error
}

fn join_logs(first: &str, second: &str) -> String {
    if first.is_empty() || second.is_empty() {
        format!("{first}{second}")
    } else {
        format!("{first}\n{second}")
    }
}

fn is_executable(path: PathBuf) -> bool {
    #[cfg(windows)]
    let path = path.with_extension("exe");
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}
