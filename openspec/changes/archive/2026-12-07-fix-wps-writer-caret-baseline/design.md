# Design

## Context

Writer's moveCursorAfterRange resets the pending selection font once. WPS can reconstruct that font on the next arrow movement from the inline object's lowered run. Commit bab4ffc removed broader navigation and post-typing resets. The package comparison supports this explanation, but the failing native run and caret offsets still need measurement.

## Goals / Non-Goals

Keep ordinary keyboard navigation and editing usable at the object boundary. Scope the change to WPS Writer's inline insertion path. Preserve the baseline encoded for rendering the equation.

## Decisions

- Record the selection bounds and pending font immediately after Insert, Left and Right, then inspect the typed letter's range. Capture the equation and suffix ranges in the same story to identify which run supplied the baseline.
- Prefer preparing a normal prose continuation during the successful insertion transaction. Inspect the imported range for an existing continuation run and reuse it where WPS preserves it. WPS edit and toggle already recognize adjacent U+200C. If testing a generated anchor, verify which side of it receives typing after exactly one Left and one Right. Reject a representation that needs an extra keypress.
- If WPS cannot represent the continuation reliably, return to the design before introducing navigation-time correction. The existing ownership contract prohibits global formatting cleanup. A negative font position on its own cannot identify an EqnTide boundary.

## Risks / Trade-offs

- A zero-width character could interfere with adjacent equations, Backspace, Edit or Toggle. Check each affected path and inspect text for duplicate or orphan characters after replacement.
- Host mocks can verify range and formatting writes. Native keyboard input and inspection of the resulting text establish whether WPS actually inherits those properties.
