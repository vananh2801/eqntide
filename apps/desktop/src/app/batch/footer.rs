//! Fixed batch options, conversion actions, and explicitly labeled run feedback.

#[cfg(test)]
use crate::app::AppTab;
use crate::app::{zone_nav::ZoneKind, App};
use crate::i18n::TextKey;
use crate::{batch, perf::tooltip::attach_hover_text, theme, ui};
use eframe::egui::{self, Vec2};
use std::sync::atomic::Ordering;

impl App {
    /// Draw batch-only options and the current run action in the fixed shell footer.
    pub(in crate::app) fn draw_batch_footer(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let language = self.persisted.language;
        let overwrite = self.tr(TextKey::BatchOverwrite);
        let point_suffix = self.tr(TextKey::CommonPointSuffix);
        let convert = self.tr_fmt(
            TextKey::BatchConvert,
            &[("selected", &self.selected_batch_count().to_string())],
        );
        ui.add_enabled_ui(!self.has_blocking_modal(), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().interact_size.y = theme::BUTTON_HEIGHT;
                ui.add_enabled_ui(!self.batch.batch_run.running, |ui| {
                    ui.label(self.tr(TextKey::BatchTarget));
                    let before_target = self.persisted.batch_target;
                    let target_width = selector_width(
                        ui,
                        185.0,
                        (0..batch::TARGETS.len()).map(|index| batch::target_label(language, index)),
                    );
                    let target_resp = ui::dropdown::Selector::new(
                        ui,
                        &mut self.palette.ui_icons,
                        tokens,
                        "batch-target",
                        target_width,
                        batch::target_label(language, self.persisted.batch_target),
                    )
                    .show(egui::RectAlign::TOP_START, |ui| {
                        for index in 0..batch::TARGETS.len() {
                            let label = batch::target_label(language, index);
                            ui::dropdown::select_value(
                                ui,
                                tokens,
                                &mut self.persisted.batch_target,
                                index,
                                label,
                            );
                        }
                    });
                    self.register_zone_response(ZoneKind::Footer, &target_resp);
                    if self.persisted.batch_target != before_target {
                        self.preferences.settings_dirty = true;
                    }
                    ui.add_space(theme::SPACE_MD);
                    ui.label(self.tr(TextKey::BatchSize));
                    let previous = self.persisted.batch_font_pt;
                    let mut fixed = previous.is_some();
                    let auto_label = self.tr(TextKey::BatchAuto);
                    let fixed_label = self.tr(TextKey::BatchFixed);
                    let mode_label = if fixed { fixed_label } else { auto_label };
                    let font_mode_width = selector_width(ui, 85.0, [auto_label, fixed_label]);
                    let font_mode_resp = ui::dropdown::Selector::new(
                        ui,
                        &mut self.palette.ui_icons,
                        tokens,
                        "batch-font-mode",
                        font_mode_width,
                        mode_label,
                    )
                    .show(egui::RectAlign::TOP_START, |ui| {
                        for (choice, label) in [
                            (false, self.tr(TextKey::BatchAuto)),
                            (true, self.tr(TextKey::BatchFixed)),
                        ] {
                            ui::dropdown::select_value(ui, tokens, &mut fixed, choice, label);
                        }
                    });
                    self.register_zone_response(ZoneKind::Footer, &font_mode_resp);
                    self.persisted.batch_font_pt = if fixed {
                        let mut font_pt = previous.unwrap_or(self.batch.batch_fixed_font_pt);
                        let font_ctrl = ui::controls::numeric_drag_value(
                            ui,
                            tokens,
                            "batch-fixed-font-size",
                            1.0,
                            None,
                            4.0..=72.0,
                            &mut font_pt,
                            None,
                            |ui, font_pt| {
                                ui.add(
                                    egui::DragValue::new(font_pt)
                                        .range(4.0..=72.0)
                                        .speed(0.5)
                                        .suffix(point_suffix),
                                )
                            },
                        );
                        self.register_zone_numeric(ZoneKind::Footer, &font_ctrl);
                        Some(font_pt)
                    } else {
                        if let Some(font_pt) = previous {
                            self.batch.batch_fixed_font_pt = font_pt;
                        }
                        None
                    };
                    if previous != self.persisted.batch_font_pt {
                        self.preferences.settings_dirty = true;
                    }
                    ui.add_space(theme::SPACE_MD);
                    let overwrite_resp = attach_hover_text(
                        ui::controls::accent_checkbox(
                            ui,
                            tokens,
                            &mut self.persisted.batch_overwrite,
                            false,
                            overwrite,
                        ),
                        self.tr(TextKey::BatchOverwriteTooltip),
                    );
                    self.register_zone_response(ZoneKind::Footer, &overwrite_resp);
                    if overwrite_resp.changed() {
                        self.preferences.settings_dirty = true;
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.batch.batch_run.running {
                        let stopping = self.batch.batch_run.stop.load(Ordering::Relaxed);
                        let stop_resp = ui.add_enabled(
                            !stopping,
                            egui::Button::new(self.tr(if stopping {
                                TextKey::BatchStopping
                            } else {
                                TextKey::BatchStop
                            }))
                            .min_size(Vec2::new(112.0, theme::BUTTON_HEIGHT)),
                        );
                        ui::focus::paint_response_focus_ring(
                            ui,
                            &stop_resp,
                            theme::CONTROL_CORNER_RADIUS,
                            tokens,
                            false,
                        );
                        self.register_zone_response(ZoneKind::Footer, &stop_resp);
                        if stop_resp.clicked() {
                            self.stop_batch();
                        }
                    } else {
                        let selected = self.selected_batch_count();
                        let convert_resp = ui::buttons::icon_primary_button(
                            ui,
                            &mut self.palette.ui_icons,
                            tokens,
                            selected > 0,
                            "arrows-left-right",
                            &convert,
                        );
                        self.register_zone_response(ZoneKind::Footer, &convert_resp);
                        if convert_resp.clicked() {
                            self.start_batch();
                        }
                    }
                });
            });
        });
    }
}

