# Tasks

## 1. Desktop layout

- [x] 1.1 Move Template and zoom to the pane headers and implement zoom steps, drag, scroll and reset.
- [x] 1.2 Simplify engine and DPI selectors, keep Office width after DPI and group Preview or Stop with Save.

## 2. Verification

- [x] 2.1 Cover localized layout, zoom, Template and action behavior and inspect screenshots in both modes.
- [x] 2.2 Run strict change validation and all four workspace checks.

## Verification notes

- Checked the minimum window size in English, Vietnamese and Russian. Captured light and dark Office and standalone views.
- On Windows 10, opened a floating diagram from Word, stepped from 100% to 80%, reset to 100%, opened Template and checked the Preview to Stop transition.
- After cancelling, the sample and a fresh copy reported the same text, picture dimensions, metadata, anchors, coordinates and wrap. Both reported an unsaved state in Word. The original file was left untouched.
- All 13 targeted TikZ tests passed. Workspace checks passed with 1,304 tests and 8 ignored.

## 3. Zoom refinement

- [x] 3.1 Remove the minus and plus buttons and match the main editor’s 10 percentage point zoom steps for drag, wheel and Ctrl+wheel. Verify reset, limits and Office width independence.

On Windows 10, one wheel notch over the new control changed 100% to 110%. Ctrl+wheel over the preview returned to 100%. A drag reached 80% and clicking the percentage reset to 100%. Word image width stayed at 1.56 cm and the test file hash was unchanged after closing the editor. All four checks passed on rerun with four test threads after an initial dialog dispatcher test failure.

- [x] 3.2 Verify the rendered section fonts, set zoom limits to 20% and 400%, and check Windows actions for visible consoles.

Verified both rendered section titles in all three languages. On Windows 10 the Word preview reached 20%, 30%, 400% and reset to 100%. The WPS Writer preview reached 20% and reset to 100%. Window show events recorded no visible consoles during Word Toggle, Edit, Preview (including a compile error), Insert or Save, or WPS Writer Edit, Preview or Insert. All four workspace checks passed with 1,305 tests passed and 8 ignored.
