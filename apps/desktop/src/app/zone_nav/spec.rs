//! Declarative per-tab workspace zone definitions and ordering.
//!
//! # Adding a New `AppTab` (3-Step Checklist)
//!
//! 1. Add the variant to `AppTab` (`app/mod.rs`) and declare its chrome in `AppTab::chrome()`
//!    (`app/shell/tabs.rs`, plus `SECONDARY_TABS` if reachable from the status bar).
//! 2. Add any new `ZoneKind` variant(s) and map the tab in `zones_for_tab()` below.
//! 3. Wire the tab's footer, content, and activation in `app/shell/tabs.rs`
//!    (`draw_active_tab_footer`, `draw_active_tab_content`, and `activate_tab`).

use crate::app::AppTab;

const EDITOR_ZONES: &[ZoneSpec] = &[
    ZoneSpec::standard(ZoneKind::Sidebar),
    ZoneSpec::standard(ZoneKind::Palette),
    ZoneSpec::focus_locked(ZoneKind::EquationCanvas),
    ZoneSpec::focus_locked(ZoneKind::LatexSource),
    ZoneSpec::standard(ZoneKind::Footer),
    ZoneSpec::standard(ZoneKind::StatusBar),
];

const TIKZ_ZONES: &[ZoneSpec] = &[
    ZoneSpec::standard(ZoneKind::TikzHeader),
    ZoneSpec::conditional(ZoneKind::TikzCode),
    ZoneSpec::standard(ZoneKind::TikzPreview),
    ZoneSpec::standard(ZoneKind::Footer),
    ZoneSpec::standard(ZoneKind::StatusBar),
];

const BATCH_ZONES: &[ZoneSpec] = &[
    ZoneSpec::standard(ZoneKind::BatchToolbar),
    ZoneSpec::conditional(ZoneKind::BatchFileQueue),
    ZoneSpec::standard(ZoneKind::Footer),
    ZoneSpec::standard(ZoneKind::StatusBar),
];

const SETTINGS_ZONES: &[ZoneSpec] = &[
    ZoneSpec::standard(ZoneKind::SettingsContent),
    ZoneSpec::standard(ZoneKind::StatusBar),
];

const ABOUT_ZONES: &[ZoneSpec] = &[
    ZoneSpec::standard(ZoneKind::AboutContent),
    ZoneSpec::standard(ZoneKind::StatusBar),
];

/// Logical workspace navigation zones across all desktop tabs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::app) enum ZoneKind {
    /// Editor left category sidebar.
    Sidebar,
    /// Editor top template and symbol palette.
    Palette,
    /// Editor visual equation canvas (Tab focus-locked).
    EquationCanvas,
    /// Editor bottom LaTeX source box (Tab focus-locked).
    LatexSource,
    /// TikZ left-pane header action bar (Add CWL/Template, Reset/Cancel/Save, or Add/Save).
    TikzHeader,
    /// TikZ left-pane editor or non-empty CWL file list below the header.
    TikzCode,
    /// TikZ raster preview pane.
    TikzPreview,
    /// Batch top toolbar and Back button.
    BatchToolbar,
    /// Batch file queue tree (present only when files are queued).
    BatchFileQueue,
    /// Unified Settings content area including Keyboard Shortcuts.
    SettingsContent,
    /// About tab content area.
    AboutContent,
    /// Shared tab footer bar (Editor, TikZ, Batch).
    Footer,
    /// Shared bottom status and tab-navigation bar.
    StatusBar,
}

impl ZoneKind {
    /// Returns whether this zone is part of Editor window chrome outside the canvas/LaTeX surfaces.
    pub(in crate::app) const fn is_editor_chrome(self) -> bool {
        matches!(
            self,
            Self::Sidebar | Self::Palette | Self::Footer | Self::StatusBar
        )
    }
}

/// Declarative per-zone metadata within a tab's canonical `1..=N` zone layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) struct ZoneSpec {
    /// Logical zone identifier.
    pub(in crate::app) kind: ZoneKind,
    /// Whether `Tab` and `Shift+Tab` remain locked inside this zone as editor no-ops.
    pub(in crate::app) focus_locked: bool,
    /// Whether a positive bounding rectangle is required before including this zone in a snapshot.
    pub(in crate::app) require_rect: bool,
}

impl ZoneSpec {
    /// Standard focusable zone included whenever it has a rect or registered controls.
    pub(in crate::app) const fn standard(kind: ZoneKind) -> Self {
        Self {
            kind,
            focus_locked: false,
            require_rect: false,
        }
    }

    /// Focus-locked editor surface where `Tab` and `Shift+Tab` stay inside the widget.
    pub(in crate::app) const fn focus_locked(kind: ZoneKind) -> Self {
        Self {
            kind,
            focus_locked: true,
            require_rect: false,
        }
    }

    /// Conditional zone omitted from the snapshot whenever its bounding rectangle is absent.
    pub(in crate::app) const fn conditional(kind: ZoneKind) -> Self {
        Self {
            kind,
            focus_locked: false,
            require_rect: true,
        }
    }
}

/// Returns the canonical zone specification order for `tab` (`1..=N`).
pub(in crate::app) const fn zones_for_tab(tab: AppTab) -> &'static [ZoneSpec] {
    match tab {
        AppTab::Editor => EDITOR_ZONES,
        AppTab::Tikz => TIKZ_ZONES,
        AppTab::Batch => BATCH_ZONES,
        AppTab::Settings => SETTINGS_ZONES,
        AppTab::About => ABOUT_ZONES,
    }
}
