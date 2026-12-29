//! Declarative desktop tab shell descriptors and active-tab dispatch helpers.
//!
//! # Adding a New `AppTab` (3-Step Checklist)
//!
//! 1. Add the variant to `AppTab` (`app/mod.rs`) and declare its chrome in `AppTab::chrome()`
//!    below (plus `SECONDARY_TABS` if the tab has a status-bar navigation button).
//! 2. Add any new `ZoneKind` variant(s) and map the tab in `zones_for_tab()`
//!    (`app/zone_nav/spec.rs`).
//! 3. Wire the tab's footer, content, and activation in `draw_active_tab_footer()`,
//!    `draw_active_tab_content()`, and `activate_tab()` below.

use crate::{
    app::{App, AppTab},
    i18n::TextKey,
    theme,
};
use eframe::egui;

/// Secondary tabs rendered as status-bar navigation buttons in display order.
pub(in crate::app) const SECONDARY_TABS: &[AppTab] =
    &[AppTab::Batch, AppTab::Tikz, AppTab::Settings, AppTab::About];

/// Status-bar navigation button metadata for secondary tabs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) struct StatusNavSpec {
    /// Tabler icon name rendered in the status bar.
    pub(in crate::app) icon: &'static str,
    /// Localized tooltip/label text key.
    pub(in crate::app) label: TextKey,
}

/// Declarative shell chrome layout descriptor for an `AppTab`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) struct TabChromeSpec {
    /// Whether the left category sidebar is shown.
    pub(in crate::app) has_sidebar: bool,
    /// Whether the top template/symbol palette ribbon is shown.
    pub(in crate::app) has_palette: bool,
    /// Whether the bottom tab-specific footer bar is shown.
    pub(in crate::app) has_footer: bool,
    /// Vertical inner margin (in DIP) applied to the central panel.
    pub(in crate::app) central_vertical_padding: i8,
    /// Optional status-bar navigation entry for secondary tabs.
    pub(in crate::app) status_nav: Option<StatusNavSpec>,
}

impl AppTab {
    /// Returns the declarative shell chrome specification for `self`.
    pub(in crate::app) const fn chrome(self) -> TabChromeSpec {
        match self {
            Self::Editor => TabChromeSpec {
                has_sidebar: true,
                has_palette: true,
                has_footer: true,
                central_vertical_padding: super::CONTENT_PADDING,
                status_nav: None,
            },
            Self::Batch => TabChromeSpec {
                has_sidebar: false,
                has_palette: false,
                has_footer: true,
                central_vertical_padding: theme::SPACE_LG as i8,
                status_nav: Some(StatusNavSpec {
                    icon: "file-type-docx",
                    label: TextKey::ShellBatch,
                }),
            },
            Self::Tikz => TabChromeSpec {
                has_sidebar: false,
                has_palette: false,
                has_footer: true,
                central_vertical_padding: theme::SPACE_LG as i8,
                status_nav: Some(StatusNavSpec {
                    icon: "geometry",
                    label: TextKey::TikzTab,
                }),
            },
            Self::Settings => TabChromeSpec {
                has_sidebar: false,
                has_palette: false,
                has_footer: false,
                central_vertical_padding: theme::SPACE_LG as i8,
                status_nav: Some(StatusNavSpec {
                    icon: "settings",
                    label: TextKey::ShellSettings,
                }),
            },
            Self::About => TabChromeSpec {
                has_sidebar: false,
                has_palette: false,
                has_footer: false,
                central_vertical_padding: theme::SPACE_LG as i8,
                status_nav: Some(StatusNavSpec {
                    icon: "info-circle",
                    label: TextKey::ShellAbout,
                }),
            },
        }
    }
}

