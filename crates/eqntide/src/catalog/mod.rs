//! Shared MathType-style palette inventory and insertion templates.
//!
//! The desktop UI, canvas and TikZ command completion, and LaTeX parser read from this
//! single canonical catalog of symbols, palette templates, and control words:
//!
//! ```text
//! catalog! macro
//!   ├── SYMBOLS  (lookup table for `\word` ─▶ MathML leaf & `mathml_to_latex` reverse map)
//!   ├── ENTRIES  (desktop toolbar palette items with `#?` slot placeholders)
//!   ├── PALETTE             (flat `(group, label, latex)` metadata slice)
//!   ├── COMMANDS            (standalone slash-command completion candidates)
//!   ├── CONTEXTUAL_COMMANDS (context-dependent completion candidates)
//!   └── COMMAND_METADATA    (LaTeX origin and TikZ insertion suffixes)
//! unit_catalog! -> UNIT_COMMANDS (measurement argument vocabulary)
//! ```

pub(crate) mod lookup;
mod templates;
mod tikz;
mod units;
pub use lookup::{symbol, COMMANDS, CONTEXTUAL_COMMANDS, ENTRIES, PALETTE, SYMBOLS};
pub use units::{UNITS, UNIT_COMMANDS, UNIT_PREFIXES};

pub use templates::{attaches_to_previous, matrix, preview_template, template, tooltip_source};
pub use tikz::{
    command_origin, package_math_commands, package_signatures, tikz_math_commands, LatexOrigin,
    TikzMathCommand,
};

use crate::MathNode;

/// Ordered `(group_id, display_title)` categories for the equation palette toolbar.
pub const GROUPS: &[(&str, &str)] = &[
    ("Fences", "Fences"),
    ("Fractions", "Fractions & Radicals"),
    ("Scripts", "Scripts"),
    ("Integrals", "Integrals"),
    ("Sums", "Sums"),
    ("BigOperators", "Products & Big Ops"),
    ("Matrices", "Matrices"),
    ("Embellishments", "Embellishments"),
    ("Bars", "Bars"),
    ("Functions", "Functions"),
    ("LabeledArrows", "Labeled Arrows"),
    ("Boxes", "Boxes"),
    ("Relations", "Relations"),
    ("Operators", "Operators"),
    ("Arrows", "Arrows"),
    ("Logic", "Logic"),
    ("Sets", "Sets"),
    ("Symbols", "Symbols"),
    ("GreekLower", "Lowercase Greek"),
    ("GreekUpper", "Uppercase Greek"),
    ("Spaces", "Spaces & Dots"),
];

/// An insertable template or symbol entry displayed in the equation palette.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// Stable unique identifier (e.g. `"symbol-leq"` or `"Fractions-frac"`).
    pub id: &'static str,
    /// Group identifier matching an entry in [`GROUPS`].
    pub group: &'static str,
    /// Human-readable tooltip and palette label.
    pub label: &'static str,
    /// LaTeX snippet, using `#?` markers for interactive insertion slots.
    pub source: &'static str,
}

/// A named Unicode symbol shared by LaTeX parsing, serialization, and the palette.
#[derive(Clone, Copy, Debug)]
pub struct Symbol {
    /// LaTeX control word without the leading backslash.
    pub name: &'static str,
    /// Rendered Unicode glyph string.
    pub glyph: &'static str,
    /// MathML element tag (`"mi"` or `"mo"`).
    pub tag: &'static str,
    /// Palette group identifier matching [`GROUPS`].
    pub group: &'static str,
    /// Human-readable description.
    pub label: &'static str,
}

#[cfg(test)]
mod tests;
