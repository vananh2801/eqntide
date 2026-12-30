//! Two-layer workspace keyboard zone navigation across all five desktop tabs.
//!
//! # Input & Frame Lifecycle
//!
//! ```text
//!  App::draw_shell()
//!    ├── begin_zone_frame() ──► reset frame ZoneRegistry & sync tab state
//!    ├── handle_zone_nav_input() (suppressed by modals / popups / shortcut capture)
//!    │     ├── Alt-tap ──► toggle numbered zone overlay (red active highlight)
//!    │     ├── Overlay open ──► 1..=9 jump / Tab+Enter confirm / Esc|Alt|click cancel
//!    │     ├── Ctrl+Tab / Ctrl+Shift+Tab ──► instant zone switch
//!    │     └── Tab / Shift+Tab ──► zone-scoped cycle (editor surfaces retain focus)
//!    ├── draw_status_bar / sidebar / palette / footer / active tab ──► register_*()
//!    └── finish_zone_frame() + draw_zone_nav_overlay()
//! ```

mod input;
mod overlay;
mod spec;
mod state;

use crate::{
    app::{App, AppTab},
    settings::StartupFocus,
    ui,
};
use eframe::egui::{self, Rect};
use input::OverlayAction;
#[cfg(test)]
pub(in crate::app) use spec::zones_for_tab;
pub(in crate::app) use spec::ZoneKind;
pub(in crate::app) use state::{VirtualListEdge, ZoneNavState};

impl App {
    /// Prepares the per-frame zone collector and syncs focus-ring visibility tokens.
    pub(in crate::app) fn begin_zone_frame(&mut self, ctx: &egui::Context, ui: &egui::Ui) {
        self.navigation.zone_nav.sync_tab(self.navigation.tab);
        self.navigation.zone_nav.registry.clear();
        if input::has_pointer_press(ctx) {
            self.navigation.zone_nav.keyboard_focus_visible = false;
        }
        let tokens = self.theme_tokens(ui);
        ui::focus::set_frame_tokens(ctx, tokens);
        ui::focus::set_keyboard_focus_visible(ctx, self.navigation.zone_nav.keyboard_focus_visible);
    }

    /// Returns whether a higher-priority modal, shortcut recorder, or popup owns keyboard input.
    pub(in crate::app) fn is_zone_nav_blocked(&self, ctx: &egui::Context) -> bool {
        self.has_blocking_modal()
            || self.has_pin_removal_confirmation()
            || self.shortcut_ui.shortcut_capture.is_some()
            || egui::Popup::is_any_open(ctx)
            || (self.navigation.tab == AppTab::Editor
                && (self.is_pin_picker_open()
                    || self.canvas_input.command_input.is_some()
                    || self.source.source_completion.open
                    || self.office.save_format_menu_open))
            || (self.navigation.tab == AppTab::Tikz && self.tikz.save_menu_open)
            || ui::focus::is_numeric_manual_edit_active(ctx)
    }

