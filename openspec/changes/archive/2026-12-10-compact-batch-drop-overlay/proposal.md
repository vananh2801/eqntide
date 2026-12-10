# Proposal

## Why

Batch DOCX currently offers file and folder pickers without native drag-and-drop guidance or queueing. A temporary overlay across the toolbar and queue workspace will make importing files and folders discoverable during a drag while preserving the compact idle layout.

## What Changes

- Rename `Add DOCX files…` to `Add files…`, retaining the DOCX picker filter.
- Reveal a workspace-sized overlay as soon as an external file/folder drag enters the Batch DOCX window. Cover the toolbar, the gap below it, and the entire queue area, including blank space when the queue is empty.
- Accept a drop anywhere within that same workspace rectangle. Exclude the Back row, footer, status bar, and outer margins from both overlay coverage and drop acceptance.
- Use the supplied `file-upload.svg`, centered beside a single instruction line. Show a subtle dashed accent outline when the pointer is outside the workspace and stronger fill with a solid outline inside it. Overlay transitions do not move the toolbar, queue, or footer.
- Harmonize Batch DOCX spacing: 12px side margins and separation from Back/footer, 8px toolbar-to-list gap, and 12px inner card padding.
- Hide the overlay after a drop, cancellation, or window exit. Suppress imports and invitation styling during conversion or blocked workspace states.
- Route accepted file/folder paths through the existing recursive DOCX import and duplicate handling.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-batch-conversion`: Rename the file picker action; define window-wide drag discovery, workspace-only acceptance, import lifecycle, and guarded queue mutations.
- `desktop-ui-theme`: Replace the prohibition on native file-drop queueing with a transient toolbar-and-queue overlay; specify icon, balanced padding, geometry, two visual states, and the narrow exception to borderless card styling.

## Impact

- Desktop batch UI, shared input handling, icon lookup, and related queue/layout/icon tests.
- Native event forwarding in the shared wgpu/software `wgpu_runner.rs`, plus the eframe glow path, require verification of drag entry, cancellation, and pointer location during a native drag.
- Reuse `assets/icons/sources/tabler/file-upload.svg` unchanged through the existing DPI-aware SVG cache; a safe native cursor-position dependency may be needed where backend drag events lack coordinates.
- Preserve native Wayland using a small, documented patch to the existing smithay-clipboard dependency; retain its license and reuse its clipboard data device. Do not prefer XWayland.
- Existing conversion execution, output placement, source files, queue selections/results, and persisted settings retain their behavior. General file-format support, a permanent drop zone, and imports from other tabs are outside scope.
