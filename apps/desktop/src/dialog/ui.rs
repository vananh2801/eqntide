//! Compact notice content, vector icons, and clipboard actions independent of the native window.

use super::resolve::{severity_key, ResolvedDialogNotice};
use crate::{
    i18n::{self, Language, TextKey},
    theme::{self, ThemeTokens},
    ui::{modal, scroll, widgets},
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, Vec2,
};
use eqntide_bridge::DialogLevel;

const OUTER_PADDING: i8 = modal::MODAL_INNER_MARGIN;
const FOOTER_PADDING_TOP: i8 = 12;
const FOOTER_PADDING_BOTTOM: i8 = 12;
const CONTENT_BOTTOM_PADDING: i8 = 14;
const BADGE_SIZE: f32 = 34.0;
const BUTTON_ICON_SIZE: f32 = 14.0;
const OK_BUTTON_MIN_WIDTH: f32 = 76.0;
const DETAIL_MIN_HEIGHT: f32 = 24.0;
const DETAIL_MAX_HEIGHT: f32 = 148.0;
const DETAIL_LINE_HEIGHT: f32 = 17.0;
const DETAIL_CHARS_PER_LINE: usize = 54;
const MIN_WINDOW_HEIGHT: f32 = 152.0;
const MAX_WINDOW_HEIGHT: f32 = 460.0;

/// Interaction state retained while the popup owns the clipboard.
#[derive(Default)]
pub(super) struct DialogUi {
    pub(super) copied: bool,
    pub(super) closed: bool,
    pub(super) desired_height: Option<f32>,
    #[cfg(test)]
    pub(super) last_detail_bottom: Option<f32>,
    #[cfg(test)]
    pub(super) last_footer_top: Option<f32>,
    focused: bool,
}

impl DialogUi {
    /// Draws one frame and records dismissal without destroying clipboard ownership.
    pub(super) fn draw(
        &mut self,
        root: &mut egui::Ui,
        notice: &ResolvedDialogNotice,
        language: Language,
        tokens: ThemeTokens,
    ) {
        let ctx = root.ctx().clone();
        let escape_pressed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let enter_pressed = ctx.input(|input| input.key_pressed(egui::Key::Enter));
        if escape_pressed {
            self.closed = true;
        }
        let text = |key| i18n::text(language, key);
        let mut copy_focused = false;

        // Dock actions cleanly at the bottom so padding stays balanced for every notice height.
        let footer_response = egui::Panel::bottom("dialog-footer")
            .frame(
                egui::Frame::new()
                    .fill(tokens.panel_bg)
                    .inner_margin(Margin {
                        left: OUTER_PADDING,
                        right: OUTER_PADDING,
                        top: FOOTER_PADDING_TOP,
                        bottom: FOOTER_PADDING_BOTTOM,
                    })
                    .stroke(Stroke::NONE),
            )
            .show_separator_line(false)
            .show(root, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_MD;
                    ui.spacing_mut().button_padding = modal::MODAL_BUTTON_PADDING;

                    let okay = widgets::primary_button_with(ui, tokens, true, |ui| {
                        ui.add(
                            egui::Button::new(text(TextKey::AddinDialogOk))
                                .min_size(Vec2::new(OK_BUTTON_MIN_WIDTH, theme::BUTTON_HEIGHT)),
                        )
                    });
                    if !self.focused {
                        okay.request_focus();
                        self.focused = true;
                    }
                    if okay.clicked() {
                        self.closed = true;
                    }

                    if let Some(detail) = &notice.detail {
                        let copy_response = draw_copy_button(ui, tokens, language, self.copied);
                        copy_focused = copy_response.has_focus();
                        if copy_response.clicked() {
                            ctx.copy_text(detail.clone());
                            self.copied = true;
                        }
                    }
                });
            });
        let footer_rect = footer_response.response.rect;

        let mut content_end_y = 0.0_f32;
        let mut detail_shortfall = 0.0_f32;
        #[cfg(test)]
        {
            self.last_footer_top = Some(footer_rect.top());
            self.last_detail_bottom = None;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(tokens.app_bg).inner_margin(Margin {
                left: OUTER_PADDING,
                right: OUTER_PADDING,
                top: OUTER_PADDING,
                bottom: CONTENT_BOTTOM_PADDING,
            }))
            .show(root, |ui| {
                content_end_y = draw_header(ui, notice, language, tokens).bottom();

                if let Some(stats) = &notice.stats {
                    ui.add_space(theme::SPACE_LG);
                    content_end_y = draw_stats_card(ui, stats, language, tokens).bottom();
                }

                if let Some(detail) = &notice.detail {
                    ui.add_space(theme::SPACE_MD + 2.0);
                    let (detail_rect, shortfall) = draw_detail_block(ui, detail, language, tokens);
                    content_end_y = detail_rect.bottom();
                    detail_shortfall = shortfall;
                    #[cfg(test)]
                    {
                        self.last_detail_bottom = Some(detail_rect.bottom());
                    }
                }
            });

        // `content_end_y` is in window coordinates (already includes top padding).
        let measured_height = content_end_y
            + detail_shortfall
            + f32::from(CONTENT_BOTTOM_PADDING)
            + footer_rect.height();
        self.desired_height = Some(
            measured_height
                .ceil()
                .clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT),
        );

        if enter_pressed && !copy_focused {
            self.closed = true;
        }
    }
}

