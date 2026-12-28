## Why

Office can stretch a diagram or provide only its source tag. Edit should always show the figure as rendered from its source.

## What Changes

- Start one cancellable preview on opening an Office TikZ edit with source.
- Ignore the Office raster for this preview. Keep insert and typing manual.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-tikz-editor` — refresh previews on Office Edit.

## Impact

Desktop session loading, preview tests and Office verification. Opening Edit requires a working TeX toolchain for a preview.
