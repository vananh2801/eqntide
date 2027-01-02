use super::super::*;
use crate::app::tests::helpers::*;
use crate::theme;
use eframe::egui::{Color32, Stroke};
use eqntide::MathNode;
use eqntide_editor::Move;
use std::time::Duration;

mod accent_caret_cases;
mod accent_interaction_cases;
mod background_cases;
mod caret_cases;
mod commands_cases;
mod editing_cases;
mod history_cases;
mod idle_cases;
mod matrix_cases;
mod placeholder_capture_cases;
mod placeholder_caret_cases;

fn matrix_modal_key_event(key: egui::Key, shift: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            shift,
            ..Default::default()
        },
    }
}

fn step_popup_frame(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    mut events: Vec<egui::Event>,
) -> egui::FullOutput {
    let releases: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            egui::Event::Key {
                key: key @ (egui::Key::ArrowUp | egui::Key::ArrowDown),
                pressed: true,
                ..
            } => Some(egui::Event::Key {
                key: *key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }),
            _ => None,
        })
        .collect();
    events.extend(releases);
    *time += 1.0 / 60.0;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(*time),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn settle_popup_frames(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    frames: usize,
) -> egui::FullOutput {
    let mut out = step_popup_frame(ctx, app, time, vec![]);
    for _ in 1..frames {
        out = step_popup_frame(ctx, app, time, vec![]);
    }
    out
}

fn suggestion_visible_y(output: &egui::FullOutput, needle: &str) -> Option<f32> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text().contains(needle) => {
                let rect = clipped.shape.visual_bounding_rect();
                if rect.bottom() > clipped.clip_rect.top() + 1.0
                    && rect.top() < clipped.clip_rect.bottom() - 1.0
                {
                    Some(rect.center().y)
                } else {
                    None
                }
            }
            _ => None,
        })
}

fn wheel_suggestion_list(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    list_pos: Pos2,
    delta_y: f32,
) -> egui::FullOutput {
    let mut out = step_popup_frame(
        ctx,
        app,
        time,
        vec![
            egui::Event::PointerMoved(list_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, delta_y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    for _ in 0..25 {
        out = step_popup_frame(ctx, app, time, vec![egui::Event::PointerMoved(list_pos)]);
    }
    out
}

fn key_press_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
