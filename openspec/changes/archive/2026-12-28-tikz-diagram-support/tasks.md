# Tasks

## 1. Core TikZ Compilation, Template & PNG Metadata (`crates/eqntide`)

- [x] 1.1 Implement `crates/eqntide/src/tikz/` (`mod.rs`, `metadata.rs`, `template.rs`, `analyze.rs`, `compiler.rs`, `compiler/process.rs`) with `TikzEngine` (`pdflatex` default, `xelatex`, `lualatex`), `TikzBackground`, atomic `tikz_template.tex` persistence, smart `\documentclass` wrapping, PNG `iTXt` (`EqnTideTikZ`) read/write + Flat OPC extraction + shape tag codec, UTF-16 `\begin{tikzpicture}` span analysis, and safe `--no-shell-escape` / `openin_any=p` / `openout_any=p` / LuaLaTeX `--safer` / Windows `CREATE_NO_WINDOW` PDF-to-PNG and native DVI/XDV + `dvisvgm` (with `pdftocairo -svg` fallback) SVG compilation with timeout and cancellation; verify with `cargo test -p eqntide tikz`.

## 2. Local HTTP Bridge TikZ API (`crates/eqntide-bridge`)

- [x] 2.1 Extend `crates/eqntide-bridge` (`protocol.rs`, `session/`, `artifacts.rs`, `server/`) with `kind: "tikz"` session open/update/wait support (accepting pre-compiled PNG bytes on save and initial preview extraction on open), plus authenticated `POST /tikz/compile`, `POST /tikz/extract`, and `POST /analyze/tikz` routes; verify with `cargo test -p eqntide-bridge`.

## 3. Desktop TikZ Tab & Template Modal (`apps/desktop`)

- [x] 3.1 Add `AppTab::Tikz`, status bar navigation icon (`geometry.svg`), `apps/desktop/src/app/tikz/` (recessed split Code/Preview view with bounded scrollbars, free drag-to-pan + double-click recenter + pointer-anchored `Ctrl+Wheel` zoom, `O(1)` cached checkerboard, guarded tooltips, mutually exclusive Preview vs. concise deduplicated error log, clean status bar, explicit `Preview` (`eye.svg`) / `Stop`, shell-style footer with `Engine`, `DPI`, `Zoom` via `ZoomWriter`, `Template` (`template.svg`) modal, and `Save & Return` / standalone `Save PNG` / `Save SVG` / `Save .tex`), persisted TikZ settings, `En`/`Vi`/`Ru` localization, and Office TikZ session wiring without desktop PNG drop; verify with `cargo test -p eqntide-desktop` including minimum-window (`1058 x 570`) `En`/`Vi` layout, drag-pan, zoom, and error-view tests.

## 4. Office & WPS Add-ins (`addins/`)

- [x] 4.1 Update WPS Writer (`addins/wps-docs/`) and WPS Presentation (`addins/wps-slides/`) ribbons, dedicated TikZ icons (`photo-plus`, `photo-edit`, `photo-code`), i18n, and scripts with `GroupTikz` (`Insert TikZ Image`, `Edit TikZ Image`, `Toggle TikZ`), PNG insertion with physical point sizing and `AlternativeText` tagging, double-click (WPS Writer) / Edit (both) round-tripping, and `Toggle TikZ`; verify with `node scripts/checks/check_addin_scripts.js` and `npm test --prefix tests/wps`.
- [x] 4.2 Update Word (`addins/word/`) and PowerPoint (`addins/powerpoint/`) VBA modules, shared helpers (`addins/shared/`), builders (`build_dotm.py`, `build_ppam.py`), dedicated TikZ icons (`photo-plus`, `photo-edit`, `photo-code`), and rebuilt `EqnTide.dotm` / `EqnTide.ppam` with `EqnTideTikzGroup` (`Insert TikZ Image`, `Edit TikZ Image`, `Toggle TikZ`), PNG insertion with physical sizing + `AlternativeText` / PowerPoint `Tags`, double-click + Edit round-tripping, and `Toggle TikZ`; verify with `python3 addins/word/build_dotm.py`, `python3 addins/powerpoint/build_ppam.py`, and `python3 -m unittest discover -s tests/python -p "test_*.py"`.

## 5. End-to-End Integration & Pre-Commit Verification

- [x] 5.1 Run full workspace pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`), Python/WPS add-in suites, and an end-to-end live TeX Live compile + PNG `iTXt` + native SVG round-trip verification.
