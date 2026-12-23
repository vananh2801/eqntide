use eframe::egui::{self, Color32, Rect, Shape};

/// Checks the topmost matching action, ignoring buttons behind the modal.
#[track_caller]
pub(crate) fn assert_action(
    output: &egui::FullOutput,
    label: &str,
    fill: Color32,
    foreground: Color32,
) -> Rect {
    let text = output
        .shapes
        .iter()
        .rev()
        .find_map(|item| match &item.shape {
            Shape::Text(text) if text.galley.text() == label => Some(text),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing action {label}"));
    let center = text.pos + text.galley.size() * 0.5;
    let background = output
        .shapes
        .iter()
        .rev()
        .find_map(|item| match &item.shape {
            Shape::Rect(shape) if shape.rect.contains(center) && shape.rect.height() == 30.0 => {
                Some(shape)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing 30px background for {label}"));
    assert_eq!(background.fill, fill, "{label}");
    assert_eq!(background.stroke, egui::Stroke::NONE);
    assert!(background.rect.width() >= 80.0);
    assert_eq!(text.fallback_color, foreground);
    assert!(text
        .galley
        .job
        .sections
        .iter()
        .all(|section| section.format.color == Color32::PLACEHOLDER));
    background.rect
}

#[test]
fn centered_actions_fit_localized_labels_and_preserve_gaps() {
    use crate::i18n::{self, Language, TextKey};
    use crate::theme::ThemeTokens;
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    for &language in Language::ALL {
        let labels = [
            TextKey::CommonSave,
            TextKey::SessionDiscard,
            TextKey::CommonCancel,
        ]
        .map(|key| i18n::text(language, key));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(600.0);
            let center = ui.available_rect_before_wrap().center().x;
            super::centered_button_row(ui, &labels, |ui| {
                let [save, discard, cancel] = labels.map(|label| {
                    super::action_button(ui, ThemeTokens::for_mode(false), label).rect
                });
                assert_eq!(discard.left() - save.right(), 12.0);
                assert_eq!(cancel.left() - discard.right(), 12.0);
                assert!((save.union(cancel).center().x - center).abs() < 1.0);
            });
        });
        output.textures_delta.clear();
    }
}
