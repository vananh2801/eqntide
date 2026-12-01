# Tasks

## 1. Word continuation formatting

- [x] 1.1 Capture validated scalar font family, size, bold, and italic values before opening the desktop session; resolve replacement context from adjacent prose or paragraph defaults as designed. Verify insertion and editing paths exclude equation fields and reset anchors and never retain live Font objects.
- [x] 1.2 Pass the snapshot to inline insertion and restore it after final collapsed caret placement while normalizing baseline, subscript, and superscript. Verify in Word by typing after the 72pt fraction reproduction, between differently formatted runs, and after editing existing equations; confirm surrounding text is unchanged.
- [x] 1.3 Verify Word cancellation/failure and changing equation size to 24pt do not overwrite the original 72pt continuation format. Record the host version, results, and any unavailable verification in the change's implementation notes.

## 2. WPS continuation formatting

- [x] 2.1 Add validated snapshot capture and adjacent-prose resolution to Writer equation sessions, bound to the originating document and session. Add behavioral tests for undefined/unsupported font properties, preceding/following prose fallback, and paragraph defaults; verify with `npm test --prefix tests/wps`.
- [x] 2.2 Restore continuation formatting after the last successful insertion caret selection, including optional shape-lookup failure, without formatting existing text or changing batch behavior. Add regression tests for 72pt insertion, independent equation size, paragraph-end insertion, and replacement; verify with `npm test --prefix tests/wps`.
- [x] 2.3 Clear snapshots on completion, cancellation, failure, and supersession and reject stale or wrong-document callbacks. Add lifecycle regression tests and verify no formatting leaks into the next session with `npm test --prefix tests/wps`.
- [x] 2.4 Verify actual typed characters in WPS Writer retain size, font family, bold, and italic after insertion and editing, including refresh and reset-anchor boundaries. Record host versions and results alongside Word verification notes; explicitly mark unavailable host checks.

## 3. Integration checks

- [x] 3.1 Review and clean implementation against `.agents/skills/eqntide-precommit/SKILL.md`; verify `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` pass with zero warnings.
- [x] 3.2 Run `npm test --prefix tests/wps` and `openspec validate preserve-inline-equation-caret-formatting --strict`; review the diff to confirm presentation add-ins and global document styles retain existing behavior; batch changes are limited to continuation formatting.

## 4. Follow-up: Toggle TeX and Insert launch

- [x] 4.1 Use the existing FullName-aware document check for Insert sessions and verify a full Insert open/save callback with fresh host wrappers in the WPS regression suite.
- [x] 4.2 Preserve continuation formatting in single and batch Toggle TeX on Word/WPS; verify the WPS entry point conversion callback at 72pt and run all WPS regressions plus mandatory workspace checks.
- [x] 4.3 Verify Insert launches and single/batch Toggle TeX continuation on installed Word/WPS hosts; record host versions and actual typed-character results.

## 5. Follow-up: Caret navigation loses transient formatting

- [x] 5.1 Persist the captured prose font on imported OLE carrier runs in WPS and Word without changing equation geometry or adjacent text; verify WPS XML round-trip tests preserve 72pt, bold/italic, baseline, and existing suffix runs and integration tests assert the imported payload includes the explicit size.
- [x] 5.2 Verify left/right navigation before typing, returning from a 13pt paragraph, and save/reopen in real Word/WPS; record actual typed-character results and host versions.

## 6. Follow-up: Word equation rendering size

- [x] 6.1 Pass source range font size for Word Toggle TeX snippet conversion and prefer left-side text size for new insertion at a boundary; rebuild DOTM, verify embedded source matches BAS, and run mandatory workspace and WPS regression checks.
- [x] 6.2 Verify Word Toggle TeX at 72pt and mixed-size batch conversion, and Insert between 72pt-left/13pt-right text, on the rebuilt template; record host results.
