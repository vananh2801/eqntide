# Tasks

## 1. P9 — Accent and vector layout comparison against LaTeX

- [x] 1.1 Append the missing P9 accent/vector expressions (`\vec{\omega}`, `\overleftrightarrow{AB}`, `\tilde{x}`, `\widetilde{ABC}`, `\bar{x}`, `\overline{AB}`, `\hat{x}^2`, `\dot{\vec{r}}`) to `crates/eqntide/tests/physics/forms.tsv` and verify `cargo test -p eqntide --test physics` passes offline (12-way conversion matrix, source-free OLE/EMF recovery, and drawing bounds).
- [x] 1.2 Generate and visually inspect side-by-side `pdflatex` vs EqnTide comparison pages via `cargo test -p eqntide --test physics -- --ignored --nocapture` for all 15 P9 expressions against the P4 hat benchmark, recording any concrete layout discrepancies.
- [x] 1.3 Apply evidence-driven layout fixes in `crates/eqntide/src/render/layout/` (only where visual inspection shows defects in arrows, dots, tildes, overbars, scripted accents, or stacked `\dot{\vec{r}}`), add geometry regression tests in `embellish.rs` / `script.rs`, re-verify the `pdflatex` comparison PDF, and document P9 package comparison observations in `docs/TESTING.md`.

## 2. P10 — Desktop canvas selection, caret, underline, and hit-testing QA

- [x] 2.1 Add automated desktop tests in `apps/desktop/src/app/tests/` covering partial/full selection, caret `|`, active-region underline, child-to-parent slot navigation, and click-to-caret hit-testing for accented fractions (`\frac{\hat{x}}{\widehat{AB}}`), scripted accents (`\vec{F}_{12}`, `\hat{x}^2`), wide accents (`\widehat{ABC}`, `\overrightarrow{AB}`), and nested accents (`\dot{\vec{r}}`) across zoom levels (`100%`, `150%`, `200%`, `300%`) and display scales (`1.0x`, `1.25x`, `1.5x`, `2.0x`), verifying `cargo test -p eqntide-desktop --locked` passes.
- [x] 2.2 Inspect real rendered desktop canvas screenshots on Linux across multiple zoom levels (including `100%`, `150%`, `200%`, `300%`) and on the Windows 10 VM across DPI scales (`100%`, `125%`, `150%`), fixing any observed selection, caret, underline, or hit-test misalignment with regression tests and documenting results in `docs/TESTING.md`.

## 3. P11 — Native Word and MathType verification on Windows 10 VM

- [x] 3.1 Build a DOCX worksheet copy in `~/Public` (`Z:\` in the Windows 10 VM) containing rows `95–120` (26 samples) plus the newly added P9 rows, and verify the CLI converts the worksheet cleanly between OMML and MathType OLE/EMF before VM testing.
- [x] 3.2 Run native Microsoft Word + MathType verification on the Windows 10 VM: open, edit, save, close, and reopen every MathType object, export back to OMML, confirm all equations remain editable in Word, compare before/after images and layout, fix any confirmed codec regressions with offline tests, and record full results and host versions in `docs/TESTING.md`.

## 4. Palette SVG regeneration and pre-commit verification

- [x] 4.1 After P9–P11 layout is frozen, regenerate palette assets with `python3 scripts/assets/generate_palette_icons.py`, verify `python3 scripts/assets/generate_palette_icons.py --check` and `python3 -m unittest tests/python/test_icons.py` pass, review the SVG diff, and visually compare palette icons in the desktop app against canvas rendering.
- [x] 4.2 Run full workspace pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and `cargo test -p eqntide --test export_verification -- --nocapture` visual inspection) with zero warnings.
