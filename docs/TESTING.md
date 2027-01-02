# EqnTide Testing & AI Visual Inspection Guide

The product workspace migration's initial checks, boundary inventory, output
comparison method, and local measurements are recorded in
[REFACTOR_BASELINE.md](REFACTOR_BASELINE.md).

Engine Rust integration tests live in `crates/eqntide/tests/`; shared fixtures, Python packaging tests, WPS JavaScript tests, and runners live in root `tests/`. Run the commands below from the repository root:

```text
tests/
├── run_all.sh                      # Full test runner (supports --quick and --visual)
├── run_all.bat                     # Native Windows test runner with the same modes
├── fixtures/
│   ├── bug_toggle_v1.xml           # Word XML fixture for WPS Toggle LaTeX tests
│   └── legacy_preview/             # Legacy .ole / .emf fixtures (older MTEF) for smart conversion and repair
├── python/
│   ├── test_addin_locales.py       # Add-in locale sync and en/vi/ru Ribbon/dialog coverage
│   ├── test_addin_shared.py        # Shared WPS/VBA add-in assets, sync checks, and embedded notices
│   ├── test_build_native.py        # Native CI channel label checks (`build_native.py`)
│   ├── test_frame_pacing.py        # Frame pacing benchmark parser and budget checks
│   ├── test_icons.py               # Desktop/palette SVGs and Word/PowerPoint/WPS Ribbon PNG icons
│   ├── test_idle_benchmark.py      # Desktop idle benchmark summarization and validation checks
│   ├── test_native_conversion_check.py # Native conversion verification helper checks
│   ├── test_native_integration.py  # Installer packaging, WPS Writer/Slides registration, license/notice checks, and Linux service/session tests
│   ├── test_powerpoint_ribbon.py   # EqnTide.ppam contents: PresentationML, VBA streams, Win32 PtrSafe, and Ribbon
│   ├── test_release_validation.py  # Tag/version, release notes, source link, and SHA256SUMS validation before publishing
│   ├── test_scroll_replay.py       # Active palette/dropdown scroll replay metrics checks
│   ├── test_tikz_replay.py         # TikZ desktop replay benchmark helper checks
│   ├── test_vba_filetime.py        # FILETIME helper tests for build_dotm.py / build_ppam.py
│   ├── test_windows_dev_scripts.py # Batch modes, failure propagation, and wrapper arguments on Windows CI
│   ├── test_word_ribbon.py         # EqnTide.dotm contents: VBA streams, class modules, and Flat OPC cleanup
│   ├── test_workflow_security.py   # GitHub Actions workflow supply-chain security checks
│   ├── test_workspace_architecture.py # Five-crate dependency graph and license boundary checks
│   └── test_workspace_version.py   # Workspace version inheritance and tag resolution outside Git
└── wps/
    ├── package.json
    ├── entry_scripts.js            # Shipped index.html / progress-page script-order loader
    ├── helpers/                    # Fake clock, failure injection, i18n, and Writer host fixtures
    ├── probe_office_followups.js   # Mocked FU01/FU02 follow-up probes
    ├── test_baseline_ownership.js  # Baseline positioning and suffix formatting ownership (BL01-BL06)
    ├── test_caret_formatting.js    # Font and size continuation around inserted equations
    ├── test_display_toggle.js      # Display/inline equation toggle regressions
    ├── test_entry_scripts.js       # Script load-order and missing/reordered module checks
    ├── test_mutation_recovery.js   # Writer transactional recovery and failure isolation (RB01-RB08)
    ├── test_session_actions.js     # Session generation, retry/backoff, and busy guards (SE01-SE08)
    ├── test_session_lifecycle.js   # Fake clock/XHR session wait and abort lifecycle harness
    ├── test_slides_mutation.js     # Slides staged picture/textbox replacement and recovery
    ├── test_source_validation.js   # Captured-source, batch ID, and text-effect preflight checks (SV01-SV06, CO02)
    ├── test_story_safety.js        # Multi-story isolation across body/header/footer/footnote/frame (ST01-ST05)
    ├── test_tikz.js                # WPS Writer & Presentation TikZ insert/edit/toggle and LaTeX protection
    ├── test_wps_collection_performance.js # Writer object lookup budgets on large documents
    ├── test_wps_insertion.js       # Insert / Edit / Toggle LaTeX / table-cell & MCE XML regressions
    ├── test_wps_ribbon.js          # Ribbon callback dispatch and non-switching selection behavior
    └── test_wps_slides.js          # WPS Presentation (wpp) Insert / Edit / Toggle LaTeX: EMF/PNG, OMML rejection, and slide/clipboard preservation
```

Internal `#[cfg(test)]` unit tests for private functions and structs remain alongside their modules in `crates/` and `apps/`. They run automatically with `cargo test --workspace`.

OMML and DOCX packaging regression suites live alongside their corresponding modules:

| Area | Location | Coverage |
| --- | --- | --- |
| OMML decoder | [`crates/eqntide/src/omml/decode/tests.rs`](../crates/eqntide/src/omml/decode/tests.rs), [`decode/tests/text_style.rs`](../crates/eqntide/src/omml/decode/tests/text_style.rs) | OMML structures, token classification, and normal-text styles and whitespace. |
| OMML encoder | [`crates/eqntide/src/omml/encode/tests.rs`](../crates/eqntide/src/omml/encode/tests.rs), [`encode/tests/structural.rs`](../crates/eqntide/src/omml/encode/tests/structural.rs), [`encode/tests/text_style.rs`](../crates/eqntide/src/omml/encode/tests/text_style.rs) | Empty limit arguments, matrix dimensions and bounds, text styles, and font/size application. |
| Flat OPC | [`crates/eqntide/src/docx/flat_opc/tests.rs`](../crates/eqntide/src/docx/flat_opc/tests.rs), [`flat_opc/tests/omml.rs`](../crates/eqntide/src/docx/flat_opc/tests/omml.rs) | OMML packaging and MathType OLE roundtrips through Flat OPC. |
| OLE XML | [`crates/eqntide/src/docx/ole_xml/tests.rs`](../crates/eqntide/src/docx/ole_xml/tests.rs) | `ObjectID` range, VML shape-type identifiers, and references between elements. |
| Conversion service | [`crates/eqntide/src/service/tests.rs`](../crates/eqntide/src/service/tests.rs), [`bridge adapter tests`](../crates/eqntide-bridge/src/compute/tests/omml.rs) | Shared OMML conversion services, text-style preservation, and errors for oversized matrices. |

