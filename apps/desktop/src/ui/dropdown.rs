//! Single-action dropdowns, upward-safe popup keyboard navigation, and the shared Save caret.

use super::{
    icons::{IconCache, UI_ICON_SIZE},
    svg::SvgImage,
};
use crate::perf::wheel;
use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, class::HasClasses as _, RectAlign};

/// Selects the filled Tabler asset for the direction of the list.
pub(crate) fn caret(above: bool) -> &'static str {
    if above {
        "caret-up"
    } else {
        "caret-down"
    }
}

/// Draws a full-width option with Save's geometry and themed selection feedback.
pub(crate) fn option(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    selected: bool,
    label: &str,
) -> egui::Response {
    let response = super::controls::with_selectable_style(ui, tokens, selected, |ui| {
        ui.spacing_mut().button_padding = egui::vec2(theme::SPACE_MD, 3.0);
        ui.spacing_mut().interact_size.y = theme::COMPACT_BUTTON_HEIGHT;
        let mut button = egui::Button::selectable(selected, label)
            .corner_radius(theme::COMPACT_CORNER_RADIUS)
            .min_size(egui::vec2(
                ui.available_width(),
                theme::COMPACT_BUTTON_HEIGHT,
            ));
        // Keep the accessible selection while letting the theme control hover colors.
        button.set_class(egui::Button::CLASS_SELECTED, false);
        ui.add(button)
    });
    record_active_popup_option(ui.ctx(), response.id, selected);
    if (response.gained_focus() || take_popup_scroll_target(ui.ctx(), response.id))
        && super::focus::is_keyboard_focus_visible(ui.ctx())
    {
        response.scroll_to_me(None);
    }
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::COMPACT_CORNER_RADIUS,
        tokens,
        false,
    );
    response
}

/// Commits a selection and closes its popup for keyboard and pointer activation.
pub(crate) fn select_value<Value: PartialEq>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    current: &mut Value,
    value: Value,
    label: &str,
) -> egui::Response {
    let response = option(ui, tokens, *current == value, label);
    if response.clicked() {
        *current = value;
        ui.close();
    }
    response
}

/// Collects rendered [`option`] IDs and selection flags in top-to-bottom order for `popup_id`.
pub(crate) fn collect_menu_popup_options<R>(
    ui: &mut egui::Ui,
    popup_id: egui::Id,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    ctx.data_mut(|data| {
        data.insert_temp(
            active_popup_options_id(),
            Some(Vec::<(egui::Id, bool)>::new()),
        );
    });
    let result = add_contents(ui);
    let collected = ctx
        .data_mut(|data| {
            data.remove_temp::<Option<Vec<(egui::Id, bool)>>>(active_popup_options_id())
        })
        .flatten()
        .unwrap_or_default();
    ctx.data_mut(|data| data.insert_temp(popup_options_id(popup_id), collected));
    result
}

/// Handles upward-safe `ArrowUp`/`ArrowDown` wraparound stepping and traps `Tab`/`Shift+Tab`
/// inside an already-open popup menu using the previous frame's collected option IDs.
///
/// Returns `true` when `ArrowUp` or `ArrowDown` was consumed.
pub(crate) fn route_menu_popup_keys(ctx: &egui::Context, popup_id: egui::Id) -> bool {
    let tab_pressed = ctx.input_mut(|input| {
        input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
            || input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
    });
    if tab_pressed {
        ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
    }

    let step = ctx.input_mut(|input| {
        let down = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
        let up = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
        i32::from(down) - i32::from(up)
    });
    if step == 0 {
        return false;
    }

    super::focus::set_keyboard_focus_visible(ctx, true);
    ctx.request_repaint();

    let options = ctx
        .data(|data| data.get_temp::<Vec<(egui::Id, bool)>>(popup_options_id(popup_id)))
        .unwrap_or_default();
    if options.is_empty() {
        ctx.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
        return true;
    }

    let current = ctx.memory(|mem| mem.focused());
    let current_index = current.and_then(|focused| {
        options
            .iter()
            .position(|(option_id, _)| *option_id == focused)
    });
    let next_index = match current_index {
        Some(index) => (index as isize + step as isize).rem_euclid(options.len() as isize) as usize,
        None if step > 0 => 0,
        None => options.len() - 1,
    };
    let target_id = options[next_index].0;
    ctx.memory_mut(|mem| {
        mem.move_focus(egui::FocusDirection::None);
        mem.request_focus(target_id);
    });
    true
}