/// Computes an initial logical window size closely matching the notice's content blocks.
pub(super) fn preferred_window_size(notice: &ResolvedDialogNotice) -> [f32; 2] {
    let has_stats = notice.stats.is_some();
    let has_detail = notice.detail.is_some();
    let width = if has_stats && has_detail {
        500.0
    } else if has_detail {
        480.0
    } else if has_stats {
        460.0
    } else {
        440.0
    };

    let body_lines = estimate_wrapped_lines(&notice.message, 46).clamp(1, 4) as f32;
    let mut height = 136.0 + (body_lines - 1.0) * 19.0;
    if has_stats {
        height += 78.0;
    }
    if let Some(detail) = &notice.detail {
        let detail_height = estimate_detail_box_height(detail);
        height += 60.0 + detail_height;
    }
    [width, height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT)]
}

fn draw_header(
    ui: &mut egui::Ui,
    notice: &ResolvedDialogNotice,
    language: Language,
    tokens: ThemeTokens,
) -> Rect {
    let accent = severity_color(notice.level, tokens);
    let heading = if notice.title.trim().is_empty() {
        i18n::text(language, severity_key(notice.level))
    } else {
        notice.title.as_str()
    };

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_LG;
        ui.vertical(|ui| {
            ui.add_space(2.0);
            draw_severity_badge(ui, notice.level, accent);
        });

        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = theme::SPACE_XS;
            ui.label(
                RichText::new(heading)
                    .size(16.0)
                    .strong()
                    .color(tokens.text_primary),
            );
            egui::ScrollArea::vertical()
                .id_salt("body")
                .max_height(84.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&notice.message)
                                .size(theme::UI_FONT_SIZE + 0.5)
                                .color(tokens.text_primary),
                        )
                        .wrap()
                        .selectable(true),
                    );
                });
        });
    })
    .response
    .rect
}

fn draw_stats_card(
    ui: &mut egui::Ui,
    stats: &eqntide_bridge::DialogNoticeStats,
    language: Language,
    tokens: ThemeTokens,
) -> Rect {
    let text = |key| i18n::text(language, key);
    let skipped_color = if stats.skipped > 0 {
        severity_color(DialogLevel::Warning, tokens)
    } else {
        tokens.text_primary
    };

    let frame_response = widgets::full_width_card(ui, tokens, |ui| {
        ui.columns(3, |columns| {
            let entries = [
                (TextKey::AddinDialogFound, stats.found, tokens.text_primary),
                (
                    TextKey::AddinDialogConverted,
                    stats.converted,
                    tokens.text_primary,
                ),
                (TextKey::AddinDialogSkipped, stats.skipped, skipped_color),
            ];
            for (column, (label, count, value_color)) in columns.iter_mut().zip(entries) {
                column.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(text(label))
                                .size(11.5)
                                .color(tokens.text_muted),
                        )
                        .wrap(),
                    );
                    ui.label(
                        RichText::new(count.to_string())
                            .size(18.0)
                            .strong()
                            .color(value_color),
                    );
                });
            }
        });
    });

    let card_rect = frame_response.response.rect;
    let divider_stroke = Stroke::new(1.0, tokens.border.gamma_multiply(0.45));
    for divider_index in [1.0_f32, 2.0_f32] {
        let x = card_rect.left() + card_rect.width() * (divider_index / 3.0);
        ui.painter().line_segment(
            [
                Pos2::new(x, card_rect.top() + 10.0),
                Pos2::new(x, card_rect.bottom() - 10.0),
            ],
            divider_stroke,
        );
    }
    card_rect
}

fn draw_detail_block(
    ui: &mut egui::Ui,
    detail: &str,
    language: Language,
    tokens: ThemeTokens,
) -> (Rect, f32) {
    let text = |key| i18n::text(language, key);
    // Reserve the card's vertical padding and header label so content stays cleanly inside.
    let desired_scroll = estimate_detail_box_height(detail);
    let available_scroll = (ui.available_height() - 48.0).max(DETAIL_MIN_HEIGHT);
    let target_height = desired_scroll
        .min(available_scroll)
        .clamp(DETAIL_MIN_HEIGHT, DETAIL_MAX_HEIGHT);
    let shortfall = (desired_scroll - target_height).max(0.0);

    let frame_rect = widgets::full_width_card(ui, tokens, |ui| {
        ui.label(
            RichText::new(text(TextKey::AddinDialogDetails))
                .size(12.0)
                .strong()
                .color(tokens.text_muted),
        );
        ui.add_space(theme::SPACE_XS);
        scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("detail")
                .max_height(target_height)
                .auto_shrink([false, true]),
            |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(
                        RichText::new(detail)
                            .monospace()
                            .size(12.0)
                            .color(tokens.text_primary),
                    )
                    .wrap()
                    .selectable(true),
                );
            },
        );
    })
    .response
    .rect;
    (frame_rect, shortfall)
}

