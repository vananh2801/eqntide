//! Fixed batch options, conversion actions, and explicitly labeled run feedback.

use crate::app::App;
use crate::i18n::TextKey;
use crate::{batch, theme, ui};
use eframe::egui::{self, Vec2};
use std::sync::atomic::Ordering;

impl App {
    /// Draw batch-only options and the current run action in the fixed shell footer.
    pub(in crate::app) fn draw_batch_footer(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        self.batch_run.language = self.language;
        let language = self.language;
        let overwrite = self.tr(TextKey::BatchOverwrite);
        let point_suffix = self.tr(TextKey::CommonPointSuffix);
        let convert = self.tr_fmt(
            TextKey::BatchConvert,
            &[("selected", &self.selected_batch_count().to_string())],
        );
        ui.add_enabled_ui(
            !self.busy
                && self.pending.is_none()
                && self.matrix_dialog.is_none()
                && self.shortcut_conflict.is_none()
                && self.batch_details.is_none(),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().interact_size.y = theme::BUTTON_HEIGHT;
                    ui.add_enabled_ui(!self.batch_run.running, |ui| {
                        ui.label(self.tr(TextKey::BatchTarget));
                        let before_target = self.batch_target;
                        egui::ComboBox::from_id_salt("batch-target")
                            .width(185.0)
                            .selected_text(batch::target_label(language, self.batch_target))
                            .popup_style(tokens.combo_popup_style())
                            .show_ui(ui, |ui| {
                                for index in 0..batch::TARGETS.len() {
                                    let label = batch::target_label(language, index);
                                    let selected = self.batch_target == index;
                                    ui::controls::with_selectable_style(
                                        ui,
                                        tokens,
                                        selected,
                                        |ui| {
                                            ui.selectable_value(
                                                &mut self.batch_target,
                                                index,
                                                label,
                                            )
                                        },
                                    );
                                }
                            });
                        if self.batch_target != before_target {
                            self.persisted.batch_target = self.batch_target;
                            self.settings_dirty = true;
                        }
                        ui.add_space(theme::SPACE_MD);
                        ui.label(self.tr(TextKey::BatchSize));
                        let previous = self.batch_font_pt;
                        let mut fixed = previous.is_some();
                        egui::ComboBox::from_id_salt("batch-font-mode")
                            .width(85.0)
                            .selected_text(self.tr(if fixed {
                                TextKey::BatchFixed
                            } else {
                                TextKey::BatchAuto
                            }))
                            .popup_style(tokens.combo_popup_style())
                            .show_ui(ui, |ui| {
                                for (choice, label) in [
                                    (false, self.tr(TextKey::BatchAuto)),
                                    (true, self.tr(TextKey::BatchFixed)),
                                ] {
                                    ui::controls::with_selectable_style(
                                        ui,
                                        tokens,
                                        fixed == choice,
                                        |ui| ui.selectable_value(&mut fixed, choice, label),
                                    );
                                }
                            });
                        if fixed {
                            ui.add(
                                egui::DragValue::new(&mut self.batch_fixed_font_pt)
                                    .range(4.0..=72.0)
                                    .speed(0.5)
                                    .suffix(point_suffix),
                            );
                        }
                        self.batch_font_pt = fixed.then_some(self.batch_fixed_font_pt);
                        if previous != self.batch_font_pt {
                            self.persisted.batch_font_pt = self.batch_font_pt;
                            self.settings_dirty = true;
                        }
                        ui.add_space(theme::SPACE_MD);
                        if ui::controls::accent_checkbox(
                            ui,
                            tokens,
                            &mut self.batch_overwrite,
                            false,
                            overwrite,
                        )
                        .on_hover_text(self.tr(TextKey::BatchOverwriteTooltip))
                        .changed()
                        {
                            self.persisted.batch_overwrite = self.batch_overwrite;
                            self.settings_dirty = true;
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.batch_run.running {
                            let stopping = self.batch_run.stop.load(Ordering::Relaxed);
                            if ui
                                .add_enabled(
                                    !stopping,
                                    egui::Button::new(self.tr(if stopping {
                                        TextKey::BatchStopping
                                    } else {
                                        TextKey::BatchStop
                                    }))
                                    .min_size(Vec2::new(112.0, theme::BUTTON_HEIGHT)),
                                )
                                .clicked()
                            {
                                self.stop_batch();
                            }
                        } else {
                            let selected = self.selected_batch_count();
                            if ui::buttons::icon_primary_button(
                                ui,
                                &mut self.ui_icons,
                                tokens,
                                selected > 0,
                                "arrows-left-right",
                                &convert,
                            )
                            .clicked()
                            {
                                self.start_batch();
                            }
                        }
                    });
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Language};

    #[test]
    fn localized_batch_controls_fit_minimum_window() {
        for language in [Language::En, Language::Vi] {
            for target in 0..batch::TARGETS.len() {
                for running in [false, true] {
                    let context = egui::Context::default();
                    theme::ThemeTokens::apply_style(&context);
                    let (sender, receiver) = std::sync::mpsc::channel();
                    let mut app =
                        App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
                    app.language = language;
                    app.tab = 1;
                    app.batch_target = target;
                    app.batch_font_pt = Some(72.0);
                    app.batch_fixed_font_pt = 72.0;
                    app.push_batch_item(batch::BatchItem::file("document.docx".into()));
                    app.batch_entries[0].outcome = batch::BatchOutcome::Completed {
                        counts: [12, 10, 1, 1],
                        output_path: "converted.docx".into(),
                    };
                    app.batch_run.running = running;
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
                    }
                    app.batch_details = Some((0, egui::Id::unique("layout-test-return")));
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
