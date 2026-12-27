//! Single-action dropdowns and the shared Save format indicator.

use super::{
    icons::{IconCache, UI_ICON_SIZE},
    svg::SvgImage,
};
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
    super::controls::with_selectable_style(ui, tokens, selected, |ui| {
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
    })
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
        let delta = response.ctx.input(|input| input.smooth_scroll_delta().y);
        let popup = egui::Popup::menu(&response)
            .align(align)
            .align_alternatives(&align.symmetries())
            .gap(theme::SPACE_SM)
            .width(response.rect.width())
            .style(self.tokens.combo_popup_style())
            .show(|ui| {
                ui.set_min_width(ui.available_width());
                let margins = egui::Frame::popup(ui.style()).total_margin().sum().y;
                let height = (available - margins)
                    .floor()
                    .max(theme::COMPACT_BUTTON_HEIGHT);
                let output = egui::ScrollArea::vertical()
                    .max_height(ui.spacing().combo_height.min(height))
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        options(ui);
                    });
                super::scroll::stop_blocked_wheel(ui, &output);
                crate::idle_diagnostics::scroll_sample("dropdown-view", || {
                    let rect = output.inner_rect;
                    serde_json::json!({
                        "rect": [rect.left(), rect.top(), rect.right(), rect.bottom()],
                        "offset": output.state.clamped_offset().y,
                        "max": (output.content_size.y - rect.height()).max(0.0)
                    })
                });
                ui.rect_contains_pointer(output.inner_rect)
            });
        if let Some(list) = &popup {
            super::scroll::record_menu_motion(&list.response, Some(popup_id), delta);
            if list.response.contains_pointer() {
                super::scroll::suppress_scroll_delta_y(&response.ctx);
                if !list.inner && delta != 0.0 {
                    super::scroll::mark_wheel_consumed(&response.ctx);
                }
            }
        } else if delta != 0.0 && super::scroll::closed_scrolling_menu(&response.ctx, popup_id) {
            super::scroll::suppress_scroll_delta_y(&response.ctx);
            super::scroll::mark_wheel_consumed(&response.ctx);
        }
        // The popup can flip sides when its preferred edge runs out of space.
        let above = popup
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
        if popup.is_some() {
            response
                .ctx
                .accesskit_node_builder(popup_id, |node| node.set_role(egui::Role::ListBox));
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
