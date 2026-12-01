# Proposal

## Why

After inserting an inline equation from EqnTide into Word or WPS Writer, continued typing can lose the original text size: the reported reproduction starts with `Tìm ` at 72pt and returns to 13pt after saving `\dfrac{1}{2}`. Both host integrations reset baseline formatting after insertion but do not restore the original typing font size.

## What Changes

- Capture the host's text continuation formatting before opening an inline equation editing session.
- Restore supported text font family, size, bold, and italic at the caret after successful insertion or replacement, while keeping baseline position normal and subscript/superscript off.
- Persist prose font properties on the OLE carrier run so navigation back to the equation retains the intended typing format.
- Keep continuation formatting independent of equation rendering size, including when the user changes equation size in the editor.
- Keep existing surrounding text and paragraph formatting intact and clear captured state on cancellation, failure, or session replacement.
- Preserve continuation font after single and batch Toggle TeX in both directions.
- Keep Insert Equation working when WPS returns fresh document wrappers.
- Add regression coverage and host verification for insertion at paragraph ends, insertion between text, and editing an existing equation.

## Capabilities

### New Capabilities

- `office-inline-equation-formatting`: Word and WPS Writer text continuation formatting across desktop inline equation sessions.

### Modified Capabilities

None.

## Impact

Primarily `word-template/EqnTide.bas`, `wps-addin/main.js`, and the WPS insertion regression suite. Review the generated Flat OPC reset anchor interaction without imposing a global font on document conversion. No bridge protocol changes or new dependencies are expected. PowerPoint, WPS Slides, and disk document upgrades are outside this change.
