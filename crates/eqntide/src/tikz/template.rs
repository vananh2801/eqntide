//! Load, save, and apply the per-user TikZ document template.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::{config, Result};

use super::compat;

/// Replacement marker for a TikZ fragment.
pub const TIKZ_CODE_PLACEHOLDER: &str = "{{TIKZ_CODE}}";

macro_rules! standalone_template {
    ($packages:expr) => {
        concat!(
            r"\documentclass[tikz,border=2pt]{standalone}
\usepackage[utf8]{inputenc}
\usepackage{amsmath,amssymb}
\usepackage{tikz}
\usetikzlibrary{calc,angles,quotes,arrows.meta}
",
            $packages,
            r"\begin{document}
{{TIKZ_CODE}}
\end{document}
"
        )
    };
}

/// Portable standalone document with inline package defaults for TikZ fragments.
pub const DEFAULT_TIKZ_TEMPLATE: &str = standalone_template!(concat!(
    include_str!("font_packages.tex"),
    include_str!("alias_packages.tex")
));
const PREVIOUS_TEMPLATE: &str = standalone_template!("");
const ALIAS_ONLY_TEMPLATE: &str = standalone_template!(include_str!("alias_packages.tex"));

const TEMPLATE_FILENAME: &str = "tikz_template.tex";

/// Return the template path in the platform configuration directory.
pub fn tikz_template_path() -> Option<PathBuf> {
    config::config_dir().map(|dir| tikz_template_path_in(&dir))
}

/// Return the template path in an explicit configuration directory.
pub fn tikz_template_path_in(dir: &Path) -> PathBuf {
    dir.join(TEMPLATE_FILENAME)
}

/// Load the configured template, falling back to the built-in template.
pub fn load_tikz_template() -> String {
    config::config_dir().map_or_else(
        || DEFAULT_TIKZ_TEMPLATE.into(),
        |dir| load_tikz_template_in(&dir),
    )
}

/// Load a template from an explicit configuration directory.
pub fn load_tikz_template_in(dir: &Path) -> String {
    let Ok(saved) = std::fs::read_to_string(tikz_template_path_in(dir)) else {
        return DEFAULT_TIKZ_TEMPLATE.into();
    };
    // Upgrade only exact copies of earlier defaults, without rewriting the file.
    match saved.replace("\r\n", "\n").as_str() {
        PREVIOUS_TEMPLATE | ALIAS_ONLY_TEMPLATE => DEFAULT_TIKZ_TEMPLATE.into(),
        _ => saved,
    }
}

/// Save the user template atomically.
pub fn save_tikz_template(content: &str) -> Result<()> {
    save_tikz_template_in(&require_config_dir()?, content)
}

/// Save a template atomically in an explicit configuration directory.
pub fn save_tikz_template_in(dir: &Path, content: &str) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(content.as_bytes())?;
    staged.flush()?;
    staged
        .persist(tikz_template_path_in(dir))
        .map_err(|error| error.error)?;
    Ok(())
}

/// Restore the built-in user template and return its contents.
pub fn reset_tikz_template() -> Result<String> {
    reset_tikz_template_in(&require_config_dir()?)
}

/// Restore the built-in template in an explicit configuration directory.
pub fn reset_tikz_template_in(dir: &Path) -> Result<String> {
    save_tikz_template_in(dir, DEFAULT_TIKZ_TEMPLATE)?;
    Ok(DEFAULT_TIKZ_TEMPLATE.into())
}

/// Compose a TeX document and add any needed compatibility definitions.
pub fn compose_tex_document(code: &str, template: &str) -> String {
    let composed = if code.trim_start().starts_with(r"\documentclass") {
        code.into()
    } else if template.contains(TIKZ_CODE_PLACEHOLDER) {
        template.replace(TIKZ_CODE_PLACEHOLDER, code)
    } else {
        let offset = template.rfind(r"\end{document}").unwrap_or(template.len());
        let (before, after) = template.split_at(offset);
        format!("{before}\n{code}\n{after}")
    };
    compat::inject_compat_preamble(&composed)
}

fn require_config_dir() -> io::Result<PathBuf> {
    config::config_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "EqnTide configuration directory is unavailable",
        )
    })
}