The full module tree is in [CODING_CONVENTIONS.md](CODING_CONVENTIONS.md#2-workspace-architecture--module-layout). These suites belong to Tier 1 below and are collected automatically by `cargo test --workspace --all-targets`.

---

## Standard Test Workflow

### Run the Test Suite with the Shared Script

```bash
./tests/run_all.sh           # Run all four tiers, including visual exports
./tests/run_all.sh --quick   # Run Rust + Python + Node tests without exporting the full PNG catalog
./tests/run_all.sh --visual  # Export white-background images and list them for AI or manual inspection
```

On Windows, use Command Prompt or PowerShell without Git Bash or WSL:

```bat
py -3 -m pip install -r addins/shared/test-requirements.txt
.\tests\run_all.bat
.\tests\run_all.bat --quick
.\tests\run_all.bat --visual
```

Both runners resolve the repository from their own location and stop at the first failed command. The batch runner uses `py -3`, falling back to `python`; non-visual modes require Python 3.11+, Cargo, Node.js, and npm. It runs `npm ci` when test dependencies are absent. Native batch smoke tests run automatically in the Windows CI Python suite with isolated fake tools and temporary directories.

Add-in setup already has `scripts\install\install-addin.bat`. For the Windows login bridge, use `scripts\install\install-bridge-startup.bat`, which forwards PowerShell switches such as `-Stop` and `-Uninstall`. Linux bridge setup uses `install-bridge-service.sh` and systemd.

---

### Tier 1 — Workspace Unit & Desktop UI Tests

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

Coverage includes:

- Core engine (`crates/eqntide/src/`): XML parsing, MathML AST, codecs, rendering, LaTeX, and transport-independent services.
- Bridge (`crates/eqntide-bridge/`): HTTP, authentication, session lifecycles, host artifacts, and wire conversion adapters.
- CLI (`apps/cli/`): arguments, output streams, file dispatch, and executable-level regressions.
- Editor (`crates/eqntide-editor/`): caret movement, selection, template wrapping, matrix resizing, undo/redo, and command completion.
- Desktop UI (`apps/desktop/`): three-row palette layouts at 1056×560 / 1100×650 / 1440×900, DPI scaling, live LaTeX debouncing, and session dirty-state/save guards.

#### Desktop palette assets

After editing the palette catalog or its SVG builders, regenerate the SVGs and
the embedded SVG source mappings together, then run the same asset check as CI.

```bash
python3 scripts/assets/generate_palette_icons.py
python3 scripts/assets/generate_palette_icons.py --check
```

Generation uses Inkscape with Fontconfig and the fonts in `assets/fonts/` to
convert labels, including Nunito Bold function names, to paths. It uses Pillow
for centering. The generator selects an available SVG renderer and can use
Inkscape for rasterization. The check uses only Python's standard library and
verifies catalog mappings, SVG dimensions and stroke widths, and the checksums
for the SVGs and deterministic source mappings. Desktop icons are rasterized at the current display scale; palette atlases retain at most two category or visible shortcut batches. Office Ribbon and native window icon exports remain PNG/ICO.

For an opt-in release benchmark and full-size software screenshots, use a temporary
output directory. Native capture uses the real wgpu or glow backend and records
compositor-clamped sizes in `captures.json`; it requires a running desktop session.

```bash
EQNTIDE_ICON_BENCH_DIR=/tmp/eqntide-icon-benchmark cargo test -p eqntide-desktop --release --locked icon_rendering_benchmark -- --ignored --nocapture
WINIT_X11_SCALE_FACTOR=1 EQNTIDE_ICON_CAPTURE_BACKEND=wgpu EQNTIDE_ICON_CAPTURE_DIR=/tmp/eqntide-icon-wgpu cargo test -p eqntide-desktop --locked native_icon_capture -- --ignored --nocapture --test-threads=1
```


#### Native desktop idle and caret checks

Use [DESKTOP_IDLE_BENCHMARK.md](DESKTOP_IDLE_BENCHMARK.md) for real-input
production-runner checks, resource accounting, isolation, and matched
before/after comparisons. The uinput/KWin driver is Linux-only; headless egui
tests and native icon captures do not substitute for a Windows idle benchmark.

Record renderer and GPU profile separately. `Native` retains the visuals'
configured caret blink behavior. `VirtualGpu` and `Software` intentionally
disable blinking, animation time, and shadows; a steadily visible focused
caret is expected in those profiles. Check focus loss/restoration, input,
debounce, IME, and undo/redo under the active policy without forcing all
profiles to blink or introducing a frame cap.

The controlled comparison covers Linux KDE Wayland, and matched Windows 10 VM
idle measurements and functional checks (`Software` profile, 125% scale) are
recorded in [DESKTOP_IDLE_BENCHMARK.md](DESKTOP_IDLE_BENCHMARK.md#windows-10-vm-idle-and-functional-verification-2027-01-02).
Native hardware-GPU Windows acceptance and Windows built-in Vietnamese TSF
preedit IME checks remain follow-ups in
[KNOWN_ISSUES.md](KNOWN_ISSUES.md#windows-validation-pending-for-desktop-idle-work-fixes).

#### Batch DOCX file drops

`cargo test -p eqntide-desktop --locked drop` exercises workspace-only acceptance,
current pointer coordinates, asynchronous Wayland payloads, import filtering,
duplicate handling, disabled/modal states, and layout stability. Set
`EQNTIDE_DROP_CAPTURE=1` to retain temporary software-rendered Idle, Guiding, and
Ready screenshots in both themes, Solid/Image backgrounds, and 100%/125% scale.
The test prints the capture directory.

For native verification, drag files and folders from a real file manager over
Back or the footer first: the workspace overlay must appear immediately. Moving
into the toolbar, list, scrollbar, inter-card gap, or empty workspace must change
the instruction to `Release to add files`. Drops over Back, footer, status bar,
or outside margins must leave the queue unchanged. Verify cancellation, repeated
imports, and unchanged clipboard paste behavior on Windows, Linux X11, and native
Wayland using `--software`, `--wgpu`, and `--glow` where available. Native Wayland
uses the existing clipboard data device; the small dependency patch and its
upstream provenance are documented in `vendor/smithay-clipboard/EQNTIDE-PATCH.md`.
Automated egui frames and software captures do not replace this native matrix.

---

### Tier 2 — Cross-Format Conversion Matrix (MathML / OMML / MathType / OLE / EMF / LaTeX / DOCX)

```bash
cargo test -p eqntide --test conversion_matrix --test cross_conversion
```

Checks include:

1. **Format Matrix (`conversion_matrix.rs`)**: Complete roundtrips through `LaTeX ↔ MathML ↔ OMML ↔ MTEF v5 ↔ OLE (CFB) ↔ EMF (EMR_COMMENT) ↔ Flat OPC (ModernOmml & ModernMathtypeOleEmf) ↔ PNG/SVG` using 15 representative equation groups drawn from all 21 palettes.
2. **Legacy Fixtures (`tests/fixtures/legacy_preview/`)**: Decode `angle`, `fraction`, and `system` (`.ole` and `.emf`), verify headerless MTEF repair, and convert to OMML / MathML / LaTeX / PNG / SVG.
3. **DOCX End-to-End**: Generate `.docx` documents containing multiple equations. Run `convert_bytes_with` (**To Modern MathType**, EMF, PNG, `EmbedMode::OmmlFallback`, and `retypeset_modern: true` / `false`) and `convert_bytes_to_omml_with` (**To OMML**, with `math_font`) on documents mixing OMML, legacy OLE, and modern MathType.
4. **Engine snippet service (`convert_snippet`)**: Exercise every pair of `from` (`latex`, `mathml`, `omml`, `flat_opc`, `ole_base64`, `emf_base64`) → `to` (`flat_opc_omml`, `flat_opc_mathtype`, `omml`, `mathml`, `latex`, `emf_base64`, `png_base64`, `picture`, `pptx_omml`). Unsupported structures produce typed service errors; HTTP status `422` and wire aliases are checked by `cargo test -p eqntide-bridge --locked`.

---

### Tier 3 — Office Add-ins (Word `.dotm`, PowerPoint `.ppam` & WPS JS) & Native Packaging

**Python (`tests/python/`):**

```bash
python3 -m unittest discover -s tests/python -p "test_*.py" -v
```

If `olefile` / `oletools` are installed for a different Python interpreter, add the appropriate directory to `PYTHONPATH`; `tests/run_all.sh` detects this path automatically. Install the Word/PowerPoint VBA test dependencies with `pip install -r addins/shared/test-requirements.txt`.

**WPS Add-in Node.js (`tests/wps/`):**

```bash
node scripts/checks/check_addin_scripts.js
npm ci --prefix tests/wps
npm test --prefix tests/wps
```

---

### Tier 4 — Export Images for AI Visual Inspection

By default, `render_preview` generates PNG images with **black text on a transparent background**. This suits insertion into Word/WPS but can be difficult to inspect against a dark background or with AI image tools. To make inspection easier, `crates/eqntide/tests/export_verification.rs` post-processes the PNG palette (`PLTE`, reversing the grayscale palette onto an opaque white background and removing `tRNS`) and exports a separate visual inspection set to `target/test_exports/visual/`.

#### Step 1: Export the Inspection Images

```bash
cargo test -p eqntide --test export_verification -- --nocapture
```

Main outputs:

- `target/test_exports/visual/INDEX.md`: Image paths, dimensions, descriptions, and inspection checklist.
- `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png`: Side-by-side `[Orig]` vs `[via OMML]` vs `[via OLE/MTEF]` comparisons of eight complex equations to reveal layout differences after roundtrip conversion.
- `target/test_exports/visual/15_layout_edge_cases.png`: Layout edge cases, including `\|...\|` delimiters around fractions, three-level nested fractions, scripts on compound expressions such as `f'_0^1`, stacked sum/product limits, long division (`longdiv`), and wide accents (`widehat`/`overbrace`).
- `target/test_exports/visual/01_*.png` .. `13_*.png`: White-background images of six individual samples and seven structure sheets.
- `target/test_exports/visual/catalog/*.png`: Sheets covering every button in all 21 palette groups.

#### Step 2: Inspect the Images with AI

When visual inspection is needed after changes to `crates/eqntide/src/render/`, `crates/eqntide/src/omml/`, `crates/eqntide/src/mtef/`, or `crates/eqntide/src/catalog/`:

1. Open `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png` and `target/test_exports/visual/15_layout_edge_cases.png`, along with relevant sheets in `visual/` or `visual/catalog/`, using an image viewer.
2. Check these five criteria:
   - **Baseline & vertical balance**: Left/right delimiters (`\left\| ... \right\|`, curly braces, and paired delimiters) must have matching heights and be balanced around the math axis, without one side extending higher or lower than the other.
   - **Script & limit placement**: Subscripts, superscripts, `\prescript`, and integral/sum limits must not overlap the symbol body or each other.
   - **Matrices & systems of equations (`cases`)**: Columns must align, and the `{` brace must span the full height of all rows.
   - **Accents, bars & enclosures (`enclose`)**: Widths must fit the content underneath or inside, with no clipped strokes.
   - **Round-trip parity**: The `[Orig]`, `[via OMML]`, and `[via OLE/MTEF]` columns in `14_roundtrip_p1.png` & `14_roundtrip_p2.png` must show equivalent mathematical structures.

### Literal MTEF text cases

[`mtef/encode/text_tests.rs`](../crates/eqntide/src/mtef/encode/text_tests.rs) embeds cases taken from the local sample documents, so the suite never reads `.docx` files. The sources are `text1_mathtype.docx` (14 MathType Toggle TeX objects), `text1.docx` (14 EqnTide EMF objects) and `text2_mathtype.docx` (4 edited objects). The MathType ASCII text runs are copied as CHAR record hex and compared byte for byte with the encoder.

Expected differences between the two writers, compared body-only:

| Case | MathType sample | EqnTide body |
| --- | --- | --- |
| ASCII text, digits, `( ) . , ! + = -` | `TF_TEXT` with original codes | Same records |
| `50%` | `%` stored under the function typeface | `TF_TEXT` `%`; decodes as text |
| Vietnamese letters | Degraded to `?` in body and TeX comment | `TF_TEXT` with the original code points |
| Bold text (`\mathbf`) | Letters as vector, punctuation as function | Letters as vector, punctuation as `TF_TEXT` |
| Source comment | `TeX Input Language` present in OLE and WMF, absent in the edited `text2` objects | Not covered by these body tests |

### TeX Input Language comment (record 102)

[`mtef/comment/tests.rs`](../crates/eqntide/src/mtef/comment/tests.rs) checks the writer against hand-assembled bytes: tag `102`, an MTEF unsigned length covering `TeX Input Language\0<source>\0`, inline for payloads up to 254 bytes and `0xFF` plus a little-endian `u16` from 255 bytes. The comment sits directly after the 12-byte stream header, before font definitions, for both notations.

Unicode handling is deliberately conservative and empirically confirmed against
real **MathType `7.12.2.466`** (`FileVersion 2026.7.1.466`, `DSMT7`) in
**Microsoft Word `16.0.17932.21236`** on Windows 10 (`10.0.19045.6456`). A
disposable five-object probe DOCX tested two manually crafted UTF-8 record 102
objects (`x\text{ Bước 1}` and `\numrange[range-phrase={\text{ đến }}]{1}{2}`
embedded identically in OLE `Equation Native` and EMF `EMR_COMMENT`) alongside
two EqnTide ASCII-only controls (record 102 omitted, UTF-16 body preserved) and
one ASCII record 102 control (`x\text{ Step 1}`):

- **Word initial display (EqnTide EMF preview):** All five objects displayed
  exact Vietnamese glyphs (`x Bước 1`, `1 đến 2`, `x Step 1`).
- **MathType open + save without edit (`Ctrl+S`, `Alt+F4`):** MathType rewrote
  every opened object as `DSMT7` with a paired `WMF` preview (`ole_mtef ==
  wmf_mtef`) and preserved record 102 bytes verbatim as an opaque blob (38-byte
  UTF-8 payload for `x\text{ Bước 1}`, 67-byte UTF-8 payload for
  `\numrange[range-phrase={\text{ đến }}]{1}{2}`, 35-byte ASCII payload for
  `x\text{ Step 1}`; controls without record 102 remained comment-free).
  However, MathType degraded the MTEF body Vietnamese `TF_TEXT` characters
  identically with or without record 102: `U+01B0` (`ư`), `U+1EDB` (`ớ`), and
  `U+1EBF` (`ế`) were replaced with `U+FFFD` (`opts=0x04`, `tf=11`,
  `font_pos=0x6E`), turning `x Bước 1` into `x Bc 1` and `1 đến 2` into
  `1 đn 2` (`U+0111` `đ` survived).
- **MathType open + edit ASCII digit (`1` -> `2`, `Ctrl+S`, `Alt+F4`):**
  MathType dropped record 102 completely (`comments_102 = []` in both OLE and
  WMF) for all edited objects—both UTF-8 probes and the ASCII control—while
  applying the same `U+FFFD` degradation to the Vietnamese body characters
  (`x Bc 2`, `2 đn 2`, `x Step 2`).
- **MathType Word `Toggle TeX` (`MTCommand_TeXToggle`):** MathType decoded the
  raw record 102 bytes using Windows ANSI codepage **CP1252** instead of UTF-8,
  corrupting both UTF-8 probes into CP1252 mojibake in Word
  (`\[x\text{ BÆ°á»›c 1}\]` and
  `\[\numrange[range-phrase={\text{ Ä‘áº¿n }}]{1}{2}\]`). The ASCII control
  roundtripped cleanly (`\[x\text{ Step 1}\]`), and the comment-free controls
  translated the body (`\[x\text{ B}\text{c 1}\]`, `\[1\text{ }\text{n }2\]`)
  without emitting CP1252 mojibake.

Because MathType 7.12 interprets record 102 bytes as Windows ANSI rather than
UTF-8—causing CP1252 mojibake on `Toggle TeX` while still degrading non-ASCII
body characters on GUI save—EqnTide keeps ASCII-only emission in
[`crates/eqntide/src/mtef/comment.rs`](../crates/eqntide/src/mtef/comment.rs). A
non-ASCII, empty, NUL-containing, or oversized source is omitted entirely, never
rewritten, and the MTEF body still carries the exact UTF-16 code points. The
reader continues to accept valid UTF-8 losslessly.

### Source Selection & Fallback Behavior

Every generated MTEF export — Desktop Insert/Edit/standalone EMF, Bridge Flat OPC + preview updates, snippet conversions, and batch DOCX/CLI `convert-mathtype` pipelines — builds one MTEF v5 stream via [`select_tex_source`](../crates/eqntide/src/mtef/comment.rs) and [`build_mtef_with_source`](../crates/eqntide/src/mtef/mod.rs), sharing those exact bytes between the OLE object (`Equation Native`) and any MTEF-bearing preview (`EMR_COMMENT` / WMF):

1. **Write precedence (`select_tex_source`)**:
   - **Committed/verified source first**: If a committed LaTeX source is present, fits MTEF record 102 limits, contains ASCII-only characters without NUL bytes, and parses within limits to a tree matching the encoded body, that committed source is embedded verbatim (preserving explicit group and style boundaries).
   - **Generated fallback**: When no committed source exists (e.g., canvas/palette-only input, OMML-to-MathType conversion, or reopening a previously comment-free object) or when a stale client draft disagrees with the body, `mathml_to_latex` is synthesized, verified against the body, and embedded when ASCII-storable.
   - **Safe omission**: Non-ASCII (including Vietnamese text), empty, oversized (`> 65535` comment payload bytes), or unverified generated strings omit record 102 altogether instead of substituting `?` or corrupting the source; the MTEF body still preserves exact Unicode code points.
   - **Draft isolation**: Pending or invalid desktop LaTeX drafts remain in the draft buffer only and are never serialized or written to MTEF comments.
2. **Read recovery (`try_mtef_to_decoded` / `try_ole_to_decoded` / `flat_opc_to_decoded`)**:
   - **Preview-first + legacy repair + OLE fallback**: Flat OPC and DOCX batch pipelines decode the preview metafile (`EMF`/`WMF`, repairing legacy headerless streams against the paired OLE object when applicable) before falling back to the OLE `Equation Native` stream if the preview lacks or fails MTEF decoding.
   - **Independent source verification**: Any `TeX Input Language` comment is parsed and checked semantically against the chosen MTEF body. Missing, malformed, truncated, oversized, or stale comments yield `verified_source = None` and fall back cleanly to `mathml_to_latex` without blocking reopen, Edit Equation, or Toggle LaTeX.

### Fidelity Matrix Verification Results (Task 4.1)

Executed on Linux across `eqntide`, `eqntide-editor`, `eqntide-bridge`, `eqntide-cli`, and `eqntide-desktop` using automated end-to-end integration tests ([`apps/desktop/src/app/tests/matrix_tests.rs`](../apps/desktop/src/app/tests/matrix_tests.rs), [`crates/eqntide/tests/source_fidelity_matrix.rs`](../crates/eqntide/tests/source_fidelity_matrix.rs)) and captured real MathType v5 binary samples (`text1_mathtype.docx` bytes embedded without runtime `.docx` file reads). Subsequent live Windows testing against MathType `7.12.2.466` (documented under `TeX Input Language comment (record 102)` above) confirmed that MathType decodes record 102 as CP1252 rather than UTF-8, so conservative ASCII-only record 102 emission remains active while MTEF bodies preserve full Vietnamese Unicode.

| Scenario / Input | Observed Source (record 102) | Observed Body (MTEF) | Observed Preview (EMF / WMF) |
| --- | --- | --- | --- |
| Insert explicit ASCII scopes (`\mathit{ABC}`, `\mathrm{kg/m}`, `\mathbf{(c.g.c)}`, `\mathbf{x^2-2x+1=0}`, `\mathbf{a}\mathbf{b}`, `\mathbf{a+b}`, `\mathbf{a}+\mathbf{b}`, `\mathbf{a\mathit{b}c}`, `\triangle ABC \backsim \triangle DEF\text{ (c.g.c)}`) | Preserved verbatim in OLE and returned on Edit reopen & Toggle LaTeX | Canonical MTEF v5 body matching parsed MathML | Vector EMF embeds byte-identical MTEF (`ole_mtef == emf_mtef`) |
| Insert from canvas & palette (`\frac{#?}{#?}` -> `1`, `2`) | Synthesized `\frac{1}{2}` via `select_tex_source` | Canonical fraction body `\frac{1}{2}` | Vector EMF embeds identical MTEF with `\frac{1}{2}` |
| Insert Vietnamese non-ASCII text (`x\text{ (điều kiện 1)}`, `x\text{ Bước 1}`) | Safely omitted (`verified_source = None`); Toggle LaTeX derives equivalent body LaTeX | Exact UTF-16 `TF_TEXT` characters preserved (`điều kiện 1`, `Bước 1`) without `?` loss | Vector EMF carries identical MTEF body and valid geometry |
| Edit Equation + partial canvas edit (`+3`) + undo + invalid draft (`\left(`) | Unaffected `\mathit{ABC}` / `\mathbf{x^2-2x+1=0}` kept; invalid draft excluded & save blocked | Only edited subtree updated; undo restores prior tree | EMF regenerated from updated single MTEF stream |
| Reopen & resave previously comment-free object (`build_mtef` without record 102) | Reopens cleanly (`None` on read); writes verified LaTeX on resave | Existing MTEF body preserved across edit/resave | Resaved EMF and OLE share identical MTEF with record 102 |
| External MathType sample (`text1_mathtype.docx` `\text{(c.g.c)}`) | `read_tex_source` / `try_mtef_to_decoded` recovers `\text{(c.g.c)}` | Literal `TF_TEXT` runs decoded as `\text{(c.g.c)}` | EMF roundtrip embeds identical MTEF bytes |
| External MathType edit (`1 -> 3` comment dropped, stale preview comment) | `verified_source = None`; Toggle LaTeX falls back cleanly to `mathml_to_latex` | Updated `3` body preserved without error | Preview MTEF takes precedence over paired OLE |
| Broken OLE link (preview `\mathbf{B}+3` paired with OLE `\mathit{A}+1`) | Preview verified source `\mathbf{B}+3` wins; stale OLE source never leaks | Preview body `\mathbf{B}+3` wins over OLE body | Preview MTEF decoded first when readable |
| Batch DOCX & CLI (`convert-mathtype`) | Verified existing ASCII comments preserved; OMML ASCII gets generated comment; Vietnamese omits comment | Every object retains canonical/Unicode body | Every EMF carries byte-identical MTEF (`ole_mtef == emf_mtef`) |

## Manual performance workloads

Engine and CLI performance coverage have separate owners:

```bash
cargo test -p eqntide --test perf_benchmark -- --ignored --nocapture
cargo test -p eqntide-cli performance -- --ignored --nocapture
```

Use the same build profile and machine as the baseline. The engine workload
retains the large/mixed 600-equation cases; the CLI workload retains the original
64-file directory batch with 12 equations per file.

## Workspace boundaries and version validation

```bash
cargo check -p eqntide -p eqntide-editor --locked
python3 scripts/checks/check_workspace.py
python3 scripts/packaging/check_release.py
```

The architecture checker uses full Cargo metadata with every feature and target declaration. It follows normal/build dependencies transitively, reports forbidden dependency paths, and excludes dev-only edges. CI runs the headless library check without desktop system packages. Version validation enumerates every workspace member with locked, offline metadata and requires inheritance from root `[workspace.package].version`. Fixture tests cover new members, overrides, invalid metadata, indirect adapter dependencies, and target-specific violations.

Parser, script/prime, extended environment, delimiter, UTF-16, and bare-formula regressions now live under `crates/eqntide/src/latex/tests.rs`. Run them with `cargo test -p eqntide latex::`. Document/snippet contracts remain under `service/tests/`; bridge wire behavior belongs to the bridge package. Codec/layout regression names and matrix/export commands remain unchanged.

Desktop module extraction and queue representation were checked separately with `cargo test -p eqntide-desktop --locked`: both runs collected and passed the same 239 cases. The former canvas/input, batch/settings, and layout/theme files now have subsystem directories. Test helper functions stay in each suite's parent module; tests use the shared `crate::app::tests::helpers` fixture. Worker protocol and file-policy regressions remain under `apps/desktop/src/batch/tests.rs`; persisted/background regressions remain under `settings/tests.rs`.

Shared configuration checks use `cargo test -p eqntide config::` plus the diagnostics override/retention tests. They verify original platform paths, independent field projections, corrupt/unknown settings, and byte-preserving reads. Desktop settings/background and bridge target/session tests exercise the callers. Editor regressions run with `cargo test -p eqntide-editor --locked`; all 28 original cases remain collected in the behavior modules.

## Add-in source modules

### Mutation safety coverage

The `harden-office-addin-mutations` change defines ST (story), BL (baseline),
RB (recovery), SE (session), SV (source validation), CO (compatibility) and FU
(follow-up probe) case IDs. Run `npm test --prefix tests/wps` for the collected
suites, or run `node tests/wps/test_story_safety.js`,
`node tests/wps/test_mutation_recovery.js` and
`node tests/wps/test_session_lifecycle.js` separately.

The story fixture keeps body, headers, footnotes and text frames in independent
buffers, including multiple instances of the same story type. Failure injection
supports errors before or after mutation and successful no-op calls. The fake
clock and controlled XHR support reordered replies, late abort callbacks and
five-minute timeout cases without wall-clock waits.

These harness tests establish fixture behavior. Production ST/BL/RB/SE/SV
regressions are added with their implementation milestones. Package tests verify
shipped VBA and Ribbon contents; they do not execute Word or PowerPoint macros.
Native acceptance requires Word and PowerPoint on Windows and WPS Writer and
Slides on Windows/Linux, using copies of the source fixtures. Record the app
build, OS, case ID, operation, result and evidence for each native run. Missing
hosts stay **untested**, never passed or hidden behind expected failures. FU01
and FU02 record metadata and byte-budget probes for separate follow-up changes.

Story regressions ST01-ST05 now exercise the shipped Writer implementation for
header/body offset collisions, distinct headers sharing a story type, footer,
footnote/endnote and text-frame targets, complete EMBED fields, source-story
continuation and reverse-order batch insertion. Non-main stories require usable
`Duplicate`, `SetRange`, `WholeStory` and `InStory` APIs. If the host cannot retain
that story instance, conversion must stop before deletion rather than rebuilding
a body range. A missing `StoryType` also requires a verified story handle; it
does not imply the main story. Legacy single-story test fixtures explicitly
declare their main-story identity. `helpers/plain_text_document.js` supplies
snapshot serialization only for their uniform plain-text runs, while rich
formatting and multiple stories use `helpers/writer_host.js`.
Native coverage for those APIs remains unverified until the
corresponding host/build is exercised; their presence in mocks is not proof of
native support. Word already derives mutation subranges from target duplicates;
its non-main-story acceptance still requires the native ST01-ST05 procedure.

Baseline ownership tests run with `node tests/wps/test_baseline_ownership.js`.
BL01/BL02 assert that navigation and document events preserve intentional
positive/negative text positioning, ordinary subscript/superscript and dirty
state. BL04 preserves formatting on the existing suffix and paragraph mark
after import. BL06 permits batch caret normalization only at the verified
replacement boundary in the same story. The continuation suite retains BL03
and XML persistence coverage for BL05; native navigation/save/reopen checks at
12pt, 24pt and 72pt remain required before claiming host baseline acceptance.

Writer recovery tests exercise RB01-RB03 and RB06-RB08 using single imports, mixed fonts,
equation carrier fonts and complete paragraph snapshots containing both native
and MathType objects. The shipped transaction code restores only a verified
replacement span in the original story. A restored failure remains failed in
the summary, while other verified batch targets can continue. A failed recovery
stops further mutations and records the failed bounds, reason and detached rich
source in `g_writerRecoveryRequired` for 15 minutes. Only the latest recovery
record is retained; its timer clears the serialized data. Live document wrappers
are released on every exit, and no snapshot XML is logged by the transaction helper. Missing rich XML on a
nonempty source declines replacement before deletion. Recheck the reported
location before attempting further conversion.
Native Word/WPS restoration and Undo/Redo acceptance remain separate from these
mock results and must stay incomplete until exercised on the required hosts.

Presentation recovery runs with `node tests/wps/test_slides_mutation.js` and the
existing Slides suite. It covers staged pictures/textboxes, partial/no-op API
results, metadata verification, rich-text recovery, PNG fallback, layer order,
special-target preflight, cleanup failures and partial batch counts. Required
metadata is verified before deleting the source. Optional selection/refresh
errors do not undo a committed replacement. Word and PPT packages now contain
corresponding story/text snapshots and staged replacements; Python checks their
packaged source contracts but cannot compile or execute VBA in Office.

The consolidated native acceptance checklist and recorded results across all
six host environments are documented in
[`OFFICE_ADDIN_NATIVE_TESTS.md`](OFFICE_ADDIN_NATIVE_TESTS.md).

Session behavior runs with `node tests/wps/test_session_actions.js`. Both hosts
create generations at the Ribbon click, retain their owner until terminal
cleanup, cancel late abandoned opens and settle each wait request once. SE01-SE08
cover supersession, duplicate/late callbacks, owner switching/closing, fresh
wrappers, Save As, pending Toggle busy guards and terminal errors. Native re-entry
and event availability remain untested; package checks verify the VBA guards.

The WPS wait uses `SESSION_WAIT_TIMEOUT_SECONDS = 300`,
`SESSION_WAIT_XHR_TIMEOUT_MS = 315000`, three consecutive transport retries and
250/1000/2000ms backoff. Normal wait timeout does not consume retries. It queries
`GET /session/:id`, requires `status: "ok"` with `state` equal to waiting, ready
or cancelled, and resumes `/wait` for a live session. Snapshot readiness does
not replace the result contract. HTTP errors, invalid JSON/status/identity and
retry exhaustion terminate the action without applying its result. Native Save
after five minutes remains part of the consolidated acceptance run.

Each WPS host ships a self-contained `scripts/` tree and an explicit ordinary-script order in `index.html`. `main.js` only exposes the six global Ribbon callbacks (`OnAddinLoad`, `GetImage`, `OnAction`, `GetLabel`, `GetScreentip`, `GetSupertip`). `tests/wps/entry_scripts.js` derives loading from the shipped page; entry tests reject missing/reordered modules and load the independent Writer progress page. `node scripts/checks/check_addin_scripts.js` syntax-checks every shipped `.js`; `npm test --prefix tests/wps` runs that check and the host behavior/budget regressions. No bundler or host runtime dependency is required.

The Word and PowerPoint Python builders share MS-CFB directory encoding and MS-OVBA project-view helpers under `addins/shared/`. Host-specific references, `ThisDocument`, stream order/tree, and public macro/module names stay in each builder and VBA source. Rebuild both artifacts with the documented Python commands after changing shared helpers; full Python discovery checks the rebuilt VBA/Ribbon/source contents and complete WPS resource trees.


### Source validation and final integration

Run `node tests/wps/test_source_validation.js` for SV01-SV06 and the additional
CO02 text-effect preflight cases. Writer retains source-story ranges and source
signatures from the original click. An anchored Insert uses that range even if
the active selection moves. Changed source content, a deleted target or an
unverifiable owner stops the pending action before destructive replacement.
Initial Writer field-coordinate mapping runs only within the unchanged captured
selection; application never searches for another matching formula.

Slides retains the originating slide and shape plus the original container text
and metadata. Shape IDs are scoped to their original slide and presentation.
Navigating within one deck does not redirect insertion. A same-length text change,
an ambiguously relocated/deleted source or changed metadata cannot authorize replacement of another
identical formula. Preparation failures and conflicts remove staged shapes before
returning; restoration runs only after an owned source mutation actually started.

Both WPS hosts reject missing, duplicate, unexpected and non-string batch IDs.
Native Word/PPT packages contain corresponding captured-source checks and strict
ID ordering for `/convert/snippets`; the ordered `/convert/flat-opc-batch` response
has no ID field and retains its existing count and source checks. Source conflicts
stop the action and preserve earlier commits. Summaries count remaining targets
as skipped/errors, and progress ownership ends on every terminal path.

Presentation text replacement captures legacy fonts, supported Font2 scalar
properties, language/indent values and supported paragraph formatting. Text with
unsupported fills, outlines, glow, reflection, shadow, soft edges, underline styles,
3D effects or multiline bullets is declined before deletion. Missing host APIs
also decline safely. Native verification must establish the actual support on each
application build; these guards do not claim arbitrary rich-text reconstruction.

On uncertain native recovery, Word exports its original Flat OPC as UTF-8 XML;
PPT exports available text/font/paragraph or source metadata as UTF-8 JSON. The
error shows the recovery file path. These files are deliberate recovery output:
keep them until recovery is verified, then delete them. Failed export explicitly
asks for an inspection copy; it does not claim restoration. WPS Slides retains
only the latest detached recovery record in `g_slideRecoveryRequired` for 15
minutes. Inspect/export recovery records from the add-in debugging console if
needed; they contain document data and are never included in automatic logs.

Session/owner native cases, save/reopen, Undo/Redo, and clipboard/visibility
evidence are recorded in [`OFFICE_ADDIN_NATIVE_TESTS.md`](OFFICE_ADDIN_NATIVE_TESTS.md).
Follow-up probe commands, observed mock limitations, and separate acceptance
criteria are recorded in [`OFFICE_ADDIN_FOLLOWUPS.md`](OFFICE_ADDIN_FOLLOWUPS.md).

### Mixed OMML / MathType Toggle LaTeX coverage

The `fix-mixed-omml-table-toggle` change adds regressions so every equation container converts exactly once in Word, WPS Writer, and Rust bulk extraction:

| Area | Command | Coverage |
| --- | --- | --- |
| Rust bulk Flat OPC | `cargo test -p eqntide flat_opc` | `bulk_extract_respects_mtype_alternate_content_fallback_for_omaths_and_inline_shapes`: `Requires="mtype"` resolves to `<mc:Fallback>` for `OMaths` and is not counted as an `InlineShapes` hit, while `Requires="w14"` still prefers `<mc:Choice>`. |
| WPS Writer table cells | `node tests/wps/test_wps_insertion.js`, `node tests/wps/test_mutation_recovery.js` | 2-line and 3-line OMML table cells ending in `\r\u0007` (separate and atomic cell-end markers) and a single-paragraph document: the final line is replaced in place, no source OMML line is left behind, and boundary suffixes stay intact. |
| WPS Writer paragraph XML | `node tests/wps/test_wps_insertion.js` | MCE-aware top-level `<m:oMath>` indexing (nested `<m:oMath>`, `Requires="mtype"` branches) and multi-equation `<m:oMathPara>` replacement that never places `<w:r>` directly under `<m:oMathPara>`. |
| WPS Writer dedup / Phase 2 | `node tests/wps/test_wps_insertion.js` | Deduplication by `[start, sourceEnd]`, duplicate `EMBED` field suppression, full-`sourceEnd` replacement, and Phase 2 selection reconciliation after MathType replacement. |
| Word VBA | `python3 -m unittest tests/python/test_word_ribbon.py` | `ToggleLatexMacro` guards against overlapping `InlineShapes` (Pass 1) and `OMaths` (Pass 2) spans and nested `OMath` ranges. Rebuild `EqnTide.dotm` with `python3 addins/word/build_dotm.py` first. |

Run `node scripts/checks/check_addin_scripts.js` after editing add-in scripts. Native acceptance (Linux WPS Writer and Word on Windows) covers 3-line cell OMML, mixed MathType/OMML with nested and multi-`oMathPara` content, single-paragraph OMML, and `Requires="mtype"` `AlternateContent`; it follows the procedure in [`OFFICE_ADDIN_NATIVE_TESTS.md`](OFFICE_ADDIN_NATIVE_TESTS.md).

## Physics conversion references

Each row of `crates/eqntide/tests/physics/forms.tsv` identifies the provider, original expression including local options, and expected mathematical layout in explicit LaTeX. The reference installation uses siunitx 3.4.14, physics 1.3, bm 1.2g, braket 2006-09-12, mathtools 1.31, amsmath 2.17z and mhchem 4.10 with version 4 syntax.

The package references are [siunitx](https://ctan.org/pkg/siunitx) and [physics](https://ctan.org/pkg/physics). Independent examples cover [legacy and current quantity names](https://tex.stackexchange.com/questions/603217/should-i-use-qty-or-si-for-siunitx), [separate uncertainty and parentheses](https://tex.stackexchange.com/questions/752356/how-to-remove-parentheses-in-siunitx), [unit vectors](https://tex.stackexchange.com/questions/614096/when-using-kpfonts-the-vector-versions-of-i-and-j-dont-behave-nice-with-the-ph), and [vector products in a field equation](https://tex.stackexchange.com/questions/663174/footnote-with-hyperref-in-align-environment-or-reference-to-calculation-step). These examples document usage. The installed packages determine the expected output.

Run `cargo test -p eqntide --test physics` offline. For the separate package check run `cargo test -p eqntide --test physics -- --ignored --nocapture` with pdflatex installed. Only run trusted repository fixtures. Each provider has a separate document. Compare the numbered rows with the expected expression and the EqnTide image for glyphs, case, spacing, baseline, accents, script placement and grouping. Font metrics may differ. Missing tools and TeX errors fail the reference run. The offline check must also recover the equation body without source comments.
Set EQNTIDE_VIEW_REFERENCES=1 to pause after each document and open the printed PDF path before continuing.

### Package comparison results

The reference runner numbers the [fixture rows](../crates/eqntide/tests/physics/forms.tsv) from zero. Each row below passed compilation and side-by-side visual inspection with the package versions above. The offline matrix checks each row on 12 directed routes and return trips. For each form it also checks source-free OLE and EMF payload equality and drawing bounds at 10 and 24 pt. The comparison is structural and visual, with no pixel identity requirement.

| Reference IDs | Provider | Observations |
| --- | --- | --- |
| 0–11, 18–20 | siunitx | Unit case, micro, ohm, reciprocal powers, slash, degree mark and temperature gap matched. |
| 12–17 | siunitx | Decimal commas, significant zeros, exponents, compact uncertainty and angular primes matched. |
| 21–25, 31 | physics | Orders, variables and differential styles matched. Fraction and integral sizes differ. |
| 26, 30 | amsmath | Vector and dot accents matched. Arrows differ in length. |
| 27–28, 57 | physics | Upright and italic bold vectors matched. |
| 29 | bm | Bold italic alpha matched. |
| 32–34 | physics | Operator order and dot versus cross matched. TeX uses a heavier nabla. |
| 35–40, 43–44 | physics | Grouping, brackets, repeated state and accents matched. |
| 41–42 | braket | Separators and order matched. EqnTide uses tighter spacing for the matrix element. |
| 45–47 | amsmath, mathtools, mhchem | The two left scripts and upright element matched in all three forms. |
| 48 | mhchem | The decay products and direction matched. EqnTide uses a shorter arrow. |
| 49–56 | amsmath | Division, school equations and constants matched. |
| 58–63 | siunitx | Symbol mode matched for 1/s, grouped products, aliases and powers. |
| 64–68 | siunitx | Omitted fields, explicit zero, primes and local decimal comma matched. |
| 69–77 | siunitx | Separate uncertainties, grouped powers, ranges, lists and legacy spellings matched. |
| 78–87 | siunitx | Prefix case, photometric, radiation, mass and time symbols matched. |
| 88–94 | physics | Arrow and hat placement, bold vectors, products and inline derivative orders matched. Slash height varies with the font. |
| 95–100 | amsmath | Compact and wide hats clear their bases, including in scripts and a fraction. |
| 101–111 | amsmath | School equations cover vector products, time derivatives, radicals, scripts, fractions and neutron capture. |
| 112–120 | siunitx | Percent, bar, stacked units, grouped digits, rounding and text separators matched. |
| 121–128 | amsmath | Vector (`\vec{\omega}`, `\overleftrightarrow{AB}`), tilde (`\tilde{x}`, `\widetilde{ABC}`), overbar (`\bar{x}`, `\overline{AB}`), scripted hat (`\hat{x}^2`), and stacked `\dot{\vec{r}}` clear their bases; `\widetilde` lifts wave troughs to match P4 hat clearance and stacked accents center over inner arrows via `top_accent_x`. |

The repeated conversion test edits the equation tree after OMML decoding, first appending +3 and then changing it to +4. Each edit passes through a MathType object and back to OMML. This is an engine test. The Windows checks below cover the earlier fixture set.

### Integration coverage

In Word 16.0 on Windows 10, a DOCX containing the 37 OMML equations from rows 58–94 retained all 37 editable equations after saving and reopening. The coefficient in row 61 changed from 5 to 7 in Word and stayed 7 after reopening. The CLI converted all 37 to MathType objects with 37 EMF previews and back to OMML. The edited coefficient survived. MTEF returned text spaces around range and list separators as non-breaking spaces.

On a copy of the worksheet for rows 58–94, each object was activated in MathType from Word and saved with a trailing `+1`. Word opened the converted DOCX with 37 native equations. Each retained the original text and spaces, script, fraction, delimiter and accent counts, and the added marker. Check row 88 visually in MathType too. Its bold italic style needs U+00B7 for the dot, while OMML uses U+22C5.

The Linux TikZ tab completed 24 command spellings and moved between the three arguments of `\qtyrange`. All 37 nodes were previewed together. The exported standalone TeX compiled with pdfLaTeX and shell escape disabled.

The shared Vietnamese DOCX worksheet contains acceleration with a decimal comma, an accented force equation, a mixed partial and a box with an unsupported vertical strike. Desktop batch and the CLI both converted three of four to MathType, kept the fourth intact and converted the three back to OMML. Tests check text, order, editable bodies, spacing and matching OLE and EMF data.

The bridge tests cover Insert Equation, Edit Equation, conversion back to LaTeX, stale source rejection and standalone preview data. The independent MathType samples in the decoder tests include upright units. The WPS script suite passed using mock hosts.

### Desktop integration regressions

The editor tests insert a measurement next to a styled expression, edit the following term and verify undo and redo. Canvas tests cover both keyboard entry and paste, including a vector alias next to a measurement. The catalog tests check provider lookup, distinct Dirac signatures, alias acceptance and localized labels. The TikZ tests remove a local signature and then a template definition to verify fallback to an imported CWL file. The EMF tests exercise a drawable matrix beyond the MTEF column limit and verify that only the general vector export succeeds.

### TikZ default package checks

The TikZ regression tests compile a mixed diagram and simulate unavailable optional packages. They verify that a saved custom template stays intact, an old stock template loads the updated defaults, xparse definitions win over generated commands, and the default `\qty` completion has two arguments. For a manual portability check, place both formula columns from [the alias table](LATEX_ALIASES.md) in TikZ nodes, compose the standalone file, then run `pdflatex`, `xelatex` and `lualatex` with `-no-shell-escape -halt-on-error`. Inspect the inner products, SI unit glyphs and division sign. Test a custom `newtxmath` setup separately under pdfLaTeX.

### Native Word and MathType checks

On Windows 10, exercise the [Office procedure](OFFICE_ADDIN_NATIVE_TESTS.md) with the Word add-in, bridge and desktop editor. The checks below used Word 16.0.17932.21236 and MathType 7.12.2.466. The installed template and repository template had identical VBA module text. The 58-row matrix above runs in the conversion engine. The Windows checks cover these representative cases.

| Input and action | Observed result |
| --- | --- |
| Build up `E=mc^2` in Word and toggle twice | One native OMath became `$$E=mc^{2}$$` and then one editable MathType object with the exponent intact. |
| Create a blank Equation.DSMT4 object and type `F=ma` in MathType | Toggle returned `$F=ma$` and toggling back produced one editable object. |
| Insert `R=\qty{4.7}{\kilo\ohm}` in MathType mode and choose Edit Equation | The source field recovered the command. Changing 4.7 to 5.6 and saving left one object with an EMF preview after reopening the DOCX. |
| Change the source comments in both the OLE and EMF of a test copy to 7.6 while retaining 5.6 in the equation bodies | The ribbon returned `$R=5.6\,\mathrm{k\Omega}$`. In a separate copy with mismatched OLE and EMF bodies the readable preview took precedence, as specified by the [MTEF source rules](../openspec/specs/mtef-latex-source/spec.md). |
| Open the saved 5.6 kΩ object in MathType, change only the digits to 8.2, save, close and reopen Word | MathType displayed the thin gap without a replacement character. Toggle returned `$R=8.2\,\mathrm{k\Omega}$` and converted back to one editable object. |
| Insert `a=\dv[2]{x}{t}=\qty{9.81}{\metre\per\second\squared}` as OMML, save, reopen and toggle twice | Word stored one OMath. LaTeX retained both unit gaps in `9.81\,\mathrm{m}\,\mathrm{s^{-2}}`. Both the Word preview and the reopened MathType object showed the second derivative, upright units and negative exponent. |

Two regressions came from this run. MathType requires typeface 24 for its thin space record. Word can merge a number, a unit and trailing thin space into one plain math run. The tests `thin_space_matches_native_mathtype_quantity_record` and `word_saved_quantity_keeps_internal_and_trailing_unit_gaps` exercise these cases.

Typing `$R=\qty{4.7}{\kilo\ohm}$` directly in Word, toggling, saving, reopening and toggling again returned the same source. The embedded Equation Native MTEF matched the EMF payload byte for byte in both saved samples (100 bytes for resistance and 259 for acceleration).

Ctrl+V in the COM-launched Word session raised VBA error 53 reporting that it could not find `MathPage.WLL`. Both MathPage libraries were present on disk. Pasting the same expression into a fresh Word window launched with `winword /w` succeeded. No Office or MathType installation settings were changed.

### P9–P11 Accent Canvas, Worksheet & Palette Checks (Linux + Windows 10 VM Verified)

- **Desktop canvas accents (P10, Linux + Windows 10 VM)**: [`accent_interaction_cases.rs`](../apps/desktop/src/app/tests/canvas_input_tests/accent_interaction_cases.rs) verifies partial/full selection, 100% active-region caret vertical bands, active-region underlines, child-parent navigation, and click-to-caret hit-testing across `\frac{\hat{x}}{\widehat{AB}}`, `\vec{F}_{12}`, `\hat{x}^2`, `\widehat{ABC}`, `\overrightarrow{AB}`, and `\dot{\vec{r}}` at zoom `100%`, `150%`, `200%`, `300%` and display scale `1.0x`, `1.25x`, `1.5x`, `2.0x`. Visual software-rendered Linux captures at `150% @ 1.0x`, `200% @ 1.25x`, `300% @ 1.5x`, and the `Accents & Bars` palette tab confirmed crisp glyph/caret/selection/underline alignment with zero decoration clipping. On the Windows 10 VM (`Microsoft Windows 10 Home Single Language 10.0.19045 Build 19045`), `eqntide-desktop.exe` visual captures across live Windows DPI scales `100%` (`96 DPI`, `1074x609`), `125%` (`120 DPI`, `1341x760`), and `150%` (`144 DPI`, `1609x911`) at `150%`, `200%`, and `300%` canvas zoom confirmed accurate pointer click-to-caret placement, partial selection (`A` in `\widehat{AB}`, `\vec{F}` in `\vec{F}_{12}`), caret `|`, and active-region underline alignment (including nested `\dot{\vec{r}}`) with VM DPI restored to `125%`.
- **P11 worksheet & native Word + MathType verification (rows 95–128)**: `~/Public/p11_physics_worksheet.docx` and `~/Public/eqp11/p11_physics_worksheet.docx` hold all 34 OMML equations (26 P4–P8 school/measurement rows `95–120` plus the 8 P9 accent rows `121–128`). On Linux and Windows (`eqntide-cli` / `eqntide-cli.exe`), CLI conversion produced all `34/34` MathType OLE + EMF objects (`p11_physics_worksheet_mathtype.docx`) and round-tripped back to `34/34` OMML equations (`p11_physics_worksheet_roundtrip_omml.docx`). On the Windows 10 VM (`Word 16.0.17932.21236`, `MathType 7.12.2.466`), all `34/34` `Equation.DSMT4` objects were opened in MathType, appended `+1`, saved (`Ctrl+S`), closed (`Alt+F4`), saved and reopened in Word (`InlineShapes=34`), converted back via `eqntide-cli.exe --to-omml` (`34/34`), and reopened in Word (`OMaths=34`, `InlineShapes=0`). Visual screenshots (Word before/after, MathType editor windows for `\overleftrightarrow{AB}` and `\widetilde{ABC}`, and reopened OMML with active `Equation` tab) plus XML inspection of all 34 `<m:oMath>` nodes confirmed every edited equation stayed native and editable with accent structures preserved (`\hat`, `\widehat`, `\vec`, `\overrightarrow`, `\overleftrightarrow`, `\tilde`, `\widetilde`, `\bar`, `\overline`, `\dot{\vec{r}}`).
- **Palette SVGs (Task 4.1)**: `python3 scripts/assets/generate_palette_icons.py`, `python3 scripts/assets/generate_palette_icons.py --check`, and `python3 -m unittest tests/python/test_icons.py` all passed with 525 palette SVGs and 13 sidebar SVGs verified; visual comparison of the `Accents & Bars` palette against canvas rendering confirmed matching proportions.