/// Computes a selector width that fits every localized option without truncating text.
fn selector_width<'a>(
    ui: &egui::Ui,
    min_width: f32,
    labels: impl IntoIterator<Item = &'a str>,
) -> f32 {
    let padding = ui.spacing().button_padding.x;
    let max_text_width = labels
        .into_iter()
        .map(|label| {
            egui::WidgetText::from(label)
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    (max_text_width + padding + theme::BUTTON_HEIGHT + theme::SPACE_XS)
        .ceil()
        .max(min_width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Language};

    #[test]
    fn localized_batch_controls_fit_minimum_window() {
        for &language in Language::ALL {
            for target in 0..batch::TARGETS.len() {
                for running in [false, true] {
                    let context = egui::Context::default();
                    crate::app::gpu::register_fonts(&context);
                    theme::ThemeTokens::apply_style(&context);
                    let (sender, receiver) = std::sync::mpsc::channel();
                    let mut app =
                        App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
                    app.persisted.language = language;
                    app.navigation.tab = AppTab::Batch;
                    app.persisted.batch_target = target;
                    app.persisted.batch_font_pt = Some(72.0);
                    app.push_batch_item(batch::BatchItem::file("document.docx".into()));
                    app.batch.batch_entries[0].outcome = batch::BatchOutcome::Completed {
                        counts: [12, 10, 1, 1],
                        output_path: "converted.docx".into(),
                    };
                    app.batch.batch_run.running = running;
                    let viewport = egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::from(crate::app::MIN_WINDOW_SIZE),
                    );
                    let mut output = None;
                    for _ in 0..2 {
                        let mut frame = context.run_ui(
                            egui::RawInput {
                                screen_rect: Some(viewport),
                                ..Default::default()
                            },
                            |ui| app.draw_ui(ui),
                        );
                        frame.textures_delta.clear();
                        output = Some(frame);
                    }
                    let output = output.unwrap();
                    let action = if running {
                        i18n::text(language, TextKey::BatchStop).to_owned()
                    } else {
                        i18n::format_text(language, TextKey::BatchConvert, &[("selected", "1")])
                    };
                    for label in [
                        action.as_str(),
                        batch::target_label(language, target),
                        i18n::text(language, TextKey::BatchOverwrite),
                        i18n::text(language, TextKey::BatchFixed),
                        i18n::text(language, TextKey::BatchDetails),
                        i18n::text(language, TextKey::BatchStatusCompletedErrors),
                    ] {
                        let (clip, shape) = output
                            .shapes
                            .iter()
                            .find_map(|clipped| match &clipped.shape {
                                egui::Shape::Text(shape) if shape.galley.text() == label => {
                                    Some((clipped.clip_rect, shape))
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| panic!("missing {language:?} label: {label}"));
                        let bounds = shape.visual_bounding_rect();
                        assert!(viewport.contains_rect(bounds), "{label}: {bounds:?}");
                        assert!(
                            clip.expand(1.0).contains_rect(bounds),
                            "clipped {label}: {bounds:?}, {clip:?}"
                        );
                        assert!(
                            !shape.galley.rows.iter().any(|row| row.text().contains('…')),
                            "truncated {language:?} label {label:?} -> {:?}",
                            shape
                                .galley
                                .rows
                                .iter()
                                .map(|row| row.text())
                                .collect::<Vec<_>>()
                        );
                    }
                    app.batch.batch_details = Some((0, egui::Id::unique("layout-test-return")));
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(viewport),
                            ..Default::default()
                        },
                        |ui| app.draw_ui(ui),
                    );
                    output.textures_delta.clear();
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(viewport),
                            ..Default::default()
                        },
                        |ui| app.draw_ui(ui),
                    );
                    output.textures_delta.clear();
                    for key in [
                        TextKey::BatchDetailsTitle,
                        TextKey::BatchDetailsErrorReport,
                        TextKey::CommonClose,
                    ] {
                        let label = i18n::text(language, key);
                        let clipped = output.shapes.iter().find(|clipped| {
                            matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.text() == label)
                        }).unwrap_or_else(|| panic!("missing modal label: {label}"));
                        let bounds = clipped.shape.visual_bounding_rect();
                        assert!(viewport.contains_rect(bounds), "modal {label}: {bounds:?}");
                        assert!(
                            clipped.clip_rect.expand(1.0).contains_rect(bounds),
                            "clipped modal {label}"
                        );
                    }
                }
            }
        }
    }
}
