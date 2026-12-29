//! Frame-collected zone metadata, tab definitions, and persistent zone navigation state.

use super::input::AltTapDetector;
use crate::app::AppTab;
use eframe::egui::{self, Rect};
use std::{collections::HashMap, ops::Range};

/// Logical workspace navigation zones across all five desktop tabs.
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
    /// TikZ source code pane.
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
    /// Returns whether `Tab` and `Shift+Tab` stay locked inside this zone as editor no-ops.
    pub(in crate::app) const fn is_focus_locked(self) -> bool {
        matches!(self, Self::EquationCanvas | Self::LatexSource)
    }

    /// Returns the canonical zone order for `tab` (`1..=N`, with conditional omissions applied later).
    pub(in crate::app) const fn ordered_for_tab(tab: AppTab) -> &'static [Self] {
        match tab {
            AppTab::Editor => &[
                Self::Sidebar,
                Self::Palette,
                Self::EquationCanvas,
                Self::LatexSource,
                Self::Footer,
                Self::StatusBar,
            ],
            AppTab::Tikz => &[
                Self::TikzCode,
                Self::TikzPreview,
                Self::Footer,
                Self::StatusBar,
            ],
            AppTab::Batch => &[
                Self::BatchToolbar,
                Self::BatchFileQueue,
                Self::Footer,
                Self::StatusBar,
            ],
            AppTab::Settings => &[Self::SettingsContent, Self::StatusBar],
            AppTab::About => &[Self::AboutContent, Self::StatusBar],
        }
    }
}

/// Visible virtualized `show_rows` window boundaries for off-screen `Tab`/`Shift+Tab` stepping.
#[derive(Clone, Debug)]
pub(in crate::app) struct VirtualListEdge {
    /// Currently rendered row range inside the virtual list.
    pub(in crate::app) row_range: Range<usize>,
    /// Total number of rows in the virtual list.
    pub(in crate::app) total_rows: usize,
    /// First enabled control in the first rendered row.
    pub(in crate::app) first_control: Option<egui::Id>,
    /// Last enabled control in the last rendered row.
    pub(in crate::app) last_control: Option<egui::Id>,
}

/// Pending virtual-list scroll request emitted when `Tab`/`Shift+Tab` crosses an off-screen boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) struct PendingVirtualScroll {
    /// Zone owning the virtualized list.
    pub(in crate::app) zone: ZoneKind,
    /// Target row index to scroll into view.
    pub(in crate::app) row_index: usize,
    /// True when stepping forward (focus first control); false when stepping backward (focus last).
    pub(in crate::app) focus_first: bool,
}

/// Frame snapshot entry for one numbered zone.
#[derive(Clone, Debug)]
pub(in crate::app) struct ZoneEntry {
    /// Zone kind.
    pub(in crate::app) kind: ZoneKind,
    /// 1-based badge number shown in the overlay.
    pub(in crate::app) number: usize,
    /// Bounding rectangle in logical window coordinates.
    pub(in crate::app) rect: Rect,
    /// Ordered enabled widget IDs inside this zone.
    pub(in crate::app) control_ids: Vec<egui::Id>,
    /// Preferred control ID when entering this zone.
    pub(in crate::app) default_id: Option<egui::Id>,
    /// Optional virtualized list edge metadata for `show_rows` containers.
    pub(in crate::app) virtual_edge: Option<VirtualListEdge>,
}

impl ZoneEntry {
    /// Returns the preferred entry control ID if enabled, or the first enabled control.
    pub(in crate::app) fn preferred_focus_id(&self) -> Option<egui::Id> {
        if let Some(default_id) = self.default_id {
            if self.kind.is_focus_locked() || self.control_ids.contains(&default_id) {
                return Some(default_id);
            }
        }
        self.control_ids.first().copied()
    }

    /// Returns whether `id` belongs to this zone.
    pub(in crate::app) fn contains_control(&self, id: egui::Id) -> bool {
        self.control_ids.contains(&id)
            || (self.kind.is_focus_locked() && self.default_id == Some(id))
    }

