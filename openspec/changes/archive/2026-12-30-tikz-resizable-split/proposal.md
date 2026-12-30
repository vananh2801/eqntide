# Proposal

## Why

The desktop TikZ workspace currently locks the code and preview panes to a fixed 48% / 52% split, which cramps long TikZ source lines when authoring and restricts the preview canvas when inspecting complex diagrams. Users also need a fast, keyboard-accessible, low-overhead way to adjust column proportions without adding visual clutter between the two cards, while keeping both pane headers readable and uncluttered even at narrow widths.

## What Changes

- **Adjustable TikZ column split (`Column scale`) in the TikZ footer**:
  - Replace the fixed 48%/52% horizontal split with a configurable ratio defaulting to `50/50` (`0.5`) and bounded to `20/80` through `80/20` (`0.2..=0.8`), preserving the clean `SPACE_MD` (`8px`) gap between the two cards (no divider icon between columns).
  - Add a localized `Column scale` control in the TikZ footer bar separated from `Engine` / `DPI` by a vertical group divider on its left and positioned immediately to the left of `Image width` in Office sessions (and after `DPI` + divider in standalone sessions).
  - Reuse the app's Krita-style `level_drag_value` control (`ZoneKind::Footer` keyboard-navigable) with `5%` steps (`20/80`..`80/20`) for mouse drag, hover wheel, and keyboard arrow keys, plus click / `Enter` direct numeric entry (matching `Image width` click-to-edit behavior, accepting formats such as `35`, `35%`, or `35/65`).
- **Lightweight two-frame drag preview**:
  - While dragging the `Column scale` control with the primary mouse button, temporarily replace the two heavy TikZ panes with two lightweight Batch-drop-inspired preview frames (accent-tinted surface, rounded dashed border, centered pane label and live percentage) so dragging performs zero text reflow, zero syntax scanning, and zero disk I/O; apply the new split ratio and persist once upon drag release.
- **Two-tier responsive TikZ pane headers**:
  - Measure header fit dynamically against actual pane width across all locales (`en`, `vi`, `ru`) and window sizes.
  - Tier 1 (narrow): hide the pane title (`TikZ code` or `Preview`) while keeping full controls.
  - Tier 2 (very narrow): hide button text on icon buttons (`Add CWL`, `Template`, `Preview`) to render icon-only buttons with tooltips preserved, while keeping the preview zoom control (`76px`) full-width.
  - Keep inline `Template` header buttons and empty preview placeholder text cleanly laid out without clipping at `20%` width on `MIN_WINDOW_SIZE`.
- **Compact stale-preview indicator on the Preview button**:
  - Keep the right pane title permanently as `Preview` instead of replacing it with the long `Preview outdated · Ctrl+Enter` string.
  - When the displayed preview is outdated (stale), render a subtle circular accent notification dot (with a card-background cutout ring) at the top-right corner of the `Preview` button in both full and icon-only layouts, and show the localized stale notice + `Ctrl+Enter` hint in the button's hover tooltip.
- **Persisted column split preference (`tikz_split_ratio`)**:
  - Persist `tikz_split_ratio` in `settings.<version>.json` with default `0.5`, clamped to `0.2..=0.8`, participating in per-field fault-tolerant validation, versioned SemVer migration, same-version drift reconciliation, and idle zero-write guarantees.

## Capabilities

### New Capabilities

_(None — all requirements extend existing desktop TikZ and settings persistence capabilities.)_

### Modified Capabilities

- `desktop-tikz-editor`: Add footer `Column scale` split control with lightweight drag preview frames, default 50%/50% split bounded to 20%–80%, two-tier responsive pane headers (keeping zoom full), and a top-right notification dot on the `Preview` button for stale previews instead of replacing the header title.
- `desktop-settings-persistence`: Add `tikz_split_ratio` (`0.2..=0.8`, default `0.5`) to the versioned settings schema with per-field validation, migration, reconciliation, and drag-release / coalesced persistence.

## Impact

- **Desktop TikZ UI**: `apps/desktop/src/app/tikz/` (`view.rs`, `header.rs`, `footer.rs`, `state.rs`, and tests).
- **Desktop Settings & Persistence**: `apps/desktop/src/settings/` (`mod.rs`, `schema.rs`, `tests.rs`) and `apps/desktop/src/app/preferences/`.
- **Localization**: `locales/en/desktop.json`, `locales/vi/desktop.json`, `locales/ru/desktop.json` (new `Column scale` label/tooltip keys; reuse `tikz.preview_stale` for the stale Preview button tooltip).
- **No breaking changes** to CLI, Bridge, Office add-ins, or existing settings files (same-version schema reconciliation adds `tikz_split_ratio: 0.5` cleanly).
