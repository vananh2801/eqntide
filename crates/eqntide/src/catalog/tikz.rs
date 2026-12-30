//! LaTeX provenance and TikZ completion metadata for catalog control words.

use super::lookup::COMMAND_METADATA;
use super::{COMMANDS, CONTEXTUAL_COMMANDS, SYMBOLS};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// The LaTeX source that provides a catalog control word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatexOrigin {
    /// A TeX primitive or a command supplied by the LaTeX kernel.
    Core,
    /// A command supplied by the AMS math or symbol packages.
    Ams,
    /// A command supplied by the named CTAN package.
    CtanPackage(&'static str),
    /// A command supplied by EqnTide's compatibility macros for TikZ.
    CompatMacro,
}

/// A catalog control word that can be suggested in TikZ math mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TikzMathCommand {
    /// Bare control word without the leading backslash.
    pub name: &'static str,
    /// LaTeX source that provides the control word.
    pub origin: LatexOrigin,
    /// Empty argument groups to insert with the control word, when useful.
    pub arg_suffix: Option<&'static str>,
}

/// Return the unique TikZ math completions in catalog order.
///
/// The six arguments of \genfrac are left for the author to fill in.
pub fn tikz_math_commands() -> &'static [TikzMathCommand] {
    static TIKZ_MATH_COMMANDS: OnceLock<Vec<TikzMathCommand>> = OnceLock::new();

    TIKZ_MATH_COMMANDS.get_or_init(|| {
        let mut seen = HashSet::new();
        SYMBOLS
            .iter()
            .map(|symbol| symbol.name)
            .chain(
                COMMANDS
                    .iter()
                    .chain(CONTEXTUAL_COMMANDS)
                    .map(|entry| entry.0),
            )
            .filter(|&name| is_control_word(name) && seen.insert(name))
            .filter_map(|name| match command_metadata().get(name).copied()? {
                CommandMetadata::Completion(origin, arg_suffix) => Some(TikzMathCommand {
                    name,
                    origin,
                    arg_suffix,
                }),
                CommandMetadata::Shortcut | CommandMetadata::CompileOnly => None,
            })
            .collect()
    })
}

/// Look up a bare catalog control word, including compile-only compatibility words.
///
/// Main-tab shortcuts, compound recipes, and unknown names have no origin.
pub fn command_origin(name: &str) -> Option<LatexOrigin> {
    if !is_control_word(name) {
        return None;
    }
    match command_metadata().get(name)? {
        CommandMetadata::Completion(origin, _) => Some(*origin),
        CommandMetadata::CompileOnly => Some(LatexOrigin::CompatMacro),
        CommandMetadata::Shortcut => None,
    }
}

/// The provenance annotation for a catalog control word.
#[derive(Clone, Copy)]
pub(super) enum CommandMetadata {
    /// A TikZ completion with its origin and optional argument suffix.
    Completion(LatexOrigin, Option<&'static str>),
    /// A compatibility macro available at compile time.
    CompileOnly,
    /// A main-tab name for an environment or expansion.
    Shortcut,
}

fn command_metadata() -> &'static HashMap<&'static str, CommandMetadata> {
    static METADATA: OnceLock<HashMap<&'static str, CommandMetadata>> = OnceLock::new();
    METADATA.get_or_init(|| COMMAND_METADATA.iter().copied().collect())
}

fn is_control_word(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphabetic())
}
