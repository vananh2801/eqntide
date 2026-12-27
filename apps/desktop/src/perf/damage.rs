//! Restore and composite changed software tiles, then present their enclosing rectangle.

use egui_software_backend::{BufferMutRef, EguiSoftwareRender};
use std::num::NonZeroU32;

/// Describes how much of the software canvas must be repainted for a frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameChange {
    /// Repaint the entire canvas.
    Full,
    /// Reuse the cached frame without re-rasterizing shapes.
    Unchanged,
    /// Repaint only tiles that changed since the previous frame.
    Incremental,
}

/// The canvas already tracks removed meshes. Restore the background where visible,
/// including tiles that have become fully transparent.
pub(crate) fn composite(
    renderer: &mut EguiSoftwareRender,
    pixels: &mut [u32],
    width: usize,
    background: Option<&[u32]>,
    clear: u32,
    incremental: bool,
) -> Option<softbuffer::Rect> {
    let height = pixels.len() / width;
    let bounds = incremental
        .then(|| {
            renderer
                .changed_tiles()
                .map(|(bounds, _)| bounds)
                .reduce(|acc, bounds| {
                    [
                        acc[0].min(bounds[0]),
                        acc[1].min(bounds[1]),
                        acc[2].max(bounds[2]),
                        acc[3].max(bounds[3]),
                    ]
                })
        })
        .flatten();
    let damage = bounds.and_then(|[left, top, right, bottom]| {
        Some(softbuffer::Rect {
            x: left as u32,
            y: top as u32,
            width: NonZeroU32::new((right - left) as u32)?,
            height: NonZeroU32::new((bottom - top) as u32)?,
        })
    });
    if damage.is_some() {
        for ([left, top, right, bottom], opaque) in renderer.changed_tiles() {
            if opaque {
                continue;
            }
            for y in top..bottom {
                let span = y * width + left..y * width + right;
                if let Some(image) = background {
                    pixels[span.clone()].copy_from_slice(&image[span]);
                } else {
                    pixels[span].fill(clear);
                }
            }
        }
    } else if let Some(image) = background {
        pixels.copy_from_slice(image);
    } else {
        pixels.fill(clear);
    }
    let mut buffer = BufferMutRef::new(bytemuck::cast_slice_mut(pixels), width, height);
    if damage.is_some() {
        renderer.blit_changed_tiles(&mut buffer);
    } else {
        renderer.blit_canvas_to_buffer(&mut buffer);
    }
    damage
}

/// Reuses pixels only when the buffer has a known age within the identical-frame history.
pub(crate) fn can_reuse_pixels(age: u8, identical_frames: u8) -> bool {
    age != 0 && age <= identical_frames
}
