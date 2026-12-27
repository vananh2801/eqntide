use super::damage::composite;
use super::*;
use eframe::egui::{
    epaint::{ImageDelta, Primitive},
    pos2, vec2, ClippedPrimitive, Color32, Rect, TexturesDelta,
};
use egui_software_backend::BufferMutRef;

fn layer(rect: Rect, color: Color32) -> ClippedPrimitive {
    let mut mesh = egui::Mesh::default();
    mesh.add_colored_rect(rect, color);
    ClippedPrimitive {
        clip_rect: Rect::EVERYTHING,
        primitive: Primitive::Mesh(mesh),
    }
}

fn white_texture() -> TexturesDelta {
    let mut textures = TexturesDelta::default();
    textures.push(
        egui::TextureId::default(),
        ImageDelta::full(
            egui::ColorImage::filled([2, 2], Color32::WHITE),
            egui::TextureOptions::NEAREST,
        ),
    );
    textures
}

#[test]
fn software_reuse_requires_a_known_buffer_from_the_current_picture() {
    assert!(!can_reuse_pixels(0, u8::MAX));
    assert!(!can_reuse_pixels(1, 0));
    assert!(can_reuse_pixels(1, 1));
    assert!(!can_reuse_pixels(2, 1));
    assert!(can_reuse_pixels(2, 2));
}

#[test]
fn clear_color_packs_into_0rgb() {
    assert_eq!(clear_color_to_0rgb([1.0, 0.5, 0.0, 1.0]), 0x00FF_8000);
    assert_eq!(clear_color_to_0rgb([0.0, 0.0, 0.0, 1.0]), 0x0000_0000);
    assert_eq!(clear_color_to_0rgb([1.0, 1.0, 1.0, 1.0]), 0x00FF_FFFF);
}

#[test]
fn cover_background_rasterizer_crops_and_blends_scrim() {
    // 4x2 source: left half red, right half blue; rendered into 2x2 viewport crops left/right edges symmetrically.
    let mut pixels = vec![egui::Color32::from_rgb(200, 0, 0); 8];
    for row in 0..2 {
        pixels[row * 4] = egui::Color32::from_rgb(10, 20, 30);
        pixels[row * 4 + 1] = egui::Color32::from_rgb(40, 80, 120);
        pixels[row * 4 + 2] = egui::Color32::from_rgb(40, 80, 120);
        pixels[row * 4 + 3] = egui::Color32::from_rgb(10, 20, 30);
    }
    let img = egui::ColorImage {
        size: [4, 2],
        source_size: egui::vec2(4.0, 2.0),
        pixels,
    };
    let layer = SoftwareBackgroundLayer {
        image: Arc::new(SoftwareBackgroundImage::from_color_image(1, &img)),
        scrim: egui::Color32::TRANSPARENT,
        base_bg: egui::Color32::BLACK,
    };
    let mut out = Vec::new();
    rasterize_cover_background(&layer, 2, 2, &mut out);
    assert_eq!(out, vec![0x0028_5078; 4]);

    // Semi-transparent scrim dims cleanly.
    let dim_layer = SoftwareBackgroundLayer {
        scrim: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 255),
        ..layer
    };
    rasterize_cover_background(&dim_layer, 2, 2, &mut out);
    assert_eq!(out, vec![0x0000_0000; 4]);
}

