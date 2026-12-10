# Design

## Context

See `proposal.md` for motivation and the two delta specs for the behavior contract. Design is needed because native input, workspace rendering, and import guards must agree on a single drag lifecycle.

- `app/batch_ui.rs` draws additions and selection actions inside `full_width_card`, then the folder-tree workspace. An empty queue returns after drawing the toolbar.
- `app/batch_actions.rs::add_files` already expands folders recursively, filters DOCX, deduplicates queue entries, and retains existing selection/results. It rejects mutations during a batch run.
- `app/mod.rs::draw_ui` is shared by rendering paths. `wgpu_runner.rs` forwards native events through egui-winit for both wgpu and software; `bootstrap.rs` also supports eframe glow.
- The installed egui-winit integration forwards native hovered files, cancelled hover, and dropped files and requests repaint. These events do not themselves carry pointer coordinates. The installed Windows winit drag handler ignores the drag event's position and emits no drag-over movement event, so relying on the previous egui pointer position is insufficient.
- `ui/icons.rs` embeds named SVGs and uses `IconCache` for DPI-aware rasterization and tinting. The user supplied `assets/icons/sources/tabler/file-upload.svg`; it is filled artwork and must be preserved as supplied.
- Current durable theme specs explicitly prohibit native drop queueing and drag guidance. The deltas intentionally replace that restriction and make a narrow temporary exception to borderless card styling.

## Goals / Non-Goals

**Goals:** Use one workspace rectangle for painting and hit testing; keep native drag detection independent of pointer-over-workspace detection; make drop processing once-only and renderer-independent; harmonize Batch DOCX spacing and keep geometry stable across drag states.

**Non-Goals:** Reworking the queue, conversion workers, output placement, or import scanning performance; introducing general file support, a permanent upload surface, new settings, or batch imports from other views.

## Decisions

### 1. Separate drag visibility from acceptance

Use three presentation states derived from current external drag data and workspace eligibility:

| State | Condition | Presentation |
| --- | --- | --- |
| Idle | No external drag, another tab, or imports blocked | Existing toolbar with `Add files…` |
| Guiding | External drag inside the window, pointer outside the workspace or not yet known | Dashed outline and `Drop DOCX files or folders here` |
| Ready | External drag with a current pointer inside the toolbar-and-queue workspace rectangle | Stronger tint, solid outline, `Release to add files` |

Drop receipt is a separate transition: validate the current drop location and eligibility, dispatch accepted paths to `add_files`, consume the native drop batch, and return to Idle. A drop frame may already have an empty hovered-file list; acceptance must not require hover to remain populated. Leaving the workspace for Back, footer, status bar, or outer margins changes Ready to Guiding. Cancellation, window exit, tab departure, and blocked states clear the transient invitation. A normal mouse hover never starts a file drag.

Alternative rejected: deriving visibility from workspace hover alone hides the destination until the user finds it. Window-wide acceptance contradicts the confirmed interaction.

### 2. Cover one stable toolbar-and-queue workspace

Define one full-width rectangular workspace below the Back row and above the fixed footer. Its top edge is the toolbar card's top edge. Its bottom edge leaves 12 DIP before the footer; its sides share the toolbar/list alignment at 12 DIP from the client content edges. Include the toolbar, its 8 DIP gap to the list, the list itself, and all remaining blank space. Capture these bounds before the current empty-queue early return so both empty and populated queues expose the same full-height destination at a given viewport size. Do not derive height solely from the visible rows or the union of rendered cards.

Use the same rectangle for painting, Guiding/Ready hit testing, and drop acceptance. The entire list, its scrollbar, and the inter-card gap are valid targets. Back, footer, status bar, and exterior margins are excluded; they remain visible. A drag entering over one of those excluded regions still reveals workspace guidance immediately.

Normalize spacing locally in Batch DOCX using existing spacing roles:

| Geometry | Logical size |
| --- | --- |
| Left and right workspace margins | 12 DIP |
| Back-row bottom to workspace top | 12 DIP |
| Workspace bottom to footer top | 12 DIP |
| Toolbar-to-list gap | 8 DIP |
| Toolbar and list inner padding | 12 DIP |
| Overlay safe content inset | 12 DIP |
| Overlay corner radius / inset outline | 8 DIP / 1 DIP |
| Icon size / icon-to-text gap | 20 DIP / 8 DIP |

Count each outer margin once. Reconcile the explicit `add_space` calls with parent item spacing rather than stacking both and accidentally doubling a gap. Adjust only Batch DOCX placement; do not globally retune shared theme tokens or other tabs. The idle toolbar stays a single row, and the queue uses the remaining workspace height after these measurements.

Paint a clipped overlay above the whole workspace without reserving new layout height. While visible, conceal and disable both toolbar controls and tree interactions, including scrollbars and output/detail actions, before processing their pointer or keyboard interaction. Preserve their allocated geometry, queue selection/results, scroll position, and keyboard focus for restoration. Modal surfaces remain above the overlay and suppress it entirely.