/// Focuses the currently selected option (or the first option) for a newly keyboard-opened popup.
pub(crate) fn focus_initial_menu_option(ctx: &egui::Context, popup_id: egui::Id) {
    let options = ctx
        .data(|data| data.get_temp::<Vec<(egui::Id, bool)>>(popup_options_id(popup_id)))
        .unwrap_or_default();
    let target = options
        .iter()
        .find(|(_, selected)| *selected)
        .or_else(|| options.first())
        .map(|(option_id, _)| *option_id);
    if let Some(target_id) = target {
        ctx.memory_mut(|mem| {
            mem.move_focus(egui::FocusDirection::None);
            mem.request_focus(target_id);
        });
        ctx.data_mut(|data| data.insert_temp(popup_scroll_target_id(), target_id));
        super::focus::set_keyboard_focus_visible(ctx, true);
        ctx.request_repaint();
    }
}

/// Records keyboard vs pointer activation when opening a standalone menu popup from `trigger`.
pub(crate) fn begin_menu_popup_open(
    ctx: &egui::Context,
    popup_id: egui::Id,
    trigger: &egui::Response,
) {
    let opened_by_keyboard =
        !trigger.clicked_by(egui::PointerButton::Primary) && !pointer_interacted(ctx);
    if opened_by_keyboard {
        consume_activation_keys(ctx);
    }
    let meta = MenuPopupMeta {
        was_open: false,
        opened_by_keyboard,
        trigger_id: Some(trigger.id),
    };
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
}

/// Routes keyboard navigation before rendering an already-open standalone menu popup.
pub(crate) fn prepare_open_menu_popup(
    ctx: &egui::Context,
    popup_id: egui::Id,
    trigger_id: egui::Id,
) {
    let mut meta = ctx
        .data(|data| data.get_temp::<MenuPopupMeta>(popup_meta_id(popup_id)))
        .unwrap_or_default();
    meta.trigger_id = Some(trigger_id);
    if meta.was_open && route_menu_popup_keys(ctx, popup_id) {
        meta.opened_by_keyboard = true;
    }
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
}

/// Finalizes the opening frame of a standalone menu popup and focuses its initial option on keyboard open.
pub(crate) fn finish_open_menu_popup(
    ctx: &egui::Context,
    popup_id: egui::Id,
    trigger_id: egui::Id,
) {
    let mut meta = ctx
        .data(|data| data.get_temp::<MenuPopupMeta>(popup_meta_id(popup_id)))
        .unwrap_or_default();
    meta.trigger_id = Some(trigger_id);
    if !meta.was_open {
        if meta.opened_by_keyboard || !pointer_interacted(ctx) {
            meta.opened_by_keyboard = true;
            consume_activation_keys(ctx);
            focus_initial_menu_option(ctx, popup_id);
        }
        meta.was_open = true;
    }
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
}

/// Keeps the closed standalone menu trigger ID up to date while resetting open flags.
pub(crate) fn sync_closed_menu_popup(
    ctx: &egui::Context,
    popup_id: egui::Id,
    trigger_id: egui::Id,
) {
    let meta = MenuPopupMeta {
        was_open: false,
        opened_by_keyboard: false,
        trigger_id: Some(trigger_id),
    };
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
}

