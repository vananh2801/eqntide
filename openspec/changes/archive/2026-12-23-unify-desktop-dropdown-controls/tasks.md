# Tasks

## 1. Shared controls

- [x] 1.1 Include both supplied SVG files in the change and register `caret-down` and `caret-up` via `include_str!` in `apps/desktop/src/ui/icons.rs`. Test distinct, visible rendering at standard and high DPI.
- [x] 1.2 Add both names to `DESKTOP_ICONS` in `scripts/assets/render_icons.py` and update the expected count in `tests/python/test_icons.py` from 32 to 34. Run `python3 scripts/assets/render_icons.py --check` and verify 34 desktop SVGs and 4 Ribbon icons. Confirm `python3 -m unittest discover -s tests/python -p 'test_icons.py'` passes, including the exact source inventory check.
- [x] 1.3 Update the Tabler description in `NOTICE` to cover outline and filled icons. Review the diff to confirm the license reference, Ribbon PNGs and manifest remain unchanged.
- [x] 1.4 Add shared caret and selector helpers. Test a single centered 16px icon in a 30px trailing square, stable label padding, disabled behavior and a 6px popup gap.

## 2. Integrate the five dropdowns

- [x] 2.1 Migrate Batch Target and Size. Test full-field clicks, upward placement, unchanged 185px and 85px widths, selection persistence and disabled controls during conversion.
- [x] 2.2 Migrate the shortcut category filter. Test scrolling, selection, tooltips and Escape dismissal without changing the filter.
- [x] 2.3 Migrate the Matrix fence selector. Test keyboard navigation, selection and Escape closing the list while keeping the dialog open.
- [x] 2.4 Bind the Save segment to format menu visibility. Update Save and shell layout tests to verify both caret states, independent actions, focus restoration and unchanged Office Save.

## 3. Integration checks

- [x] 3.1 Check all five controls in Light and Dark at minimum window size with translated labels. Verify unchanged colors, popup and row corners, spacing, no overlap, and carets pointing toward the actual list even when it flips above the trigger. Verify caret reset after selection, Escape and outside clicks.
- [x] 3.2 Run the four workspace checks in eqntide-precommit and verify formatting, Clippy, tests and documentation pass without warnings.
- [x] 3.3 Verify `python3 -m py_compile scripts/assets/render_icons.py tests/python/test_icons.py` and `python3 -m unittest discover -s tests/python -p 'test_*.py'` both pass.