- Composite an opaque base with the active theme accent so neither toolbar buttons, list rows, connectors, nor scrollbars show through. Light mode uses white with a pale accent tint (6% Guiding, 12% Ready); Dark mode uses the opaque card color (5% Guiding, 14% Ready). Recover the unmultiplied card color before making it opaque so Image-mode surface alpha cannot darken the fill. Include the blank gap between cards in that same continuous surface.
- Outside the workspace, use a subdued tint and dashed accent outline; inside it, strengthen the tint and use a solid outline. This border belongs only to the transient drop target. The screenshot's green annotation is not a requested fixed green accent.
- Draw the Ready fill and inside stroke in one rounded rectangle so they share the same outer edge and pixel rounding. For Guiding, use the same pixel-rounded bounds as the fill, inset the dashed stroke centerline by half its width and reduce its corner radius by the same amount to follow the fill silhouette.
- Center one horizontal group in the entire workspace: the supplied `file-upload` SVG at 20 DIP, an 8 DIP gap, and body-sized instruction text. Keep it inside the 12 DIP safe inset and use existing theme foreground/accent roles.
- Render the first guidance frame immediately. No title, subtitle, shadow, pulse, or scale effect is introduced. After a drop or cancellation, restore the existing toolbar and tree with the same geometry and retained scroll position.

Alternative rejected: restricting the overlay to the toolbar makes the large list area unusable for drops. A full-window overlay would cover Back and footer. A separate upload panel would consume workspace height or cause layout jumps.

### 3. Obtain a reliable drag position before workspace hit testing

Keep native event normalization in the desktop input boundary and expose current client-area logical coordinates to the shared batch interaction. Convert physical/global positions using the actual window client origin and current display scale. Fresh drop coordinates take precedence over any last hover position.

Use backend pointer events when they are current during the drag. On paths such as Windows native drag where they are absent, provide a small safe cursor-position adapter and request bounded repaints only while a drag is active so Guiding/Ready can update without normal mouse events. Sample the native position again on the drop event before forwarding it. The same normalization must cover wgpu, software, and glow. A minimal platform-scoped safe wrapper dependency is acceptable if needed; preserve `#![forbid(unsafe_code)]` and avoid adding raw native calls to workspace code.

Unknown or stale coordinates must fail closed for acceptance while still permitting window-entry guidance. This is an error fallback, not an acceptable replacement for normal native drag support: real file-manager verification must demonstrate accurate positions inside and outside the workspace on Windows and Linux. Native event gaps are explicit implementation work, not a reason to broaden the drop target.

Alternative rejected: using `latest_pos` without freshness information can import files dropped outside the workspace after a prior visit inside it. Synthetic egui input alone cannot prove native pointer delivery works.

### 4. Preserve native Wayland through the existing data device

The user explicitly chose native Wayland support during implementation, rather than an X11/XWayland preference. The current winit 0.30 integration does not forward Wayland file drops. Patch the existing `smithay-clipboard` 0.7.3 dependency in `vendor/smithay-clipboard`, excluded from workspace membership, and retain its upstream MIT license and provenance. Reuse its existing data device and connection instead of binding a competing data device. The narrow patch fills previously empty drag handlers and exposes an optional process-local callback. Clipboard and primary selection handlers remain unchanged.

Forward native surface-local motion and leave events through the existing repaint-aware application event channel. Send a distinct drop-start notification with a transfer identifier and final surface coordinates before requesting `text/uri-list` data. Capture workspace eligibility then, and receive the bounded payload nonblockingly on the clipboard event queue. The queue owns the transfer so it cannot outlive the foreign display. Parse local file URLs, including percent encoding, and ignore remote/non-file URLs and comments. Forward Copy only; never request Move or delete source documents. This path works in the shared wgpu/software runner and the existing eframe glow clipboard integration without changing backend selection.

For X11 and Windows, sample the current native pointer while a file offer or drop is present; convert physical global coordinates using the viewport's client origin and display scale. The X11 adapter uses safe `x11rb` calls, while Windows uses the safe `mouse_position` wrapper. Never sample X11 when the viewport has no global origin, as on native Wayland.

Alternative rejected: globally preferring XWayland would change the user's backend choice. A second independent Wayland data device could compete with clipboard handling.

### 5. Share existing import semantics and centralize guards

Only pass local filesystem paths from accepted native drops into `add_files`. Keep its recursive discovery, source roots, duplicate handling, existing empty-folder/scan-error feedback, and new-item selection. Ignore non-DOCX files under existing rules. Do not infer support for other formats from the shorter picker label; retain the DOCX picker filter.

Consume each frame's native dropped-file batch even when rejecting it so later frames, modal closure, or tab changes cannot replay it. Do not also enqueue the same paths through `Event::Paths`. Native multi-file events belonging to one drop must all use the same validated location. Check active Batch DOCX, run/stopping state, and the shell's modal/blocking guards consistently for both overlay presentation and acceptance.

Alternative rejected: separate folder/drop scanning would risk different duplicate behavior or output roots.

## Risks / Trade-offs

- Native drag coordinates may differ by platform and rendering path -> normalize at the input boundary, add safe position support where needed, and test with real file managers as well as synthetic frames. Never reuse a stale inside-workspace position.
- Image-mode surface opacity could reveal controls or rows underneath -> composite the complete workspace overlay over an opaque theme-appropriate base while retaining adaptive accent and readable text.
- Native drag leave/drop events may arrive in different orders -> clear state explicitly, process drops independently of hover presence, and test outside-drop, cancellation, and repeat-frame cases.
- Existing tests locate the old button label or assert idle guidance is absent -> update labels and preserve idle absence assertions, adding targeted drag-state cases rather than weakening them.
- Parent item spacing or the empty-queue early return could produce uneven gaps or a short drop target -> measure the complete workspace before branching, count padding once, and assert 12/8/12 DIP spacing for empty and populated layouts.
- Folder scanning remains synchronous under the existing import path -> preserve current behavior in this change; changing scan scheduling is separate work.

## Migration Plan

No persisted data migration is required. Ship the icon registration, normalized input, overlay, and acceptance logic together, with updated behavior specs and tests. Rollback restores the previous toolbar/input behavior and removes the temporary overlay integration; existing queue state, settings, and source/output files require no migration.
