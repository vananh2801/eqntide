# Design

## Context

The shell lays out the status bar first, then the left sidebar, then the editor footer in the area to the sidebar's right. The three secondary views use the full central width and have their own Back buttons. An active Office session can also show the footer while a secondary view is open.

## Goals / Non-Goals

- Keep the category list fully visible at the supported minimum size and give labels a common left edge.
- Keep the editor footer on one row in standalone and Office modes.
- Update desktop navigation and remove the Recent palette state and settings while preserving equation insertion, conversion, and session behavior.

## Decisions

### Category rows

Use full-width selectable buttons in the existing palette category order, with the Recent category removed. Display only the first assigned icon for each visible category and place the label 12 logical pixels after it. Size the sidebar for the widest rendered label plus the icon area, gap, and panel margins. Keep a single 12-pixel gap between the icon and label, with no extra gap after the label before the flexible trailing space. Use symmetric 12-pixel horizontal button padding and 4-pixel vertical padding. Hide the background of idle unselected buttons, and show the existing hover and selected fills. Each row uses a single 20-pixel icon, with 12 logical pixels from the button's left edge to the icon and from the icon's right edge to the label. The existing height and vertical spacing give the category column a predictable height across themes.

### Remove Recent and migrate old preferences

Remove the Recent category descriptor, runtime history, insertion tracking, palette placeholder, settings history field, and dedicated icon assets. Palette grouping operates directly on the chosen structural category. Existing settings load through the normal unknown-field handling, so legacy `recent_palette` data is ignored. The existing category validation maps the removed `Recent` identifier to `Fractions`. Subsequent preference saves omit the old history field. Palette insertion updates the equation without writing preferences.

### Status bar navigation and sidebar mode

Render the four icon buttons at the start of the global status row. The first toggles `sidebar_collapsed` using the provided `layout-sidebar-left-collapse` and `layout-sidebar-left-expand` SVGs, rasterized through the existing icon pipeline. It restores the active editor's focus and saves the preference atomically. Default to expanded labels when loading older settings. In a secondary view the first button displays `pencil` and returns to the editor through the same action as Back, restoring the configured startup focus and preserving the sidebar mode.

Place Batch DOCX, Settings, and About immediately after the toggle, followed by the static readiness circle and current status content. Place vertical dividers after the first contextual button and immediately before the readiness circle. All four buttons use 28-by-28-pixel backgrounds with 6-pixel corner radii, 6-pixel padding, 16-pixel icons, 4-pixel inter-button gaps, and transparent idle fills. Both dividers are 20 pixels tall and vertically centered. Add 4 pixels after the final divider to give the readiness indicator an 8-pixel layout gap. The active secondary view uses the same selected background and foreground tokens as MathType and OMML. Navigation is available on every view and supports direct switching between the secondary views. Apply existing modal and busy gating to the four buttons while keeping them enabled during dirty LaTeX typing.

The labeled sidebar is 210 pixels wide. The compact sidebar is 68 pixels wide, containing 24 pixels of panel margins and a 44-pixel button with a 20-pixel icon and 12-pixel padding on each side. Category labels remain available as tooltips and accessible names. Category selection and the current equation survive mode switches.

```text
Footer       [MathType] [OMML] | Font size [...] Zoom [...] | [Undo] [Redo]       [Save]
Status bar   [Toggle / Pencil] | [DOCX] [Gear] [Info] | *  status message
```

### Minimum and default window size

Use a `210` logical-pixel sidebar and a `1058 x 570` default and minimum inner size. The sidebar and status bar require `570` logical pixels, calculated from `13 x 34` for the buttons, `12 x 6` for row gaps, `2 x 8` for vertical margins, and `40` for the status bar. The minimum width fits the complete footer in both standalone and Office modes, including **Save & Return to Document**. Use the existing viewport minimum handling on native and Wayland windows.

## Risks / Trade-offs

- The wider sidebar reduces the space available to the footer, especially with the longer Office save label. Check the whole row for clipping and overlap before fixing the minimum width.
- The taller minimum consumes more vertical space on compact monitors. Verify the category list at the supported minimum across representative display scale factors and preserve the existing monitor-size cap.
- Existing navigation tests find the old buttons by visible text. Locate the icon-only controls by their accessible names or rendered icons and verify each return to the editor preserves unsaved work.