/// Clears open flags for `popup_id` and returns the saved trigger ID when the popup was keyboard-driven.
pub(crate) fn take_keyboard_menu_trigger(
    ctx: &egui::Context,
    popup_id: egui::Id,
) -> Option<egui::Id> {
    let mut meta = ctx
        .data(|data| data.get_temp::<MenuPopupMeta>(popup_meta_id(popup_id)))
        .unwrap_or_default();
    let keyboard_trigger = meta.opened_by_keyboard.then_some(meta.trigger_id).flatten();
    meta.was_open = false;
    meta.opened_by_keyboard = false;
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
    keyboard_trigger
}

/// Clears open state for `popup_id` without restoring keyboard focus.
pub(crate) fn clear_menu_popup_state(ctx: &egui::Context, popup_id: egui::Id) {
    let mut meta = ctx
        .data(|data| data.get_temp::<MenuPopupMeta>(popup_meta_id(popup_id)))
        .unwrap_or_default();
    meta.was_open = false;
    meta.opened_by_keyboard = false;
    ctx.data_mut(|data| data.insert_temp(popup_meta_id(popup_id), meta));
}

/// Consumes `Enter` and `Space` when closing a keyboard-driven menu option.
pub(crate) fn consume_activation_keys(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        let _ = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        let _ = input.consume_key(egui::Modifiers::NONE, egui::Key::Space);
    });
}

/// A fixed-width selector that keeps popup state in egui.
pub(crate) struct Selector<'ui> {
    ui: &'ui egui::Ui,
    down: SvgImage,
    up: SvgImage,
    response: egui::Response,
    tokens: ThemeTokens,
}

impl<'ui> Selector<'ui> {
    /// Paints one full-width trigger with a reserved caret slot.
    pub(crate) fn new(
        ui: &'ui mut egui::Ui,
        icons: &mut IconCache,
        tokens: ThemeTokens,
        id: &str,
        width: f32,
        label: &str,
    ) -> Self {
        let height = theme::BUTTON_HEIGHT;
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let response = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::new(egui::Role::ComboBox);
            info.enabled = response.enabled();
            info.current_text_value = Some(label.to_owned());
            info
        });
        let popup_id = egui::Popup::default_response_id(&response);
        if !response.enabled() && egui::Popup::is_id_open(ui.ctx(), popup_id) {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let visuals = if open {
            &ui.visuals().widgets.open
        } else {
            ui.style().interact(&response)
        };
        let color = visuals.text_color();
        ui.painter().rect(
            rect,
            theme::CONTROL_CORNER_RADIUS,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let padding = ui.spacing().button_padding.x;
        let galley = egui::WidgetText::from(label).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width - padding - height,
            egui::TextStyle::Button,
        );
        let origin = egui::pos2(
            rect.left() + padding,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(origin, galley, color);
        Self {
            ui,
            down: icons.image(ui.ctx(), caret(false), UI_ICON_SIZE, color),
            up: icons.image(ui.ctx(), caret(true), UI_ICON_SIZE, color),
            response,
            tokens,
        }
    }

    /// Shows a scrollable option list with native menu navigation and dismissal.
    pub(crate) fn show(
        self,
        align: RectAlign,
        options: impl FnOnce(&mut egui::Ui),
    ) -> egui::Response {
        let response = self.response;
        // Keep long lists vertical even when neither side fits the full menu.
        let screen = response.ctx.content_rect();
        let available = (response.rect.top() - screen.top())
            .max(screen.bottom() - response.rect.bottom())
            - theme::SPACE_SM;
        let popup_id = egui::Popup::default_response_id(&response);
        let was_open = egui::Popup::is_id_open(&response.ctx, popup_id);
        let delta = response.ctx.input(|input| input.smooth_scroll_delta().y);
        let popup = egui::Popup::menu(&response)
            .align(align)
            .align_alternatives(&align.symmetries())
            .gap(theme::SPACE_SM)
            .width(response.rect.width())
            .style(self.tokens.combo_popup_style())
            .show(|ui| {
                ui.set_min_width(ui.available_width());
                if was_open {
                    route_menu_popup_keys(ui.ctx(), popup_id);
                }
                let margins = egui::Frame::popup(ui.style()).total_margin().sum().y;
                let height = (available - margins)
                    .floor()
                    .max(theme::COMPACT_BUTTON_HEIGHT);
                let output = egui::ScrollArea::vertical()
                    .max_height(ui.spacing().combo_height.min(height))
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        collect_menu_popup_options(ui, popup_id, options);
                    });
                wheel::stop_blocked_wheel(ui, &output);
                crate::perf::diagnostics::scroll_sample("dropdown-view", || {
                    let rect = output.inner_rect;
                    serde_json::json!({
                        "rect": [rect.left(), rect.top(), rect.right(), rect.bottom()],
                        "offset": output.state.clamped_offset().y,
                        "max": (output.content_size.y - rect.height()).max(0.0)
                    })
                });
                ui.rect_contains_pointer(output.inner_rect)
            });
        let is_open_now = egui::Popup::is_id_open(&response.ctx, popup_id);
        let pointer_interacted = pointer_interacted(&response.ctx);
        if !was_open && is_open_now && !pointer_interacted {
            consume_activation_keys(&response.ctx);
            focus_initial_menu_option(&response.ctx, popup_id);
        } else if was_open && !is_open_now {
            let escape_consumed = response
                .ctx
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if escape_consumed || !pointer_interacted {
                consume_activation_keys(&response.ctx);
                super::focus::set_keyboard_focus_visible(&response.ctx, true);
                response.request_focus();
                response.ctx.request_repaint();
            }
        }
        wheel::track_popup_scroll(&response.ctx, popup_id, popup.as_ref(), delta);
        // The popup can flip sides when its preferred edge runs out of space.
        let above = is_open_now
            && popup
                .as_ref()
                .is_some_and(|list| list.response.rect.center().y < response.rect.center().y);
        let indicator = if above { self.up } else { self.down };
        let height = theme::BUTTON_HEIGHT;
        indicator.paint_at(
            self.ui,
            egui::Rect::from_center_size(
                response.rect.right_center() - egui::vec2(height * 0.5, 0.0),
                egui::Vec2::splat(height),
            ),
        );
        if is_open_now {
            response
                .ctx
                .accesskit_node_builder(popup_id, |node| node.set_role(egui::Role::ListBox));
        }
        super::focus::paint_response_focus_ring(
            self.ui,
            &response,
            theme::CONTROL_CORNER_RADIUS,
            self.tokens,
            false,
        );
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

