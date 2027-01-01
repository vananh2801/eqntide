# Tasks

## 1. Establish conversion and LaTeX baselines

- [x] 1.1 Define a fixture inventory with input, provider, version, options, expected math and layout for each positive scenario. Verify every documented form has a case and record the reference procedure in `docs/TESTING.md`.
- [x] 1.2 Build a test-only reference runner for trusted examples in separate TeX documents. Check that package conflicts stay isolated, missing dependencies are reported and the ordinary suite runs without TeX.
- [x] 1.3 Build a reusable matrix covering all 12 directed conversions between LaTeX, OMML, MathType OLE and EMF with MTEF, including return trips. Verify it detects a changed exponent, a lost gap and a changed font style using existing formulas.
- [x] 1.4 Add independent body and drawing checks for OLE and EMF. Verify paired payload equality, readable MTEF without TeX source, and detection of clipped accents or missing glyphs at multiple sizes.

## 2. School quantities and units

- [x] 2.1 Add bounded package argument parsing and shared command metadata. Test nested options, incomplete groups, unsupported keys, size limits and unchanged core commands including `\div`.
- [x] 2.2 Implement `\num` and `\ang` with decimal markers, exponents, significant zeros, uncertainties and angle components. Compare the specified cases to `siunitx` and run the conversion matrix.
- [x] 2.3 Implement named and literal unit factors, prefixes, products, powers, slash and reciprocal forms in `\unit` and `\si`. Verify the unit inventory, case distinctions and unaffected ordinary identifiers in all formats.
- [x] 2.4 Support `\qty`, `\SI`, `per-mode=symbol` and `output-decimal-marker`. Verify value spacing, temperature versus angle, scope boundaries and canonical output against references and the matrix.
- [x] 2.5 Verify unit edits and source recovery through OMML, MathType and EMF. Test exact representable source, stale source, absent source, Vietnamese text, repeated serialization and unaffected neighboring scopes.
- [x] 2.6 Audit standalone, snippet, Flat OPC and DOCX picture paths. Require matching readable MTEF on supported physics exports and test encoding failure, invalid EMF and unchanged unrelated image rendering.
- [x] 2.7 Document the supported SI syntax and options in the user guide. Reparse every documented example and verify the documented fallback for OMML and comment-free MathType.

## 3. Mechanics, fields and derivatives

- [x] 3.1 Implement `\vb`, `\vb*` and `\bm` with the correct vector styles. Compare Latin and Greek cases with package output and run the matrix alongside `\vec`, `\dot` and `\ddot`.
- [x] 3.2 Implement `\grad`, `\divergence`, `\curl`, `\abs`, `\norm` and `\quantity(...)`. Check grouped arguments, dot versus cross, division and ambiguous `\qty` diagnostics against fixtures.
- [x] 3.3 Add `\dd`, `\dv` and `\pdv` including derivative orders and mixed partials. Verify editable numerator and denominator structure, upright differentials and the full conversion matrix.
- [x] 3.4 Document the Equation command conventions and package dependencies. Compile the matching reference examples and verify regenerated LaTeX from OMML parses without the original macros.

## 4. Quantum states and nuclear equations

- [x] 4.1 Implement the specified `physics` and `braket` forms. Test both argument conventions, nested bars, expectation values, commutators, tall expressions and preservation of following terms against separate package references.
- [x] 4.2 Normalize empty-base scripts, `\prescript` and supported `\ce` isotope expressions. Compare upper and lower left slots, element style and following operators in all formats.
- [x] 4.3 Add the bounded nuclear reaction subset. Verify the uranium decay example against `mhchem`, and confirm malformed or unsupported chemistry yields an actionable diagnostic.
- [x] 4.4 Run the matrix with and without source comments for every advanced form. Document tested forms and exclusions and verify examples remain editable after changes to operands and isotope numbers.

## 5. Desktop editing and keyboard input

- [x] 5.1 Connect the shared inventory to source and canvas suggestions. Test nested unit completion, case, optional order slots, existing arguments, Ctrl+Arrow navigation and reserved pin shortcuts.
- [x] 5.2 Align validation and source synchronization for typed, pasted and edited physics expressions. Test missing units, correction, undo, redo and unchanged committed math on invalid input.
- [x] 5.3 Keep the existing palette and shortcut assignments unchanged. Check the 525 entries in both icon styles.
- [x] 5.4 Document keyboard completion and verify each physics command has a conversion fixture for its provider.

## 6. TikZ suggestions

- [x] 6.1 Extend completion vocabulary for the specified packages and reuse shared metadata where signatures agree. Test loaded and unloaded packages, duplicates, nested unit names and existing suggestions.
- [x] 6.2 Respect user definitions and conflicting providers for `\qty`, `\div` and `\braket`. Test literal acceptance, correct argument frames, template changes, undo and preservation of filled arguments.
- [x] 6.3 Document the difference between TikZ suggestions and native Equation support. Verify accepting a completion leaves the preamble unchanged, creates no drawing and starts no compile.

## 7. Cross-application verification

- [x] 7.1 Run the full fixture set and actual package comparisons. Record provider versions, per-form results, missing tools and any mismatches. Verify every advertised form passes all 12 routes and visual checks.
- [x] 7.2 Exercise mixed Vietnamese worksheets through desktop and CLI DOCX batch conversion. Verify equation counts, editable output, preserved text, paired previews and retention of unsupported originals.
- [x] 7.3 Exercise Insert Equation, Edit Equation and Toggle LaTeX through the bridge and native Office integrations using independent Word and MathType samples. Verify external edits win over stale source and record application versions and outcomes.
- [x] 7.4 Follow the repository precommit workflow and verify formatting, workspace Clippy, all-target tests and warning-free documentation. Run `openspec validate expand-physics-support --strict` and confirm no outstanding errors.
- [x] 7.5 Normalize existing and new aliases on equation commit, LaTeX export and MTEF write and read. Verify mixed expressions, legacy source, stale records and editable conversions.

## 8. Integrate with existing Equation and TikZ behavior

- [x] 8.1 Preserve verified canvas source for typed and pasted expressions including partial edits, alias normalization and undo.
- [x] 8.2 Restore general EMF vector fallback while preserving editable exports.
- [x] 8.3 Register package commands directly in `catalog!`, derive completion and TikZ signatures from it and use the native scanner and existing canvas insertion flow. Verify mixed inputs, canonical export and undo.
- [x] 8.4 Provide primary completions in Equation and keep alias input and literal TikZ forms.
- [x] 8.5 Localize new suggestion labels in English, Vietnamese and Russian.
- [x] 8.6 Resolve local TikZ signatures ahead of imported CWL and package defaults.
- [x] 8.7 Verify revised behavior, documentation and workspace gates.

## 9. Restore Equation alias suggestions

- [x] 9.1 Offer aliases in source and canvas completion, retain unit context and verify that canonical export stays unchanged.

## 10. Default TikZ alias support

- [x] 10.1 Load optional providers, resolve command conflicts and align completion with the built-in template.
- [x] 10.2 Protect user and package commands in the compatibility preamble and verify mixed TeX, standalone export and ordinary diagrams.
- [x] 10.3 Document the defaults and verify the workspace and OpenSpec.
