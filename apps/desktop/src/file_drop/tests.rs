use super::*;

fn target() -> Rect {
    Rect::from_min_max(Pos2::new(12.0, 60.0), Pos2::new(1046.0, 462.0))
}

fn queue(drop: &mut FileDrag, position: Option<Pos2>) {
    drop.pending.push(PendingDrop {
        #[cfg(target_os = "linux")]
        transfer: None,
        position,
        accepted: None,
        paths: Some(vec![PathBuf::from("sample.docx")]),
    });
}

#[test]
fn only_current_positions_inside_the_workspace_are_accepted_once() {
    for position in [
        Some(Pos2::new(30.0, 80.0)),
        Some(Pos2::new(500.0, 300.0)),
        Some(Pos2::new(1040.0, 450.0)),
        Some(Pos2::new(30.0, 30.0)),
        Some(Pos2::new(500.0, 500.0)),
        Some(Pos2::new(4.0, 100.0)),
        None,
    ] {
        let mut drag = FileDrag {
            position: Some(target().center()),
            ..Default::default()
        };
        queue(&mut drag, position);
        let accepted = drag.take_paths(Some(target()), true);
        assert_eq!(
            accepted.len(),
            usize::from(position.is_some_and(|position| target().contains(position)))
        );
        assert!(drag.take_paths(Some(target()), true).is_empty());
    }
}

#[test]
fn rejected_drops_cannot_replay_after_enabling_or_changing_tabs() {
    for (rect, enabled) in [(Some(target()), false), (None, true)] {
        let mut drag = FileDrag::default();
        queue(&mut drag, Some(target().center()));
        assert!(drag.take_paths(rect, enabled).is_empty());
        assert!(drag.take_paths(Some(target()), true).is_empty());
    }
}

#[test]
fn native_drop_without_hover_requires_a_fresh_pointer_event() {
    #[derive(Debug)]
    struct File;
    impl egui::DroppedFile for File {
        fn path(&self) -> &std::path::Path {
            std::path::Path::new("sample.docx")
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
    }
    let ctx = egui::Context::default();
    let mut drag = FileDrag::default();
    ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::PointerMoved(target().center())],
            ..Default::default()
        },
        |_| {},
    )
    .textures_delta
    .clear();
    for fresh in [false, true] {
        let input = egui::RawInput {
            dropped_files: vec![std::sync::Arc::new(File)],
            events: if fresh {
                vec![egui::Event::PointerMoved(target().center())]
            } else {
                vec![]
            },
            ..Default::default()
        };
        ctx.run_ui(input, |_| {
            drag.sync_native(&ctx);
            assert_eq!(
                drag.take_paths(Some(target()), true).len(),
                usize::from(fresh)
            );
        })
        .textures_delta
        .clear();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn wayland_motion_cancellation_and_delayed_data_preserve_drop_time_eligibility() {
    use smithay_clipboard::file_drag::Event;
    let mut drag = FileDrag::default();
    drag.handle_wayland(Event::Hover { x: 400.0, y: 300.0 }, 2.0);
    assert_eq!(drag.position, Some(Pos2::new(200.0, 150.0)));
    assert!(drag.active);
    drag.handle_wayland(Event::Leave, 2.0);
    assert!(!drag.active);
    assert_eq!(drag.position, None);
    for enabled in [false, true] {
        drag.handle_wayland(
            Event::DropStarted {
                transfer: 1,
                x: 400.0,
                y: 300.0,
            },
            2.0,
        );
        assert!(drag.take_paths(Some(target()), enabled).is_empty());
        drag.handle_wayland(Event::Leave, 2.0);
        drag.handle_wayland(Event::Data { transfer: 1, uris: "# comment\r\nfile:///tmp/a%20b.docx\r\nhttps://example.com/remote.docx\r\nfile://remote/tmp/a.docx\n".into() }, 2.0);
        let paths = drag.take_paths(Some(target()), true);
        assert_eq!(paths.len(), usize::from(enabled));
        if enabled {
            assert_eq!(paths[0], PathBuf::from("/tmp/a b.docx"));
        }
        assert!(drag.take_paths(Some(target()), true).is_empty());
    }
}

#[test]
fn native_physical_coordinates_respect_origin_and_fractional_display_scale() {
    assert_eq!(
        client_position([250.0, 375.0], Pos2::new(100.0, 200.0), 1.25),
        Pos2::new(100.0, 100.0)
    );
    assert_eq!(
        client_position([-500.0, 250.0], Pos2::new(-800.0, 100.0), 1.25),
        Pos2::new(400.0, 100.0)
    );
}
