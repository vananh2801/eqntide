//! Display and rendered-preview conventions for geometry relations.

/// Geometry symbol convention used for EqnTide visual rendering and previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolNotation {
    /// Textbook geometry convention (curled lazy-S `\backsim` and slanted `\parallel`).
    #[default]
    #[serde(alias = "vietnamese")]
    Textbook,
    /// Standard AMS / LaTeX geometry convention (reversed tilde `\backsim` and vertical `\parallel`).
    #[serde(alias = "international")]
    Ams,
}