    /// Computes the next or previous enabled control ID within this zone, wrapping at boundaries.
    pub(in crate::app) fn step_control(
        &self,
        current: Option<egui::Id>,
        forward: bool,
    ) -> Option<egui::Id> {
        let len = self.control_ids.len();
        if len == 0 {
            return None;
        }
        if let Some(pos) =
            current.and_then(|active| self.control_ids.iter().position(|item| *item == active))
        {
            let next_pos = if forward {
                (pos + 1) % len
            } else {
                (pos + len - 1) % len
            };
            Some(self.control_ids[next_pos])
        } else if forward {
            self.preferred_focus_id()
                .or_else(|| self.control_ids.first().copied())
        } else {
            self.control_ids.last().copied()
        }
    }
}

/// Completed per-frame zone layout snapshot read by pre-layout input routing and overlay rendering.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct ZoneSnapshot {
    /// Tab that produced this snapshot.
    pub(in crate::app) tab: AppTab,
    /// Ordered numbered zones (`1..=N`).
    pub(in crate::app) zones: Vec<ZoneEntry>,
}

impl ZoneSnapshot {
    /// Looks up a zone entry by `kind`.
    pub(in crate::app) fn zone(&self, kind: ZoneKind) -> Option<&ZoneEntry> {
        self.zones.iter().find(|entry| entry.kind == kind)
    }

    /// Returns the 0-based index of `kind` in [`Self::zones`].
    pub(in crate::app) fn index_of(&self, kind: ZoneKind) -> Option<usize> {
        self.zones.iter().position(|entry| entry.kind == kind)
    }

    /// Finds the zone owning `focused`, if any.
    pub(in crate::app) fn zone_for_focus(&self, focused: Option<egui::Id>) -> Option<ZoneKind> {
        let focused_id = focused?;
        self.zones
            .iter()
            .find(|entry| entry.contains_control(focused_id))
            .map(|entry| entry.kind)
    }

    /// Resolves the active 0-based zone index from current focus, falling back to `fallback` or `0`.
    pub(in crate::app) fn active_zone_index(
        &self,
        focused: Option<egui::Id>,
        fallback: Option<ZoneKind>,
    ) -> Option<usize> {
        if self.zones.is_empty() {
            return None;
        }
        self.zone_for_focus(focused)
            .and_then(|kind| self.index_of(kind))
            .or_else(|| fallback.and_then(|kind| self.index_of(kind)))
            .or(Some(0))
    }

    /// Returns the adjacent zone after wrapping from `current_index`.
    pub(in crate::app) fn adjacent_zone(
        &self,
        current_index: usize,
        forward: bool,
    ) -> Option<&ZoneEntry> {
        let len = self.zones.len();
        if len == 0 {
            return None;
        }
        let clamped = current_index.min(len - 1);
        let next = if forward {
            (clamped + 1) % len
        } else {
            (clamped + len - 1) % len
        };
        Some(&self.zones[next])
    }
}

/// Mutable per-frame zone collector populated while drawing the shell and active tab.
#[derive(Default)]
pub(super) struct ZoneRegistry {
    rects: HashMap<ZoneKind, Rect>,
    controls: HashMap<ZoneKind, Vec<egui::Id>>,
    defaults: HashMap<ZoneKind, egui::Id>,
    virtual_edges: HashMap<ZoneKind, VirtualListEdge>,
}

impl ZoneRegistry {
    /// Clears all collected frame geometry and controls before starting a frame.
    pub(super) fn clear(&mut self) {
        self.rects.clear();
        self.controls.clear();
        self.defaults.clear();
        self.virtual_edges.clear();
    }

    /// Records or expands the bounding rectangle for `kind`.
    pub(super) fn register_rect(&mut self, kind: ZoneKind, rect: Rect) {
        if !rect.is_positive() {
            return;
        }
        self.rects
            .entry(kind)
            .and_modify(|existing| *existing = existing.union(rect))
            .or_insert(rect);
    }

