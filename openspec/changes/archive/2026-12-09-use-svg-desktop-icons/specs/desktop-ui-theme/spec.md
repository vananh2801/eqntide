# Spec Delta

## ADDED Requirements

### Requirement: DPI-aware SVG artwork for internal desktop icons
The desktop application SHALL derive internal UI icon and About logo pixels from bundled SVG artwork at the current physical display size, preserving logical dimensions, assigned artwork, theme tinting, sidebar stroke weight, accessibility labels, and interaction behavior across supported rendering backends.

#### Scenario: Internal icons render at integer and fractional display scales
- **WHEN** the application displays sidebar, status bar, secondary-view icons, or the About logo at 100%, 125%, 150%, 200%, or 300% display scale
- **THEN** artwork is rasterized from SVG at the corresponding physical dimensions instead of scaling a fixed-resolution PNG
- **AND** status icons remain 16 DIP, sidebar category icons remain 20 DIP, and the About logo remains 80 DIP with their existing layout and hitboxes
- **AND** the logo retains its authored colors while monochrome icons retain theme-aware foreground tinting

#### Scenario: Fractional scales preserve one-to-one cached pixels
- **WHEN** internal icons render at fractional display scales such as 120%, 125%, or 175%
- **THEN** their painted origins align to physical pixels and painted extents equal the cached raster dimensions
- **AND** logical widget allocation, action names, and selection accessibility remain unchanged

#### Scenario: Moving between displays replaces obsolete icon resolutions
- **WHEN** the effective display scale changes while the application is open
- **THEN** displayed icon textures match the new physical sizes and obsolete resolution variants are released after the frame transition
- **AND** changing Equation Canvas zoom alone does not alter UI icon resolution

#### Scenario: Hardware and software backends display the same SVG artwork
- **WHEN** the same view is rendered through the software, wgpu, or glow backend at the same display scale
- **THEN** all internal icons remain visible with equivalent artwork, tint, alignment, and clipping
- **AND** no GPU-specific SVG rendering capability is required

### Requirement: Reusable and bounded internal icon rendering resources
The desktop application SHALL reuse rasterized icon resources for unchanged artwork and physical dimensions, share monochrome resources across color states, and bound retained resources so repeated navigation and scale changes do not accumulate obsolete variants.

#### Scenario: Normal interaction reuses existing rasterized icons
- **WHEN** an already displayed icon is redrawn, hovered, selected, disabled, or recolored by a theme or adaptive-accent change without a physical-size change
- **THEN** its SVG is not rasterized again and no replacement texture pixel upload is requested solely for the color change

#### Scenario: Repeated scale changes reach a stable resource bound
- **WHEN** navigation and display-scale changes are repeated and all pending frame updates have completed
- **THEN** retained icon resources remain within the documented cache limits and obsolete scale variants do not accumulate
