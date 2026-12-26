# Spec Delta

## MODIFIED Requirements

### Requirement: Anchor the picker to its invoking surface
The footer pin SHALL keep upward `RIGHT_BOTTOM` placement. On the Equation canvas, keyboard invocation (`Ctrl+D` or `\pin`) SHALL clip the caret to `formula-scroll` and anchor below/above at `visible_caret.left()` when `<= 44.0` DIP or beside `visible_caret.right() + 6.0` at `visible_caret.center().y` when taller. In `LaTeX source`, it SHALL anchor above or below the clipped active row. Caret-anchored sessions SHALL lock anchor and side and re-clamp on resize without flipping.

#### Scenario: Canvas keyboard invocation
- **WHEN** the user opens pins through \pin or Ctrl+D on the Equation canvas
- **THEN** the picker opens below/above the canvas-viewport-clipped caret for normal carets (`<= 44.0` DIP) or to the right of `visible_caret.center().y` for tall carets (`> 44.0` DIP), preserving existing insertion and cancellation behavior

#### Scenario: Source keyboard invocation
- **WHEN** the user types \pin or presses Ctrl+D in the lower LaTeX box
- **THEN** the picker opens strictly above or below the full active source row (including wrapped, scrolled, and large-font text) without overlapping the typed line

#### Scenario: Return to the footer pin
- **WHEN** the user closes a keyboard picker and then clicks the footer pin
- **THEN** the picker opens above the pin rather than at the previous caret position

#### Scenario: Removing a wide formula keeps a caret-anchored picker in place
- **WHEN** a caret-anchored pinned-formulas picker is open near the right edge of the window with a wide formula and the user removes that formula through confirmation
- **THEN** the picker remains open at its locked anchor and vertical side instead of shifting horizontally or flipping sides after the slot list narrows

#### Scenario: Viewport resize re-clamps a caret-anchored picker without flipping sides
- **WHEN** a caret-anchored pinned-formulas picker is open and the window narrows or shortens around it
- **THEN** the popup re-clamps to remain inside the viewport while preserving its locked above-or-below side
