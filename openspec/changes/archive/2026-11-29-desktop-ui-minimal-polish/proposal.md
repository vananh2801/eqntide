# Proposal

## Why

The desktop equation editor already has a minimal, tool-first layout, but several subtle UI/UX friction points reduce clarity and responsiveness: overflowing palette categories lack a visual cue, the empty LaTeX source box gives no hint, `0.5s` tooltips feel sluggish on icon-only buttons, transient `draft_dirty` typing locks unrelated footer controls, the status bar emits a misleading red OMML warning when `MathType` is active, Settings shows disabled wallpaper controls under `Solid` mode, and modal action buttons use inconsistent labels and alignments. Polishing these details removes friction without adding clutter or extra controls.

## What Changes

- **Palette overflow cue (A.1)**: Paint subtle left/right edge fade gradients inside the top 3-row palette viewport whenever tiles extend beyond the visible horizontal bounds, while keeping scrollbars and navigation buttons omitted.
- **LaTeX source placeholder (A.2)**: Display a muted `Type LaTeX here…` hint inside the bottom LaTeX editor when its text buffer is empty.
- **Snappier icon tooltips (A.3)**: Lower `egui` global `tooltip_delay` from `0.5s` to `0.2s` so icon-only sidebar and palette tooltips appear promptly.
- **Selective footer gating during `draft_dirty` (B.1)**: Keep `MathType`/`OMML` target buttons, `Font size`, and `Zoom` interactive while typing an unparsed LaTeX draft (`draft_dirty == true`), while keeping `Undo`, `Redo`, `Save`, Equation Canvas, and Palette disabled until the draft settles or parses cleanly.
- **Target-accurate status bar warnings (B.2)**: Keep the static accent-colored bridge readiness dot unchanged, and stop emitting cross-target OMML warnings (`"Warning: ... is not supported in OMML (MathType target active)."`) when `MathType` is the active target so the status bar only warns on incompatibilities for the selected target.
- **Conditional App background details in Settings (C.4)**: When `App background` is set to `Solid`, hide the thumbnail row (`Choose image…`, `Clear`), `Match accent color to background`, `Overlay opacity`, and `Canvas opacity` controls, revealing them only when `Image` mode is active. Keep `Keyboard Shortcuts` unchanged.
- **Consistent modal action labels, alignment, and sizing (D)**:
  - **Custom matrix**: Rename action buttons to `Save` (primary, initial focus) and `Cancel`, preserving right alignment (`right_to_left`).
  - **Finish current equation**: Rename action buttons to `Save`, `Discard`, and `Cancel`, keep the button row horizontally centered, and adjust modal width (`default_width` / `min_width`) to fit the concise labels cleanly.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-palette-navigation`: Add left/right edge fade indicators for overflowing palette ribbons while keeping scrollbars and navigation buttons hidden.
- `desktop-ui-theme`: Add `Type LaTeX here…` empty hint text, reduce `tooltip_delay` to `0.2s`, scope `draft_dirty` footer gating to `Undo`/`Redo`/`Save` (leaving `MathType`/`OMML`, `Font size`, and `Zoom` enabled), hide `App background` image sub-controls under `Solid` mode, and update modal focus-ring button labels (`Save`, `Discard`, `Cancel`).
- `desktop-status-bar`: Preserve bridge dot styling and suppress OMML compatibility warnings when `MathType` is the active output target.
- `desktop-modal-dialogs`: Update **Custom matrix** buttons to right-aligned `Save`/`Cancel` and **Finish current equation** buttons to centered `Save`/`Discard`/`Cancel` with fitted modal width.
- `desktop-system-equations`: Update **Custom matrix** scenarios to reference clicking `Save` instead of `Insert matrix`.

## Impact

- **Desktop UI (`desktop/src/`)**: `theme.rs`, `app/palette_ribbon.rs`, `app/canvas.rs`, `app/shell.rs`, `app/settings_ui.rs`, `app/dialogs.rs`.
- **Desktop UI Tests (`desktop/src/app/tests/`)**: Update assertions covering `Solid`-mode Settings visibility, `draft_dirty` footer enablement, status-bar `MathType` warnings, modal button labels/alignment, and add coverage for palette edge fades, LaTeX hint text, and tooltip delay.
- **OpenSpec Specs**: Delta specs for `desktop-palette-navigation`, `desktop-ui-theme`, `desktop-status-bar`, `desktop-modal-dialogs`, and `desktop-system-equations`.