    /// Processes standalone `Alt`-tap, overlay keys, `Ctrl+Tab`/`Ctrl+Shift+Tab`, and zone-scoped `Tab`.
    pub(in crate::app) fn handle_zone_nav_input(&mut self, ctx: &egui::Context) {
        let blocked = self.is_zone_nav_blocked(ctx);
        let events = ctx.input(|input| input.events.clone());
        let alt_toggled = self.navigation.zone_nav.alt_detector.process_frame_events(
            ctx.cumulative_frame_nr(),
            &events,
            blocked,
        );

        if blocked || self.navigation.zone_nav.snapshot.tab != self.navigation.tab {
            self.navigation.zone_nav.overlay_open = false;
            self.navigation.zone_nav.overlay_previous_focus = None;
            return;
        }

        if alt_toggled {
            if self.navigation.zone_nav.overlay_open {
                self.cancel_zone_overlay(ctx);
            } else {
                self.open_zone_overlay(ctx);
            }
            self.navigation.keyboard_handled = true;
            return;
        }

        if self.navigation.zone_nav.overlay_open {
            if input::has_pointer_press(ctx) {
                self.navigation.zone_nav.overlay_open = false;
                self.navigation.zone_nav.overlay_previous_focus = None;
                return;
            }
            self.navigation.keyboard_handled = true;
            ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
            let zone_count = self.navigation.zone_nav.snapshot.zones.len();
            match input::consume_overlay_key(ctx, zone_count) {
                OverlayAction::None => {}
                OverlayAction::Cancel => self.cancel_zone_overlay(ctx),
                OverlayAction::StepHighlight(forward) if zone_count > 0 => {
                    let current = self
                        .navigation
                        .zone_nav
                        .overlay_selected_index
                        .min(zone_count - 1);
                    self.navigation.zone_nav.overlay_selected_index = if forward {
                        (current + 1) % zone_count
                    } else {
                        (current + zone_count - 1) % zone_count
                    };
                }
                OverlayAction::StepHighlight(_) => {}
                OverlayAction::Confirm => {
                    let target_kind = self
                        .navigation
                        .zone_nav
                        .snapshot
                        .zones
                        .get(self.navigation.zone_nav.overlay_selected_index)
                        .map(|entry| entry.kind);
                    self.navigation.zone_nav.overlay_open = false;
                    self.navigation.zone_nav.overlay_previous_focus = None;
                    if let Some(kind) = target_kind {
                        self.jump_to_zone(ctx, kind);
                    }
                }
                OverlayAction::Jump(idx) => {
                    let target_kind = self
                        .navigation
                        .zone_nav
                        .snapshot
                        .zones
                        .get(idx)
                        .map(|entry| entry.kind);
                    self.navigation.zone_nav.overlay_open = false;
                    self.navigation.zone_nav.overlay_previous_focus = None;
                    if let Some(kind) = target_kind {
                        self.jump_to_zone(ctx, kind);
                    }
                }
            }
            return;
        }

        if let Some(forward) = input::consume_ctrl_tab(ctx) {
            self.navigation.keyboard_handled = true;
            ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
            let focused = ctx.memory(|mem| mem.focused());
            if let Some(current_idx) = self
                .navigation
                .zone_nav
                .snapshot
                .active_zone_index(focused, self.fallback_active_zone())
            {
                if let Some(next_kind) = self
                    .navigation
                    .zone_nav
                    .snapshot
                    .adjacent_zone(current_idx, forward)
                    .map(|entry| entry.kind)
                {
                    self.jump_to_zone(ctx, next_kind);
                }
            }
            return;
        }

        if self.handle_editor_chrome_escape(ctx) {
            return;
        }

        self.handle_zone_scoped_tab(ctx);
        // Restrict arrow-key spatial focus jumps to zones that handle arrows explicitly (Sidebar & Palette).
        let has_arrow_press = events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none()
            )
        });
        if has_arrow_press {
            ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
        }
    }

    /// Finalizes the current frame's collected zone layout into the next frame's snapshot.
    pub(in crate::app) fn finish_zone_frame(&mut self, ctx: &egui::Context) {
        let snapshot = self
            .navigation
            .zone_nav
            .registry
            .finish(self.navigation.tab);
        let focused = ctx.memory(|mem| mem.focused());
        if let Some(kind) = snapshot.zone_for_focus(focused) {
            self.navigation.zone_nav.active_zone = Some(kind);
        }
        self.navigation.zone_nav.snapshot = snapshot;
        if ui::focus::is_keyboard_focus_visible(ctx) {
            self.navigation.zone_nav.keyboard_focus_visible = true;
        }
        ui::focus::set_keyboard_focus_visible(ctx, self.navigation.zone_nav.keyboard_focus_visible);
    }

    /// Renders the foreground numbered zone overlay when open.
    pub(in crate::app) fn draw_zone_nav_overlay(&mut self, ui: &egui::Ui) {
        if !self.navigation.zone_nav.overlay_open || self.is_zone_nav_blocked(ui.ctx()) {
            return;
        }
        let tokens = self.theme_tokens(ui);
        let selected_index = self.navigation.zone_nav.overlay_selected_index.min(
            self.navigation
                .zone_nav
                .snapshot
                .zones
                .len()
                .saturating_sub(1),
        );
        overlay::draw_overlay(
            ui.ctx(),
            &self.navigation.zone_nav.snapshot,
            selected_index,
            tokens,
        );
    }

    /// Registers or expands the bounding rectangle for `kind`.
    pub(in crate::app) fn register_zone_rect(&mut self, kind: ZoneKind, rect: Rect) {
        self.navigation.zone_nav.registry.register_rect(kind, rect);
    }

    /// Registers an interactive control ID inside `kind` when `enabled` is true.
    pub(in crate::app) fn register_zone_control(
        &mut self,
        kind: ZoneKind,
        id: egui::Id,
        enabled: bool,
    ) {
        self.navigation
            .zone_nav
            .registry
            .register_control(kind, id, enabled);
    }

    /// Registers `response` in `kind` if enabled and scrolls it into view when targeted by keyboard navigation.
    pub(in crate::app) fn register_zone_response(
        &mut self,
        kind: ZoneKind,
        response: &egui::Response,
    ) {
        self.register_zone_control_with_scroll(kind, response.id, response);
    }

    /// Registers numeric `control` in `kind` if enabled and scrolls it into view when targeted by keyboard navigation.
    pub(in crate::app) fn register_zone_numeric(
        &mut self,
        kind: ZoneKind,
        control: &ui::controls::NumericControlOutput,
    ) {
        self.register_zone_control_with_scroll(kind, control.focus_id, &control.response);
    }

    /// Draws the shared Back-to-Editor button and registers its rect and response in `zone`.
    pub(in crate::app) fn draw_tab_back_header(
        &mut self,
        ui: &mut egui::Ui,
        zone: ZoneKind,
    ) -> egui::Response {
        let response = self.draw_back_to_editor_button(ui);
        self.register_zone_rect(zone, response.rect);
        self.register_zone_response(zone, &response);
        response
    }

    /// Marks `id` as the preferred entry control for `kind`.
    pub(in crate::app) fn set_zone_default(&mut self, kind: ZoneKind, id: egui::Id) {
        self.navigation.zone_nav.registry.set_default(kind, id);
    }

    /// Registers virtualized `show_rows` edge metadata for off-screen `Tab`/`Shift+Tab` stepping.
    pub(in crate::app) fn register_zone_virtual_edge(
        &mut self,
        kind: ZoneKind,
        edge: VirtualListEdge,
    ) {
        self.navigation
            .zone_nav
            .registry
            .register_virtual_edge(kind, edge);
    }

    /// Consumes a pending virtual scroll request belonging to `zone`, if any.
    pub(in crate::app) fn take_zone_virtual_scroll(
        &mut self,
        zone: ZoneKind,
    ) -> Option<state::PendingVirtualScroll> {
        self.navigation.zone_nav.take_pending_virtual_scroll(zone)
    }

    fn register_zone_control_with_scroll(
        &mut self,
        kind: ZoneKind,
        id: egui::Id,
        response: &egui::Response,
    ) {
        self.navigation
            .zone_nav
            .registry
            .register_control(kind, id, response.enabled());
        if self.navigation.zone_nav.scroll_to_focus_id == Some(id) {
            self.navigation.zone_nav.scroll_to_focus_id = None;
            response.scroll_to_me(None);
        }
    }

    /// Marks keyboard focus rings visible (for zone-local arrow navigation).
    pub(in crate::app) fn mark_keyboard_focus_visible(&mut self, ctx: &egui::Context) {
        self.navigation.zone_nav.keyboard_focus_visible = true;
        ui::focus::set_keyboard_focus_visible(ctx, true);
    }

    /// Remembers the focused palette tile index for the active category.
    pub(in crate::app) fn record_palette_focus(&mut self, index: usize) {
        let category = self.persisted.category.clone();
        self.navigation
            .zone_nav
            .set_palette_last_index(&category, index);
    }

    fn open_zone_overlay(&mut self, ctx: &egui::Context) {
        if self.navigation.zone_nav.snapshot.zones.is_empty() {
            return;
        }
        let focused = ctx.memory(|mem| mem.focused());
        self.navigation.zone_nav.overlay_previous_focus = focused;
        self.navigation.zone_nav.overlay_selected_index = self
            .navigation
            .zone_nav
            .snapshot
            .active_zone_index(focused, self.fallback_active_zone())
            .unwrap_or(0);
        self.navigation.zone_nav.overlay_open = true;
    }

    fn cancel_zone_overlay(&mut self, ctx: &egui::Context) {
        self.navigation.zone_nav.overlay_open = false;
        let previous = self.navigation.zone_nav.overlay_previous_focus.take();
        ctx.memory_mut(|mem| {
            mem.move_focus(egui::FocusDirection::None);
            if let Some(prev_id) = previous {
                mem.request_focus(prev_id);
            }
        });
    }

    fn jump_to_zone(&mut self, ctx: &egui::Context, kind: ZoneKind) {
        self.navigation.zone_nav.active_zone = Some(kind);
        self.mark_keyboard_focus_visible(ctx);
        ctx.request_repaint();
        ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));

        match kind {
            ZoneKind::EquationCanvas => {
                self.navigation.active_editor_focus = StartupFocus::Canvas;
                self.navigation.pending_focus_restore = None;
                let id = Self::editor_focus_id(StartupFocus::Canvas);
                ctx.memory_mut(|mem| mem.request_focus(id));
                return;
            }
            ZoneKind::LatexSource => {
                self.dismiss_command_input();
                self.navigation.active_editor_focus = StartupFocus::Latex;
                self.navigation.pending_focus_restore = None;
                let id = Self::editor_focus_id(StartupFocus::Latex);
                ctx.memory_mut(|mem| mem.request_focus(id));
                return;
            }
            ZoneKind::Palette => {
                let remembered = self
                    .navigation
                    .zone_nav
                    .palette_last_index(&self.persisted.category)
                    .unwrap_or(0);
                self.navigation.zone_nav.pending_palette_focus = Some(remembered);
                self.navigation.zone_nav.pending_palette_scroll = true;
                if let Some(target_id) = self
                    .navigation
                    .zone_nav
                    .snapshot
                    .zone(ZoneKind::Palette)
                    .and_then(|entry| {
                        entry
                            .control_ids
                            .get(remembered)
                            .copied()
                            .or_else(|| entry.preferred_focus_id())
                    })
                {
                    ctx.memory_mut(|mem| mem.request_focus(target_id));
                }
                return;
            }
            _ => {}
        }

        if let Some(target_id) = self
            .navigation
            .zone_nav
            .snapshot
            .zone(kind)
            .and_then(state::ZoneEntry::preferred_focus_id)
        {
            self.navigation.zone_nav.scroll_to_focus_id = Some(target_id);
            ctx.memory_mut(|mem| mem.request_focus(target_id));
        }
    }

    fn handle_editor_chrome_escape(&mut self, ctx: &egui::Context) -> bool {
        if self.navigation.tab != crate::app::AppTab::Editor {
            return false;
        }
        let focused = ctx.memory(|mem| mem.focused());
        let current_zone = self
            .navigation
            .zone_nav
            .snapshot
            .zone_for_focus(focused)
            .or(self.navigation.zone_nav.active_zone);
        if !current_zone.is_some_and(ZoneKind::is_editor_chrome) {
            return false;
        }
        if !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            return false;
        }
        let target_zone = match self.navigation.active_editor_focus {
            StartupFocus::Canvas => ZoneKind::EquationCanvas,
            StartupFocus::Latex => ZoneKind::LatexSource,
        };
        self.jump_to_zone(ctx, target_zone);
        self.navigation.keyboard_handled = true;
        true
    }

    fn handle_zone_scoped_tab(&mut self, ctx: &egui::Context) {
        if self.is_tikz_code_input_focused(ctx) {
            return;
        }
        let focused = ctx.memory(|mem| mem.focused());
        let resolved_zone = focused
            .and_then(|focused_id| {
                self.navigation
                    .zone_nav
                    .snapshot
                    .zone_for_focus(Some(focused_id))
            })
            .and_then(|kind| self.navigation.zone_nav.snapshot.index_of(kind));
        let (zone_idx, current_focus) = if let Some(idx) = resolved_zone {
            (idx, focused)
        } else {
            let has_tab_zones = self
                .navigation
                .zone_nav
                .snapshot
                .zones
                .iter()
                .any(|entry| entry.kind != ZoneKind::StatusBar);
            if !has_tab_zones {
                return;
            }
            let Some(idx) = self
                .navigation
                .zone_nav
                .snapshot
                .active_zone_index(None, self.fallback_active_zone())
            else {
                return;
            };
            (idx, None)
        };
        let Some(entry) = self
            .navigation
            .zone_nav
            .snapshot
            .zones
            .get(zone_idx)
            .cloned()
        else {
            return;
        };
        if entry.is_focus_locked() {
            return;
        }
        let Some(forward) = input::consume_zone_tab(ctx) else {
            return;
        };
        self.mark_keyboard_focus_visible(ctx);
        ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));

        if let Some(edge) = &entry.virtual_edge {
            if forward
                && edge.row_range.end < edge.total_rows
                && current_focus.is_some()
                && current_focus == edge.last_control
            {
                self.navigation.zone_nav.pending_virtual_scroll =
                    Some(state::PendingVirtualScroll {
                        zone: entry.kind,
                        row_index: edge.row_range.end,
                        focus_first: true,
                    });
                ctx.request_repaint();
                return;
            }
            if !forward
                && edge.row_range.start > 0
                && current_focus.is_some()
                && current_focus == edge.first_control
            {
                self.navigation.zone_nav.pending_virtual_scroll =
                    Some(state::PendingVirtualScroll {
                        zone: entry.kind,
                        row_index: edge.row_range.start - 1,
                        focus_first: false,
                    });
                ctx.request_repaint();
                return;
            }
        }

        if let Some(next_id) = entry.step_control(current_focus, forward) {
            self.navigation.zone_nav.scroll_to_focus_id = Some(next_id);
            if entry.kind == ZoneKind::Palette {
                if let Some(idx) = entry.control_ids.iter().position(|item| *item == next_id) {
                    self.record_palette_focus(idx);
                    self.navigation.zone_nav.pending_palette_focus = Some(idx);
                    self.navigation.zone_nav.pending_palette_scroll = true;
                }
            }
            ctx.memory_mut(|mem| mem.request_focus(next_id));
            ctx.request_repaint();
        }
    }

    fn fallback_active_zone(&self) -> Option<ZoneKind> {
        self.navigation.zone_nav.active_zone.or_else(|| {
            if self.navigation.tab == crate::app::AppTab::Editor {
                Some(match self.navigation.active_editor_focus {
                    StartupFocus::Canvas => ZoneKind::EquationCanvas,
                    StartupFocus::Latex => ZoneKind::LatexSource,
                })
            } else {
                None
            }
        })
    }
}
