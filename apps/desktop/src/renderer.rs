//! Startup renderer selection from command-line and environment overrides.

/// Rendering backend selected before native window creation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SelectedRenderer {
    /// Try the surface-compatible wgpu adapter with automatic software fallback.
    Wgpu,
    /// Use the CPU backbuffer.
    Software,
    /// Use eframe's OpenGL backend.
    Glow,
}

/// Applies renderer overrides before probing the surface-compatible adapter.
pub(crate) fn select_renderer(
    use_software: bool,
    use_wgpu: bool,
    use_glow: bool,
) -> SelectedRenderer {
    if use_software {
        SelectedRenderer::Software
    } else if use_glow && !use_wgpu {
        SelectedRenderer::Glow
    } else {
        SelectedRenderer::Wgpu
    }
}
