# Proposal

## Why

Scrollbars outside the **Equation Canvas** and **LaTeX source** box currently use thicker `8px` handles painted in flat `text_primary` with no hover or drag color transition, creating visual inconsistency across desktop views. In addition, the **Settings** and **About** tabs share an implicit default `ScrollArea` ID, causing **About** to inherit **Settings**'s overflow state and briefly flash then animate away an unneeded scrollbar when opened after visiting **Settings** and clicking **Back**.

## What Changes

- Unify all visible desktop scrollbars (**Settings** outer scroll, **About** outer scroll, **Batch DOCX** file/tree list, **Palette Shortcuts** list, and the inline `\command` suggestions popup) with the **Equation Canvas** scrollbar style: `6px` thickness, `10px` inner content gap, `extreme_bg` track, muted neutral idle handle (`scroll_inactive`), accent color on hover (`scroll_hover`), and active caret/accent tone while dragging (`scroll_active`), while keeping the editor palette scrollbar-free.
- Isolate scrollbar `egui::Visuals` styling from inner `ScrollArea` widget content so buttons, labels, and controls inside scrollable tabs retain standard theme text/icon colors.
- Assign distinct persistent `id_salt` identifiers to the **Settings**, **About**, and **Batch DOCX** scroll areas so navigating **Settings** -> **Back** -> **About** starts **About** with its own scroll state and hides the scrollbar from frame 1 whenever content fits.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-ui-theme`: Unify all non-palette desktop scrollbars to match Equation Canvas geometry (`6px` width, `10px` inner gap) and interactive handle color transitions (idle, hover, active), and isolate per-tab scroll state so short tabs never flash/animate a scrollbar inherited from another tab.
- `desktop-custom-shortcuts`: Update the **Palette Shortcuts** scrollbar width requirement scenario from `8` logical pixels to `6` logical pixels to match the unified Equation Canvas scrollbar style.

## Impact

- Desktop theme & scroll helpers: `desktop/src/theme.rs`, `desktop/src/ui/scroll.rs`
- Desktop views using `ScrollArea`: `desktop/src/app/canvas.rs`, `desktop/src/app/settings_ui.rs`, `desktop/src/app/about_ui.rs`, `desktop/src/app/batch_ui.rs`, `desktop/src/app/shortcuts_ui.rs`, `desktop/src/app/keyboard.rs`
- Desktop UI layout & theme tests: `desktop/src/app/tests/layout_theme_tests.rs`, `desktop/src/app/tests/shortcut_tests.rs`, `desktop/src/theme.rs`
