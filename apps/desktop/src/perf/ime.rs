//! Prevent unchanged platform output from echoing passive input back to the compositor.

use eframe::egui;

type ImeGeometry = (egui::Rect, egui::IMEPurpose, bool, u32);

/// Tracks native IME output so passive input does not echo back to the compositor.
#[derive(Default)]
pub(crate) struct ImeState(Option<ImeGeometry>);

impl ImeState {
    /// Prepares native event handling and reports whether the IME state stayed the same.
    pub(crate) fn prepare(
        &mut self,
        ctx: &egui::Context,
        ime: Option<&egui::output::IMEOutput>,
        pixels_per_point: f32,
    ) -> bool {
        let state = ime_state(ime, pixels_per_point);
        let unchanged = self.0 == state;
        self.0 = state;
        prepare_platform_input(ctx, unchanged);
        unchanged
    }
}

/// Projects output into the state that requires an updated native IME cursor.
fn ime_state(ime: Option<&egui::output::IMEOutput>, pixels_per_point: f32) -> Option<ImeGeometry> {
    ime.map(|ime| {
        (
            ime.cursor_rect,
            ime.purpose,
            ime.should_interrupt_composition,
            pixels_per_point.to_bits(),
        )
    })
}

/// Removes already-delivered passive events only when the IME output is unchanged.
pub(crate) fn prepare_platform_input(ctx: &egui::Context, unchanged_ime: bool) {
    // The UI has already consumed these events. Recommitting an unchanged IME
    // cursor rectangle can provoke another empty Wayland preedit indefinitely.
    let passive = ctx.input(|input| {
        !input.events.is_empty()
            && input.events.iter().all(|event| {
                matches!(event, egui::Event::PointerMoved(_) | egui::Event::PointerGone)
                    || matches!(event, egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) if text.is_empty())
            })
    });
    if unchanged_ime && passive {
        ctx.input_mut(|input| input.events.clear());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deliver(ctx: &egui::Context, events: Vec<egui::Event>) -> String {
        let mut source = "x+1".to_owned();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                ui.add(egui::TextEdit::singleline(&mut source));
            },
        );
        output.textures_delta.clear();
        source
    }

    fn empty_preedit() -> egui::Event {
        egui::Event::Ime(egui::ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        })
    }

    #[test]
    fn empty_preedit_does_not_trigger_another_unchanged_cursor_commit() {
        let ctx = egui::Context::default();
        assert_eq!(deliver(&ctx, vec![empty_preedit()]), "x+1");
        prepare_platform_input(&ctx, true);
        assert!(ctx.input(|input| input.events.is_empty()));
    }

    #[test]
    fn changed_geometry_and_meaningful_composition_reach_platform_handling() {
        let ctx = egui::Context::default();
        deliver(&ctx, vec![empty_preedit()]);
        prepare_platform_input(&ctx, false);
        assert_eq!(ctx.input(|input| input.events.len()), 1);
        for event in [
            egui::Event::Ime(egui::ImeEvent::Preedit {
                text: "あ".into(),
                active_range_chars: Some(0..1),
            }),
            egui::Event::Ime(egui::ImeEvent::Commit("あ".into())),
            egui::Event::Ime(egui::ImeEvent::DeleteSurrounding {
                before_chars: 1,
                after_chars: 0,
            }),
            egui::Event::Text("y".into()),
        ] {
            deliver(&ctx, vec![empty_preedit(), event]);
            prepare_platform_input(&ctx, true);
            assert!(!ctx.input(|input| input.events.is_empty()));
        }
    }
}