    /// Appends `id` to `kind`'s ordered focus cycle when `enabled` is true.
    pub(super) fn register_control(&mut self, kind: ZoneKind, id: egui::Id, enabled: bool) {
        if !enabled {
            return;
        }
        let ids = self.controls.entry(kind).or_default();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    /// Marks `id` as the preferred entry control for `kind`.
    pub(super) fn set_default(&mut self, kind: ZoneKind, id: egui::Id) {
        self.defaults.insert(kind, id);
    }

    /// Records virtualized `show_rows` edge metadata for `kind`.
    pub(super) fn register_virtual_edge(&mut self, kind: ZoneKind, edge: VirtualListEdge) {
        self.virtual_edges.insert(kind, edge);
    }

    /// Finalizes the collected registrations into an ordered [`ZoneSnapshot`] for `tab`.
    pub(super) fn finish(&mut self, tab: AppTab) -> ZoneSnapshot {
        let mut zones = Vec::new();
        for &kind in ZoneKind::ordered_for_tab(tab) {
            let rect = self.rects.get(&kind).copied();
            let controls = self.controls.remove(&kind).unwrap_or_default();
            if kind == ZoneKind::BatchFileQueue && rect.is_none() {
                continue;
            }
            if rect.is_none() && controls.is_empty() {
                continue;
            }
            let number = zones.len() + 1;
            zones.push(ZoneEntry {
                kind,
                number,
                rect: rect.unwrap_or(Rect::NOTHING),
                control_ids: controls,
                default_id: self.defaults.remove(&kind),
                virtual_edge: self.virtual_edges.remove(&kind),
            });
        }
        self.clear();
        ZoneSnapshot { tab, zones }
    }
}

/// Persistent keyboard zone navigation state owned by `NavigationState`.
#[derive(Default)]
pub(in crate::app) struct ZoneNavState {
    /// Completed zone snapshot from the previous frame.
    pub(in crate::app) snapshot: ZoneSnapshot,
    /// Active frame collector populated during layout.
    pub(super) registry: ZoneRegistry,
    /// Standalone `Alt`-tap state machine.
    pub(super) alt_detector: AltTapDetector,
    /// Whether the numbered `Alt` zone overlay is currently visible.
    pub(in crate::app) overlay_open: bool,
    /// 0-based index into `snapshot.zones` highlighted in red while the overlay is open.
    pub(super) overlay_selected_index: usize,
    /// Widget that held focus before opening the overlay, restored on `Esc` or `Alt` cancel.
    pub(super) overlay_previous_focus: Option<egui::Id>,
    /// Most recently entered or active zone on the current tab.
    pub(in crate::app) active_zone: Option<ZoneKind>,
    /// Whether keyboard focus rings should be painted.
    pub(in crate::app) keyboard_focus_visible: bool,
    /// Focused control ID awaiting `scroll_to_me(None)` on the current layout pass.
    pub(in crate::app) scroll_to_focus_id: Option<egui::Id>,
    /// Pending virtualized list row jump for `show_rows` containers.
    pub(super) pending_virtual_scroll: Option<PendingVirtualScroll>,
    /// Last focused linear tile/tool index remembered per palette category.
    pub(super) palette_last_index: HashMap<String, usize>,
    /// One-shot target tile/tool index to focus inside `draw_palette`.
    pub(in crate::app) pending_palette_focus: Option<usize>,
    /// Whether `draw_palette` should auto-scroll horizontally to keep the focused tile visible.
    pub(in crate::app) pending_palette_scroll: bool,
    last_tab: Option<AppTab>,
}

impl ZoneNavState {
    /// Resets transient per-tab overlay and scroll state when switching tabs.
    pub(super) fn sync_tab(&mut self, tab: AppTab) {
        if self.last_tab != Some(tab) {
            self.last_tab = Some(tab);
            self.overlay_open = false;
            self.overlay_selected_index = 0;
            self.overlay_previous_focus = None;
            self.active_zone = None;
            self.scroll_to_focus_id = None;
            self.pending_virtual_scroll = None;
            self.pending_palette_focus = None;
            self.pending_palette_scroll = false;
        }
    }

    /// Consumes a pending virtual scroll request belonging to `zone`, if any.
    pub(in crate::app) fn take_pending_virtual_scroll(
        &mut self,
        zone: ZoneKind,
    ) -> Option<PendingVirtualScroll> {
        let pending = self.pending_virtual_scroll?;
        if pending.zone == zone {
            self.pending_virtual_scroll = None;
            Some(pending)
        } else {
            None
        }
    }