#[test]
fn dirty_tiles_match_fresh_render_and_cover_every_changed_pixel() {
    let mut cached = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let mut retained = Vec::new();
    let mut presented = Vec::new();
    let mut partial = 0;
    let mut texture = white_texture();
    for step in 0..30 {
        let scale = if step < 18 { 1.0 } else { 1.25 };
        let width = if step < 14 { 331 } else { 399 };
        let height = 237;
        let size = width * height;
        let wallpaper = (0..size)
            .map(|index| (index % 0xffffff) as u32)
            .collect::<Vec<_>>();
        let background = (step >= 9).then_some(wallpaper.as_slice());
        let mut scene = vec![layer(
            Rect::from_min_size(pos2(2., 2.), vec2(55., 26.)),
            Color32::BLUE,
        )];
        let mut strip = layer(
            Rect::from_min_size(pos2(50., 33.), vec2(231., 72.)),
            Color32::from_black_alpha(140),
        );
        strip.clip_rect =
            Rect::from_min_size(pos2(63.5 + ((step % 5) * 14) as f32, 40.25), vec2(99., 51.));
        scene.push(strip);
        if (2..9).contains(&step) || (16..23).contains(&step) {
            scene.push(layer(
                Rect::from_min_size(pos2(130., 46.), vec2(85., 88.)),
                Color32::from_white_alpha(210),
            ));
        }
        if step % 3 == 0 {
            scene.push(layer(
                Rect::from_min_size(pos2(157., 73.), vec2(108., 24.)),
                Color32::RED,
            ));
        }
        if step % 4 < 2 {
            scene.push(layer(
                Rect::from_min_size(pos2(311., 183.), vec2(2., 9.)),
                Color32::BLACK,
            ));
        }
        if step % 2 == 1 {
            scene.reverse();
        }
        let mut reference = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
        let mut expected = background.map_or_else(|| vec![0x355443; size], |image| image.to_vec());
        reference.render(
            &mut BufferMutRef::new(bytemuck::cast_slice_mut(&mut expected), width, height),
            &scene,
            &texture,
            scale,
        );
        let mut updates = if step == 0 {
            white_texture()
        } else {
            TexturesDelta::default()
        };
        cached.render_to_canvas(width, height, &scene, &updates, scale);
        updates.clear();
        let valid = !matches!(step, 0 | 9 | 14 | 18 | 25);
        retained.resize(size, 0);
        presented.resize(size, 0);
        if !valid {
            retained.fill(0xdeadbeef);
        }
        let damage = composite(
            &mut cached,
            &mut retained,
            width,
            background,
            0x355443,
            valid,
        );
        if let Some(rect) = damage {
            assert!(valid);
            let left = rect.x as usize;
            let right = left + rect.width.get() as usize;
            assert!(right <= width);
            for y in rect.y..rect.y + rect.height.get() {
                let start = y as usize * width;
                presented[start + left..start + right]
                    .copy_from_slice(&retained[start + left..start + right]);
            }
            partial += usize::from(rect.width.get() as usize * (rect.height.get() as usize) < size);
        } else {
            presented.copy_from_slice(&retained);
        }
        assert!(
            expected == retained,
            "retained pixels differ on frame {step}"
        );
        assert!(
            expected == presented,
            "damage missed a change on frame {step}"
        );
    }
    texture.clear();
    assert!(partial > 10, "small updates should remain local");
}

#[test]
fn removing_the_last_mesh_restores_the_wallpaper() {
    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let mut texture = white_texture();
    let mut pixels = vec![0; 130 * 130];
    let image = vec![0xabcdef; pixels.len()];
    let job = layer(
        Rect::from_min_size(pos2(80., 80.), vec2(10., 10.)),
        Color32::RED,
    );
    renderer.render_to_canvas(130, 130, &[job], &texture, 1.);
    texture.clear();
    composite(&mut renderer, &mut pixels, 130, Some(&image), 0, false);
    assert_ne!(pixels[85 * 130 + 85], image[0]);
    renderer.render_to_canvas(130, 130, &[], &texture, 1.);
    let area = composite(&mut renderer, &mut pixels, 130, Some(&image), 0, true).unwrap();
    assert_eq!(
        (area.x, area.y, area.width.get(), area.height.get()),
        (64, 64, 64, 64)
    );
    assert!(pixels == image);
}

#[test]
fn opaque_tiles_match_uncached_drawing_when_layers_move_or_disappear() {
    let mut cached = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let mut direct = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false);
    let mut updates = white_texture();
    let (width, height) = (203, 155);
    let mut pixels = vec![0; width * height];
    let wallpaper: Vec<u32> = (0..pixels.len() as u32).map(|index| index * 31).collect();
    for step in 0..6 {
        let mut scene = vec![layer(
            Rect::from_min_size(pos2(12., 17.), vec2(165., 116.)),
            if step == 0 {
                Color32::RED
            } else {
                Color32::BLUE
            },
        )];
        if step < 4 {
            scene.push(layer(
                Rect::from_min_size(pos2(if step < 3 { 0. } else { 65. }, 0.), vec2(192., 140.)),
                Color32::GREEN,
            ));
        }
        if step < 5 {
            scene.push(layer(
                Rect::from_min_size(pos2(36., 60.), vec2(140., 80.)),
                Color32::from_black_alpha(120),
            ));
        }
        let mut expected = wallpaper.clone();
        direct.render(
            &mut BufferMutRef::new(bytemuck::cast_slice_mut(&mut expected), width, height),
            &scene,
            &updates,
            1.,
        );
        cached.render_to_canvas(width, height, &scene, &updates, 1.);
        updates.clear();
        composite(
            &mut cached,
            &mut pixels,
            width,
            Some(&wallpaper),
            0,
            step > 0,
        );
        assert!(pixels == expected, "incorrect occlusion at step {step}");
    }
}