impl App {
    /// Switches to `tab`, running any tab-entry initialization or editor focus restoration.
    pub(super) fn activate_tab(&mut self, tab: AppTab) {
        match tab {
            AppTab::Editor => self.return_to_editor(),
            AppTab::Tikz => self.activate_tikz_tab(),
            AppTab::Batch | AppTab::Settings | AppTab::About => {
                self.navigation.tab = tab;
            }
        }
    }

    /// Renders the footer controls belonging to the currently active tab.
    pub(super) fn draw_active_tab_footer(&mut self, ui: &mut egui::Ui) {
        match self.navigation.tab {
            AppTab::Editor => self.draw_editor_footer(ui),
            AppTab::Batch => self.draw_batch_footer(ui),
            AppTab::Tikz => self.draw_tikz_footer(ui),
            AppTab::Settings | AppTab::About => {}
        }
    }

    /// Renders the central workspace content belonging to the currently active tab.
    pub(super) fn draw_active_tab_content(&mut self, ui: &mut egui::Ui) {
        match self.navigation.tab {
            AppTab::Editor => {
                ui.add_enabled_ui(!self.office.is_tikz, |ui| self.draw_editor(ui));
            }
            AppTab::Batch => self.draw_batch_tab(ui),
            AppTab::Tikz => self.draw_tikz_tab(ui),
            AppTab::Settings => self.draw_settings_tab(ui),
            AppTab::About => self.draw_about_tab(ui),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::zone_nav::{zones_for_tab, ZoneKind};
    use std::collections::HashSet;

    const ALL_TABS: &[AppTab] = &[
        AppTab::Editor,
        AppTab::Batch,
        AppTab::Tikz,
        AppTab::Settings,
        AppTab::About,
    ];

    fn variant_index(tab: AppTab) -> usize {
        match tab {
            AppTab::Editor => 0,
            AppTab::Batch => 1,
            AppTab::Tikz => 2,
            AppTab::Settings => 3,
            AppTab::About => 4,
        }
    }

    #[test]
    fn every_app_tab_has_consistent_chrome_and_zone_specs() {
        assert_eq!(ALL_TABS.len(), 5);
        for (idx, &tab) in ALL_TABS.iter().enumerate() {
            assert_eq!(variant_index(tab), idx);
            let chrome = tab.chrome();
            let zones = zones_for_tab(tab);

            assert!(
                !zones.is_empty(),
                "tab {tab:?} must declare at least one zone"
            );
            assert_eq!(
                zones.last().map(|spec| spec.kind),
                Some(ZoneKind::StatusBar),
                "tab {tab:?} must end with StatusBar"
            );

            let unique_kinds: HashSet<ZoneKind> = zones.iter().map(|spec| spec.kind).collect();
            assert_eq!(
                unique_kinds.len(),
                zones.len(),
                "tab {tab:?} has duplicate zones"
            );

            let declares_footer = zones.iter().any(|spec| spec.kind == ZoneKind::Footer);
            assert_eq!(
                chrome.has_footer, declares_footer,
                "tab {tab:?} has_footer must match Footer presence in zones_for_tab"
            );

            for spec in zones {
                let expected_locked =
                    matches!(spec.kind, ZoneKind::EquationCanvas | ZoneKind::LatexSource);
                assert_eq!(
                    spec.focus_locked, expected_locked,
                    "tab {tab:?} zone {:?} focus_locked mismatch",
                    spec.kind
                );
            }

            if tab == AppTab::Editor {
                assert!(chrome.has_sidebar && chrome.has_palette);
                assert!(chrome.status_nav.is_none());
            } else {
                assert!(!chrome.has_sidebar && !chrome.has_palette);
                assert!(chrome.status_nav.is_some());
                assert!(
                    SECONDARY_TABS.contains(&tab),
                    "non-editor tab {tab:?} must appear in SECONDARY_TABS"
                );
            }
        }

        for &tab in SECONDARY_TABS {
            assert_ne!(tab, AppTab::Editor);
            assert!(tab.chrome().status_nav.is_some());
        }
    }
}
