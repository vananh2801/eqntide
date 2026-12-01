# Design

## Context

See proposal.md for the reported regression. Word's EditInNativeDesktop retains a target range and reads its font size before opening a session, but InsertFlatOpcInline only resets Position, Subscript, and Superscript after selecting the insertion end. WPS InsertEquation sends the current font size; moveCursorAfterRange similarly resets only baseline properties. The shared OLE reset run contains U+200C and position zero without an explicit font size. These are plausible inheritance paths, not confirmation of the exact source of 13pt in the reported host.

This design crosses both host integrations and their different session lifecycles. Existing OLE field-range, paragraph cleanup, sizing, and visibility behavior must remain intact.

## Goals / Non-Goals

Goals: retain host text continuation properties across the asynchronous editor round trip, restore only at the final collapsed caret, and keep equation rendering size independent.

Non-goals: changing document styles, applying a font globally to Flat OPC or batch conversions, preserving raised/lowered prose, supporting every host font attribute, or changing presentation add-ins.

## Decisions

### Capture values in the host before launching the editor

Use a small snapshot of supported font family, size, bold, and italic values associated with the session and source document. Copy scalar values rather than retaining a live Font object that import may mutate. Validate each property independently; omit mixed/undefined values and isolate unsupported host getters/setters. Do not route prose properties through the bridge: rendering font_pt has different semantics.

For a new insertion use the original collapsed selection's typing format. For replacement resolve adjacent plain text within the same paragraph, preceding first and following second; skip equation fields, inline objects, and reset anchors. If no prose exists use valid paragraph text defaults. Never infer prose size from equation preview geometry or the editor's output size.

Alternative: use the saved equation font_pt. Rejected because users may intentionally resize an equation without resizing prose. Capturing the whole Font object is also unsuitable because it may reintroduce equation baseline shifts and host-specific properties.

### Restore after final caret placement

Pass the snapshot through the Word session insertion call and the WPS session result path. Apply it after successful insertion, paragraph cleanup, and the last caret selection, then enforce Position=0, Subscript=false, Superscript=false. Cover successful import even when optional shape lookup is unavailable. Restore only on the collapsed continuation selection; never apply it to the equation or existing following text. Inspect reset-anchor placement so a later selection does not undo the restoration.

Single Toggle TeX captures source text formatting before import and restores it after caret placement. Batch Toggle TeX retains the last successful replacement context and restores it only when the final selection is collapsed; highlighted text is never reformatted. Word also restores the initial unambiguous typing format in toggle cleanup. A global font size in make_reset_run is rejected because it cannot know the host's continuation context and affects unrelated conversion paths.

### Bound state to the session

Word keeps the snapshot local to EditInNativeDesktop. WPS associates it with the current session and originating document, uses the existing FullName-aware document comparison to tolerate fresh WPS wrappers, rejects stale callbacks, and clears it on success, cancellation, failure, and supersession. Integrate with existing cancellation and document checks rather than introducing persistent settings. Never apply formatting to a different active document.

## Risks / Trade-offs

- Host Font APIs differ and mixed selections return sentinels -> validate properties independently and verify Word and WPS manually.
- WPS refresh or subsequent caret selection may override typing formatting -> restore after final selection and verify by typing actual characters, including at paragraph ends.
- Adjacent equation fields can look like text -> exclude full object/field spans and U+200C while searching within the paragraph.
- Mock tests cannot prove host inheritance -> pair behavioral WPS regression tests with real host checks; report unavailable host checks explicitly.

## Migration Plan

No document or protocol migration is required. Ship updated host add-ins through existing installation packaging after validation. Rollback consists of restoring the prior add-ins; existing documents remain usable.

## Follow-up: Persist font inheritance at the equation boundary

The supplied bug_size_v1.docx and bug_size_bold_v1.docx show 72pt source prose but OLE carrier runs containing only a baseline position. Selection.Font restoration fixes immediate typing only; navigating away discards that transient state. The caret's drawn height is not evidence of its typing font.

Persist the captured prose properties on the object carrier itself. WPS patches only generated w:r properties directly before w:object in the returned Flat OPC; it writes explicit rFonts, sz/szCs, b/bCs, and i/iCs without changing the object's payload, dimensions, or baseline. Keep the existing fast baseline package formatter ahead of this patch. Limit matching to a single rPr block so surrounding text runs cannot be consumed. Word applies captured scalar font properties to imported InlineShapes ranges before restoring the collapsed caret. Editor sessions explicitly pass their prose snapshot, while Toggle TeX and batch calls supply their own source context.

Do not add characters or alter existing suffix text or following paragraph marks. Persisting the carrier font provides a document-level inheritance source while the existing caret baseline reset remains in place. Host checks must include left/right navigation before typing and returning from a differently formatted paragraph.

## Follow-up: Word equation rendering size

Host testing confirmed continuation formatting is correct but Word Toggle TeX equations render too small and new Insert at a text-size boundary can use the right-side size. CallBridgeEx previously omitted font_pt entirely, so snippet conversion used the bridge default. Pass a validated source range size through optional CallBridge/CallBridgeEx arguments, including per-formula ranges in batch toggles and bare-LaTeX fallback. New insertion resolves immediate preceding plain text size within the same paragraph, skipping object/field contexts through the existing adjacent-prose resolver. At paragraph start use valid typing size. Bound sizes to the bridge's 1..200pt range. Keep continuation snapshots independent and leave WPS logic unchanged. Rebuild the Word template and verify embedded source after source edits.
