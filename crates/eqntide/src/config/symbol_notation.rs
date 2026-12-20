//! Display and rendered-preview conventions for geometry relations.

/// Geometry symbol convention used for EqnTide visual rendering and previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolNotation {
    /// Standard LaTeX similarity and parallelism symbols.
    #[default]
    International,
    /// Vietnamese textbook similarity and parallelism symbols.
    Vietnamese,
}