    /// Remembers the last focused palette tile index for `category`.
    pub(super) fn set_palette_last_index(&mut self, category: &str, index: usize) {
        if let Some(slot) = self.palette_last_index.get_mut(category) {
            *slot = index;
        } else {
            self.palette_last_index.insert(category.to_owned(), index);
        }
    }

    /// Returns the last remembered palette tile index for `category`, if any.
    pub(super) fn palette_last_index(&self, category: &str) -> Option<usize> {
        self.palette_last_index.get(category).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;

    fn sample_rect(offset: f32) -> Rect {
        Rect::from_min_size(Pos2::new(offset, 0.0), egui::Vec2::new(100.0, 40.0))
    }

    #[test]
    fn snapshot_orders_all_five_tabs_and_omits_empty_batch_queue() {
        let mut reg = ZoneRegistry::default();
        for &kind in ZoneKind::ordered_for_tab(AppTab::Editor) {
            reg.register_rect(kind, sample_rect(10.0));
        }
        let editor = reg.finish(AppTab::Editor);
        assert_eq!(editor.zones.len(), 6);
        assert_eq!(
            editor
                .zones
                .iter()
                .map(|entry| (entry.number, entry.kind))
                .collect::<Vec<_>>(),
            vec![
                (1, ZoneKind::Sidebar),
                (2, ZoneKind::Palette),
                (3, ZoneKind::EquationCanvas),
                (4, ZoneKind::LatexSource),
                (5, ZoneKind::Footer),
                (6, ZoneKind::StatusBar),
            ]
        );

        reg.register_rect(ZoneKind::BatchToolbar, sample_rect(10.0));
        reg.register_rect(ZoneKind::Footer, sample_rect(20.0));
        reg.register_rect(ZoneKind::StatusBar, sample_rect(30.0));
        let batch_empty = reg.finish(AppTab::Batch);
        assert_eq!(
            batch_empty
                .zones
                .iter()
                .map(|entry| (entry.number, entry.kind))
                .collect::<Vec<_>>(),
            vec![
                (1, ZoneKind::BatchToolbar),
                (2, ZoneKind::Footer),
                (3, ZoneKind::StatusBar),
            ]
        );

        reg.register_rect(ZoneKind::BatchToolbar, sample_rect(10.0));
        reg.register_rect(ZoneKind::BatchFileQueue, sample_rect(15.0));
        reg.register_rect(ZoneKind::Footer, sample_rect(20.0));
        reg.register_rect(ZoneKind::StatusBar, sample_rect(30.0));
        let batch_filled = reg.finish(AppTab::Batch);
        assert_eq!(
            batch_filled
                .zones
                .iter()
                .map(|entry| (entry.number, entry.kind))
                .collect::<Vec<_>>(),
            vec![
                (1, ZoneKind::BatchToolbar),
                (2, ZoneKind::BatchFileQueue),
                (3, ZoneKind::Footer),
                (4, ZoneKind::StatusBar),
            ]
        );
    }

    #[test]
    fn zone_entry_step_control_cycles_and_wraps_skipping_disabled() {
        let mut reg = ZoneRegistry::default();
        let first = egui::Id::unique("first");
        let disabled = egui::Id::unique("disabled");
        let second = egui::Id::unique("second");
        let third = egui::Id::unique("third");

        reg.register_rect(ZoneKind::Footer, sample_rect(0.0));
        reg.register_control(ZoneKind::Footer, first, true);
        reg.register_control(ZoneKind::Footer, disabled, false);
        reg.register_control(ZoneKind::Footer, second, true);
        reg.register_control(ZoneKind::Footer, third, true);
        let snapshot = reg.finish(AppTab::Editor);
        let footer = snapshot.zone(ZoneKind::Footer).expect("footer zone");

        assert_eq!(footer.control_ids, vec![first, second, third]);
        assert_eq!(footer.step_control(Some(first), true), Some(second));
        assert_eq!(footer.step_control(Some(third), true), Some(first));
        assert_eq!(footer.step_control(Some(first), false), Some(third));
        assert_eq!(footer.step_control(None, true), Some(first));
        assert_eq!(footer.step_control(None, false), Some(third));
    }
}
