//! Styled actions and navigation buttons.

use super::icons::{IconCache, UI_ICON_SIZE};
use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Stroke, Vec2};

const STATUS_NAV_BUTTON_SIZE: f32 = 28.0;

/// Renders a right-aligned primary action and caret as adjacent buttons.
pub(crate) fn primary_split_button(
    ui: &mut egui::Ui,
    icons: &mut IconCache,
    tokens: ThemeTokens,
    enabled: bool,
    label: &str,
    menu_label: &str,
    menu_open: bool,
) -> (egui::Response, egui::Response) {
    let enabled = enabled && ui.is_enabled();
    let foreground = if enabled {
        tokens.primary_fg
    } else {
        tokens.text_primary
    };
    let indicator = icons.image(
        ui.ctx(),
        super::dropdown::caret(menu_open),
        UI_ICON_SIZE,
        foreground,
    );
    let radius = theme::RADIUS_CONTROL;
    primary_button_with(ui, tokens, enabled, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let menu = ui
                .scope(|ui| {
                    ui.spacing_mut().button_padding.x = 0.0;
                    ui.add(
                        egui::Button::new(indicator)
                            .min_size(Vec2::splat(theme::BUTTON_HEIGHT))
                            .corner_radius(egui::CornerRadius {
                                ne: radius,
                                se: radius,
                                ..egui::CornerRadius::ZERO
                            }),
                    )
                })
                .inner;
            menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, menu_label));
            let primary = ui.add(
                egui::Button::new(label)
                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT))
                    .corner_radius(egui::CornerRadius {
                        nw: radius,
                        sw: radius,
                        ..egui::CornerRadius::ZERO
                    }),
            );
            let divider = if enabled {
                foreground.gamma_multiply(0.3)
            } else {
                tokens.border
            };
            ui.painter().vline(
                menu.rect.left(),
                menu.rect.y_range(),
                Stroke::new(1.0, divider),
            );
            super::focus::paint_response_focus_ring(
                ui,
                &primary,
                egui::CornerRadius {
                    nw: radius,
                    sw: radius,
                    ..egui::CornerRadius::ZERO
                },
                tokens,
                true,
            );
            super::focus::paint_response_focus_ring(
                ui,
                &menu,
                egui::CornerRadius {
                    ne: radius,
                    se: radius,
                    ..egui::CornerRadius::ZERO
                },
                tokens,
                true,
            );
            (primary, menu.on_hover_text(menu_label))
        })
        .inner
    })
}

/// Styles and enables a primary action widget using the supplied [`ThemeTokens`].
pub(crate) fn primary_button_with<R>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    enabled: bool,
    add_button: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        if enabled {
            widgets.inactive.bg_fill = tokens.primary_bg;
            widgets.inactive.weak_bg_fill = tokens.primary_bg;
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.primary_fg);

            widgets.hovered.bg_fill = tokens.primary_hover_bg;
            widgets.hovered.weak_bg_fill = tokens.primary_hover_bg;
            widgets.hovered.bg_stroke = Stroke::NONE;
            widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.primary_fg);

            let focus_border = if tokens.dark_mode {
                tokens.text_primary
            } else {
                tokens.primary_fg
            };
            widgets.active.bg_fill = tokens.primary_active_bg;
            widgets.active.weak_bg_fill = tokens.primary_active_bg;
            widgets.active.bg_stroke = Stroke::new(1.0, focus_border);
            widgets.active.fg_stroke = Stroke::new(1.0, tokens.primary_fg);
        } else {
            widgets.noninteractive.bg_fill = tokens.control_bg;
            widgets.noninteractive.weak_bg_fill = tokens.control_bg;
            widgets.noninteractive.bg_stroke = Stroke::NONE;
            widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
            widgets.inactive.bg_fill = tokens.control_bg;
            widgets.inactive.weak_bg_fill = tokens.control_bg;
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
        }
        ui.add_enabled_ui(enabled, add_button).inner
    })
    .inner
}

