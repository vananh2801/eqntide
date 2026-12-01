# Implementation verification

## Automated checks

- Workspace formatting, clippy with warnings denied, all-target tests, and rustdoc with warnings denied passed.
- WPS JavaScript syntax checks and the complete regression suite passed. New coverage exercises scalar snapshots, unsupported and mixed properties, adjacent prose fallback, session cancellation and supersession, wrong-document callbacks, fresh WPS document wrappers, Insert and Toggle TeX callbacks, and 72pt continuation with independently sized equations.
- Persisted XML coverage checks explicit object-run size and font properties, bold/italic, baseline preservation, escaping, surrounding run boundaries, idempotency, and serialization/reload. Integration tests inspect the actual import payload.
- Independently extracted VBA from the rebuilt Word template matches EqnTide.bas exactly after newline normalization, including continuation restoration, OLE font persistence, and explicit source-size requests.
- Word cancellation/failure was reviewed in source: the snapshot is local to EditInNativeDesktop, cancellation exits before import/restoration, and errors exit through the error handler. No extra cancellation/failure test was performed in Word by the agent.

## User acceptance on real hosts

The user tested WPS Writer and Microsoft Word and confirmed the final cases work:

- Caret navigation away from and back to an equation retains the typing size.
- Font size, bold, and italic continue correctly after insertion and editing.
- Toggle TeX preserves continuation formatting and renders equations at the source size.
- Insertion between differently sized text uses the left-side equation size and preserves existing text formatting.
- Saving and reopening preserves the expected behavior.

WPS passed the reported matrix first. Word initially retained two issues: Toggle TeX requests omitted font_pt, and Insert could read the right-side size at a text boundary. Both were corrected and a rebuilt template was supplied; the user subsequently confirmed all remaining cases work. The final retest request also included mixed-size batch Toggle TeX. Host version numbers were not provided; no host versions are inferred here.

## Distribution verification

The first Word test used an outdated EqnTide.dotm because source changes had not yet been rebuilt into the template. Rebuilding the template resolved that discrepancy. The committed DOTM is rebuilt from the final source and verified by independently extracting its embedded VBA. WPS changes use the JavaScript add-in directly. No release was published and no crate version was changed.
