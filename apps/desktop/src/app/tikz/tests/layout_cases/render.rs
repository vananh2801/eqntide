use super::*;
use eframe::egui_wgpu::{self, wgpu};

#[test]
fn tikz_minimum_window_at_fractional_scales_renders_gutter_and_popup() {
    let gpu = offscreen_device();
    if gpu.is_none() {
        eprintln!("No offscreen WGPU adapter available; running software rasterization");
    }
    for (dark, image) in [(false, false), (true, false), (false, true), (true, true)] {
        for scale in [1.0_f32, 1.25, 1.5] {
            let ctx = setup_tikz_zone_ctx(dark);
            ctx.set_pixels_per_point(scale);
            ctx.all_styles_mut(|style| {
                style.scroll_animation = egui::style::ScrollAnimation::none()
            });
            let mut app = new_app();
            app.activate_tikz_tab();
            if image {
                set_image_background(&mut app, &ctx);
                assert!(app.active_accent_seed().is_some());
            }
            let source = format!("{}\n{}\\", "\n% line".repeat(54), "Tiếng Việt ".repeat(13));
            app.tikz.source.code.clone_from(&source);

            let mut textures = egui::TexturesDelta::default();
            let mut frame = |app: &mut App, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(viewport()),
                        events,
                        ..Default::default()
                    },
                    |ui| app.draw_ui(ui),
                );
                textures.append(std::mem::take(&mut output.textures_delta));
                output
            };
            frame(&mut app, vec![]);
            let id = app.tikz_code_input_id().unwrap();
            ctx.memory_mut(|mem| mem.request_focus(id));
            keys::set_text_cursor(&ctx, id, source.chars().count());
            app.tikz.scroll_to_caret = true;
            for _ in 0..3 {
                frame(&mut app, vec![]);
            }
            frame(&mut app, vec![zone_key_event(egui::Key::Space, true, CTRL)]);
            let output = frame(&mut app, vec![]);
            let primitives = ctx.tessellate(output.shapes.clone(), scale);
            let size = MIN_WINDOW_SIZE.map(|points| (points * scale).ceil() as u32);
            let [width, height] = size.map(|value| value as usize);
            let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
            let mut pixels = vec![[0_u8; 4]; width * height];
            renderer.render(
                &mut BufferMutRef::new(&mut pixels, width, height),
                &primitives,
                &textures,
                scale,
            );
            let validation = gpu.as_ref().and_then(|(device, queue)| {
                render_wgpu(device, queue, &primitives, &textures, size, scale)
            });
            textures.clear();
            assert!(validation.is_none(), "{validation:?}");
            assert!(app.tikz.completion.open);
            assert_eq!(output.pixels_per_point, scale);
            assert_eq!(app.tikz.source.code, source);

            let zone = app
                .navigation
                .zone_nav
                .snapshot
                .zone(ZoneKind::TikzCode)
                .unwrap()
                .rect;
            let palette = syntax_palette(&app, dark);
            let gutter = gutter_rect(&output, palette);
            assert!(zone.contains_rect(gutter));
            let (_, code) = code_shape(&output, &source);
            assert!(code.galley.rows.len() > 55);
            let numbers = number_shapes(&output, palette);
            assert!(numbers.len() > 2 && numbers.len() < 40);
            assert!(numbers.iter().any(|number| number.galley.text() == "56"));
            for number in numbers {
                let bounds = number.visual_bounding_rect();
                assert!(bounds.left() >= gutter.left() && bounds.right() <= gutter.right());
            }
            let popup = egui::AreaState::load(&ctx, egui::Id::unique("tikz-command-popup"))
                .expect("foreground suggestion popup")
                .rect();
            assert!(
                viewport()
                    .shrink(crate::ui::popup::VIEWPORT_MARGIN - 1.0)
                    .contains_rect(popup),
                "{popup:?}"
            );
            let hint = app.tr(TextKey::TikzCompletionHint);
            assert_label_fits(&output, popup, hint);
            assert!(diverse_pixels(&pixels, width, scale, gutter));
            assert!(diverse_pixels(&pixels, width, scale, popup));
        }
    }
}

fn diverse_pixels(pixels: &[[u8; 4]], stride: usize, scale: f32, rect: Rect) -> bool {
    let left = (rect.left() * scale).ceil() as usize;
    let top = (rect.top() * scale).ceil() as usize;
    let right = (rect.right() * scale).floor() as usize;
    let bottom = (rect.bottom() * scale).floor() as usize;
    let first = pixels[top * stride + left];
    (top..bottom).any(|row| {
        pixels[row * stride + left..row * stride + right]
            .iter()
            .any(|pixel| *pixel != first)
    })
}

fn offscreen_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    eprintln!("TikZ offscreen WGPU adapter: {}", adapter.get_info().name);
    Some(
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("offscreen device"),
    )
}

fn render_wgpu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    primitives: &[egui::ClippedPrimitive],
    textures: &egui::TexturesDelta,
    size: [u32; 2],
    scale: f32,
) -> Option<wgpu::Error> {
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tikz-test-frame"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer =
        egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default());
    for (id, deltas) in &textures.set {
        for delta in deltas {
            renderer.update_texture(device, queue, *id, delta);
        }
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: scale,
    };
    let extra = renderer.update_buffers(device, queue, &mut encoder, primitives, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, primitives, &screen);
    }
    let submission = queue.submit(extra.into_iter().chain([encoder.finish()]));
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })
        .unwrap();
    pollster::block_on(errors.pop())
}
