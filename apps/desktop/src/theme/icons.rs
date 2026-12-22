//! Sidebar and palette icon styles shared with user preferences.

use serde::{Deserialize, Serialize};

/// Visual icon style used for sidebar category icons and palette tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum IconStyle {
    /// Mathematical font-based icons using STIX Two Math and Nunito Bold.
    #[default]
    Math,
    /// Monochrome geometric Tabler-style outline icons.
    Outline,
}