#[derive(Clone, Copy, Default)]
struct MenuPopupMeta {
    was_open: bool,
    opened_by_keyboard: bool,
    trigger_id: Option<egui::Id>,
}

fn active_popup_options_id() -> egui::Id {
    egui::Id::unique("eqntide-active-popup-options")
}

fn popup_options_id(popup_id: egui::Id) -> egui::Id {
    popup_id.with("eqntide-popup-options")
}

fn popup_meta_id(popup_id: egui::Id) -> egui::Id {
    popup_id.with("eqntide-menu-popup-meta")
}

fn popup_scroll_target_id() -> egui::Id {
    egui::Id::unique("eqntide-popup-scroll-target")
}

fn record_active_popup_option(ctx: &egui::Context, id: egui::Id, selected: bool) {
    ctx.data_mut(|data| {
        if let Some(entries) =
            data.get_temp_mut_or_default::<Option<Vec<(egui::Id, bool)>>>(active_popup_options_id())
        {
            entries.push((id, selected));
        }
    });
}

fn take_popup_scroll_target(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data_mut(|data| {
        if data.get_temp::<egui::Id>(popup_scroll_target_id()) == Some(id) {
            data.remove::<egui::Id>(popup_scroll_target_id());
            true
        } else {
            false
        }
    })
}

fn pointer_interacted(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input.pointer.any_click()
            || input.pointer.any_pressed()
            || input.pointer.any_released()
            || input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerButton { .. }))
    })
}