/// Renders a standard-height primary action button tinted with the active accent.
pub(crate) fn primary_button(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let response = primary_button_with(ui, tokens, enabled, |ui| {
        ui.add(egui::Button::new(label).min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)))
    });
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::CONTROL_CORNER_RADIUS,
        tokens,
        true,
    );
    response
}

/// Renders a standard-height primary action button with a theme-contrasted Tabler icon.
pub(crate) fn icon_primary_button(
    ui: &mut egui::Ui,
    icons: &mut IconCache,
    tokens: ThemeTokens,
    enabled: bool,
    icon: &'static str,
    label: &str,
) -> egui::Response {
    let tint = if enabled {
        tokens.primary_fg
    } else {
        tokens.text_primary
    };
    let image = icons.image(ui.ctx(), icon, UI_ICON_SIZE, tint);
    let response = primary_button_with(ui, tokens, enabled, |ui| {
        ui.add(egui::Button::new((image, label)).min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)))
    });
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::CONTROL_CORNER_RADIUS,
        tokens,
        true,
    );
    response
}

/// Renders a standard-height secondary button.
pub(crate) fn standard_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let response = ui.add(egui::Button::new(label).min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)));
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::CONTROL_CORNER_RADIUS,
        super::focus::resolve_tokens(ui),
        false,
    );
    response
}

/// Renders a standard-height secondary button with a theme-tinted Tabler icon.
pub(crate) fn icon_standard_button(
    ui: &mut egui::Ui,
    icons: &mut IconCache,
    tokens: ThemeTokens,
    icon: &'static str,
    label: &str,
) -> egui::Response {
    let tint = tokens.icon_tint(false, ui.is_enabled());
    let image = icons.image(ui.ctx(), icon, UI_ICON_SIZE, tint);
    let response =
        ui.add(egui::Button::new((image, label)).min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)));
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::CONTROL_CORNER_RADIUS,
        tokens,
        false,
    );
    response
}

/// Renders a compact-height (`24px`) secondary button for dense toolbars and tree rows.
pub(crate) fn compact_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(theme::SPACE_MD, 3.0);
            ui.add(
                egui::Button::new(label)
                    .corner_radius(theme::COMPACT_CORNER_RADIUS)
                    .min_size(Vec2::new(0.0, theme::COMPACT_BUTTON_HEIGHT)),
            )
        })
        .inner;
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::COMPACT_CORNER_RADIUS,
        super::focus::resolve_tokens(ui),
        false,
    );
    response
}

/// Renders the shared Back button used at the top of secondary views.
pub(crate) fn back_button(
    ui: &mut egui::Ui,
    icons: &mut IconCache,
    tokens: ThemeTokens,
    label: &str,
) -> egui::Response {
    let response = icon_standard_button(ui, icons, tokens, "chevron-left", label);
    ui.add_space((theme::SPACE_LG - ui.spacing().item_spacing.y).max(0.0));
    response
}

/// Selectable icon with an accessible label and matching tooltip.
pub(crate) fn navigation_icon_button(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    icons: &mut IconCache,
    icon: &'static str,
    label: &str,
    selected: bool,
) -> egui::Response {
    let tint = tokens.icon_tint(selected, ui.is_enabled());
    let image = icons.image(ui.ctx(), icon, UI_ICON_SIZE, tint);
    let response = super::controls::with_selectable_style(ui, tokens, selected, |ui| {
        ui.spacing_mut().button_padding = Vec2::splat(theme::SPACE_SM);
        ui.add(
            egui::Button::new(image)
                .selected(selected)
                .frame_when_inactive(selected)
                .min_size(Vec2::splat(STATUS_NAV_BUTTON_SIZE))
                .corner_radius(theme::CONTROL_CORNER_RADIUS),
        )
    });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    super::focus::paint_response_focus_ring(
        ui,
        &response,
        theme::CONTROL_CORNER_RADIUS,
        tokens,
        false,
    );
    response.on_hover_text(label)
}
