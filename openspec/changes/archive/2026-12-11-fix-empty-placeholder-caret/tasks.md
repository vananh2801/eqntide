# Tasks

## 1. Contain carets in actual empty placeholders

- [x] 1.1 Resolve active empty slots from rendered placeholder geometry, including the empty root, wrapped rows, and synthetic-child slots; verify startup/loading tests compare the full caret rectangle to the visible placeholder and distinguish literal `□` content.
- [x] 1.2 Share the scaled horizontal inset between caret painting and navigation, and clamp caret width, vertical inset, and minimum height to the slot interior; verify containment and click-to-type behavior for fraction slots, radicals, root indices, scripts, fences, and matrix cells at low/default/high Zoom and fractional display scale.
- [x] 1.3 Add regressions for deleting/cutting all content, clearing LaTeX source, and undo/redo to empty states; verify each returns to the initial contained geometry and keeps synthetic placeholders out of editor content and serialization.

## 2. Use placeholder metrics for standalone math carets

- [x] 2.1 Add desktop-local cached reference measurements using the existing renderer API and effective math style/font attributes; verify their baseline-relative ascent/descent against independently rendered placeholder regions at Display/Text/Script/ScriptScript sizes.
- [x] 2.2 Replace normal math caret height ratios and exterior accent expansion with the placeholder band, retaining current horizontal positions and true row baselines; verify flat-token carets and carets before/after fractions, radicals, scripts, matrices, fences, and accents match the translated reference endpoints.
- [x] 2.3 Retain inward clearance for interior accent bases, remove obsolete geometry helpers/constants, and update their comments; replace conflicting ratio/expansion/baseline-straddling assertions and verify accent, labeled-arrow, canonical-stop, and wrapped-fraction OMML/MTEF roundtrip tests pass with the new reference.

## 3. Verify integration and visual behavior

- [x] 3.1 Run the desktop canvas interaction tests, including horizontal/vertical navigation, zero-hit sibling fallback, selection-edge alignment, output-font independence, and mode-popup placement; verify insertion targets and text-mode/IME behavior remain correct with the new math caret geometry.
- [x] 3.2 Visually inspect startup and an exterior caret beside `\frac{1}{2}` against the supplied examples, plus empty denominator, radical, script, accent, and matrix cases in Light/Dark modes at low/default/high Zoom and fractional display scale; verify actual-slot containment and standalone top/bottom alignment and record the inspected cases or any unavailable environment coverage.
- [x] 3.3 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`, then verify zero warnings/errors with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; also run `openspec validate fix-empty-placeholder-caret --strict` and `git diff --check`.

## 4. Refine proportional caret sizing

- [x] 4.1 Center empty-placeholder carets at 76% of their actual height with a small left gap, and size accent-base row carets from shared rendered content bounds; verify containment, equal endpoints after separate characters, and resizing when tall content is added or removed.
- [x] 4.2 Add regression coverage and inspect software captures for short and tall hat bases, multiple character offsets, nested structural slots, and centered empty placeholders across zoom and DPI.
- [x] 4.3 Rerun formatting, workspace Clippy/tests/rustdoc with warnings denied, strict OpenSpec validation, and whitespace checks; record results.

## 5. Increase accent-base caret height

- [x] 5.1 Increase accent-base row carets to 88% of rendered content height while retaining vertical centering, uniform endpoints across characters, and 76% empty-placeholder carets; verify regression tests and all four required workspace checks.

## Verification record

- Canvas regressions: 68 tests passed, including placeholder containment, typing destinations, history, standalone endpoints, script styles, accent clearance, and OMML/MTEF roundtrips.
- Visual inspection: reviewed 84 software-rendered canvas captures (startup, exterior fraction, empty denominator, empty radical, empty superscript, exterior accent, empty matrix cell; Light/Dark; Zoom 150/200/400%; display scale 100/125%). Carets remain inside actual placeholders and exterior fraction/accent carets stay compact at their row's placeholder band. Native window/GPU output was not exercised.
- Style matching: explicit `mstyle scriptlevel` is currently ignored by the renderer; caret style traversal now follows that existing rendering behavior. Effective script and script-script sizes use separate cached glyph measurements to retain the renderer's rounded bounds.
- Workspace verification: formatting, Clippy with warnings denied, all-target tests (752 passed, 7 pre-existing ignored), and rustdoc with warnings denied passed. Strict OpenSpec validation and whitespace checks passed.
- Refinement verification: 71 canvas tests passed, including centered 76%-height placeholders, equal caret endpoints across separate and multi-character hat bases, growth/shrinkage with tall base content, and local geometry inside nested fraction slots. Generated 108 software captures and reviewed the 36-view startup/short-hat/tall-hat grid across both themes, three zoom levels, and two display scales. Native GPU output was not exercised.
- Refinement workspace verification: formatting, Clippy with warnings denied, all-target tests (755 passed, 7 ignored), rustdoc with warnings denied, strict OpenSpec validation, and whitespace checks passed.
- Accent-height adjustment: accent-base carets now use 88% of rendered content height (6% padding per end); actual empty placeholders retain 76% (12% per end). Formatting, workspace Clippy/tests/rustdoc, strict OpenSpec validation, and whitespace checks passed.
