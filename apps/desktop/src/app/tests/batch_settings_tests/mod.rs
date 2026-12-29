use super::super::*;
use crate::app::tests::helpers::*;
use crate::settings::ThemeMode;
use crate::theme;
use crate::{batch, palette};
use eframe::egui::Stroke;
use std::time::Duration;

mod background_cases;
mod batch_cases;
mod drop_capture_cases;
mod drop_import_cases;
mod drop_ui_cases;
mod i18n_cases;
mod idle_cases;
mod preferences_cases;
mod tooltips_cases;

mod redesign_capture_cases;
mod redesign_layout_cases;
mod redesign_state_cases;
mod redesign_status_cases;
mod tree_hover_cases;
mod tree_selection_cases;
mod tree_visual_cases;
mod zone_nav_cases;

#[track_caller]
fn batch_checkbox_rect(output: &egui::FullOutput, label: &str) -> Rect {
    let name = format!("Select {label}");
    let bounds = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find_map(|(_, node)| {
            (node.role() == egui::Role::CheckBox && node.label() == Some(name.as_str()))
                .then(|| node.bounds())
                .flatten()
        })
        .unwrap_or_else(|| panic!("missing checkbox {name}"));
    Rect::from_min_max(
        Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
        Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
    )
}

fn painted_texts(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) => Some(text_shape.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}