fn draw_severity_badge(ui: &mut egui::Ui, level: DialogLevel, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(BADGE_SIZE), egui::Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let radius = BADGE_SIZE * 0.5;
    painter.circle_filled(center, radius, color.gamma_multiply(0.16));

    let stroke = Stroke::new(2.0, color);
    match level {
        DialogLevel::Info => {
            painter.circle_filled(Pos2::new(center.x, center.y - 5.5), 1.35, color);
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 1.5),
                    Pos2::new(center.x, center.y + 6.5),
                ],
                stroke,
            );
        }
        DialogLevel::Warning => {
            let top = Pos2::new(center.x, center.y - 7.5);
            let left = Pos2::new(center.x - 7.5, center.y + 6.0);
            let right = Pos2::new(center.x + 7.5, center.y + 6.0);
            painter.add(egui::Shape::closed_line(vec![top, right, left], stroke));
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 2.5),
                    Pos2::new(center.x, center.y + 1.5),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(center.x, center.y + 4.0), 1.15, color);
        }
        DialogLevel::Error => {
            let offset = 5.0;
            painter.line_segment(
                [
                    Pos2::new(center.x - offset, center.y - offset),
                    Pos2::new(center.x + offset, center.y + offset),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + offset, center.y - offset),
                    Pos2::new(center.x - offset, center.y + offset),
                ],
                stroke,
            );
        }
    }
}

fn draw_copy_button(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    language: Language,
    copied: bool,
) -> egui::Response {
    let label = i18n::text(
        language,
        if copied {
            TextKey::AddinDialogCopied
        } else {
            TextKey::AddinDialogCopyDetails
        },
    );
    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, tokens.text_primary);
    let icon_gap = theme::SPACE_SM;
    let padding = modal::MODAL_BUTTON_PADDING;
    let total_width = padding.x * 2.0 + BUTTON_ICON_SIZE + icon_gap + galley.size().x;
    let desired = Vec2::new(total_width, theme::BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    let visuals = ui.style().interact(&response);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(theme::RADIUS_CONTROL),
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let icon_color = if copied {
            tokens.accent
        } else {
            visuals.fg_stroke.color
        };
        let icon_rect = Rect::from_center_size(
            Pos2::new(
                rect.left() + padding.x + BUTTON_ICON_SIZE * 0.5,
                rect.center().y,
            ),
            Vec2::splat(BUTTON_ICON_SIZE),
        );
        paint_copy_or_check_icon(painter, icon_rect, icon_color, copied);
        let text_pos = Pos2::new(
            icon_rect.right() + icon_gap,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, visuals.fg_stroke.color);
    }

    response
}

fn paint_copy_or_check_icon(painter: &egui::Painter, rect: Rect, color: Color32, copied: bool) {
    let stroke = Stroke::new(1.5, color);
    if copied {
        let start = Pos2::new(rect.left() + 2.0, rect.center().y + 0.5);
        let mid = Pos2::new(rect.center().x - 1.0, rect.bottom() - 3.0);
        let end = Pos2::new(rect.right() - 2.0, rect.top() + 3.0);
        painter.line_segment([start, mid], stroke);
        painter.line_segment([mid, end], stroke);
    } else {
        let front = Rect::from_min_max(
            Pos2::new(rect.left() + 4.5, rect.top() + 4.5),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
        );
        painter.rect_stroke(
            front,
            CornerRadius::same(2),
            stroke,
            egui::StrokeKind::Middle,
        );
        let back_left = rect.left() + 1.5;
        let back_top = rect.top() + 1.5;
        painter.line_segment(
            [
                Pos2::new(back_left, back_top),
                Pos2::new(rect.right() - 4.5, back_top),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(back_left, back_top),
                Pos2::new(back_left, rect.bottom() - 4.5),
            ],
            stroke,
        );
    }
}

fn severity_color(level: DialogLevel, tokens: ThemeTokens) -> Color32 {
    match level {
        DialogLevel::Info => tokens.accent,
        DialogLevel::Warning => {
            if tokens.dark_mode {
                Color32::from_rgb(255, 180, 84)
            } else {
                Color32::from_rgb(186, 94, 6)
            }
        }
        DialogLevel::Error => tokens.error_fg,
    }
}

fn estimate_wrapped_lines(text: &str, chars_per_line: usize) -> usize {
    let width = chars_per_line.max(1);
    text.split('\n')
        .map(|line| line.chars().count().div_ceil(width).max(1))
        .sum::<usize>()
        .max(1)
}

fn estimate_detail_box_height(detail: &str) -> f32 {
    let lines = estimate_wrapped_lines(detail, DETAIL_CHARS_PER_LINE) as f32;
    (lines * DETAIL_LINE_HEIGHT + 6.0).clamp(DETAIL_MIN_HEIGHT, DETAIL_MAX_HEIGHT)
}
