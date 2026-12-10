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
│   ├── test_icons.py               # Ribbon icons for Word, PowerPoint, WPS Writer, and WPS Slides generated from Tabler SVG
│   ├── test_native_integration.py  # Installer packaging, WPS Writer/Slides configuration merging, and Linux service/session tests
│   ├── test_powerpoint_ribbon.py   # EqnTide.ppam contents: PresentationML, VBA streams, Win32 PtrSafe, and Ribbon
│   ├── test_release_validation.py  # Tag/version and complete release asset validation before publishing
│   ├── test_vba_filetime.py        # FILETIME helper tests for build_dotm.py / build_ppam.py
│   ├── test_windows_dev_scripts.py # Batch modes, failure propagation, and wrapper arguments on Windows CI
│   └── test_word_ribbon.py         # EqnTide.dotm contents: VBA streams, class modules, and Flat OPC cleanup
└── wps/
    ├── package.json
    ├── test_caret_formatting.js    # Font and size continuation around inserted equations
    ├── test_wps_insertion.js       # Insert / Edit / Toggle LaTeX / Taskpane Upgrade without extra line breaks
    ├── test_wps_ribbon.js          # Automatic activation of the EqnTide Ribbon tab when an equation is selected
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

The controlled comparison currently covers Linux KDE Wayland. Low idle CPU on
a Windows VM is user-reported qualitative coverage; Windows build/profile
metadata and matched measurements remain unrecorded. Native-GPU Windows,
IME/focus, and minimize/restore acceptance remain follow-ups in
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

1. **Format Matrix (`conversion_matrix.rs`)**: Complete roundtrips through `LaTeX ↔ MathML ↔ OMML ↔ MTEF v5 ↔ OLE (CFB) ↔ EMF (EMR_COMMENT) ↔ Flat OPC (ModernOmml & ModernMathtypeOleEmf) ↔ PNG/SVG` using 15 representative equation groups drawn from all 20 palettes.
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

By default, `render_preview` generates PNG images with **black text on a transparent background**. This suits insertion into Word/WPS but can be difficult to inspect against a dark background or with AI image tools. To make inspection easier, `tests/export_verification.rs` post-processes the PNG palette (`PLTE`, reversing the grayscale palette onto an opaque white background and removing `tRNS`) and exports a separate visual inspection set to `target/test_exports/visual/`.

#### Step 1: Export the Inspection Images

```bash
cargo test -p eqntide --test export_verification -- --nocapture
```

Main outputs:

- `target/test_exports/visual/INDEX.md`: Image paths, dimensions, descriptions, and inspection checklist.
- `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png`: Side-by-side `[Orig]` vs `[via OMML]` vs `[via OLE/MTEF]` comparisons of eight complex equations to reveal layout differences after roundtrip conversion.
- `target/test_exports/visual/15_layout_edge_cases.png`: Layout edge cases, including `\|...\|` delimiters around fractions, three-level nested fractions, scripts on compound expressions such as `f'_0^1`, stacked sum/product limits, long division (`longdiv`), and wide accents (`widehat`/`overbrace`).
- `target/test_exports/visual/01_*.png` .. `13_*.png`: White-background images of six individual samples and seven structure sheets.
- `target/test_exports/visual/catalog/*.png`: Sheets covering every button in all 20 palette groups.

#### Step 2: Inspect the Images with AI

When visual inspection is needed after changes to `crates/eqntide/src/render/`, `crates/eqntide/src/omml/`, `crates/eqntide/src/mtef/`, or `crates/eqntide/src/catalog/`:

1. Open `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png` and `target/test_exports/visual/15_layout_edge_cases.png`, along with relevant sheets in `visual/` or `visual/catalog/`, using an image viewer (`view_file`).
2. Check these five criteria:
   - **Baseline & vertical balance**: Left/right delimiters (`\left\| ... \right\|`, curly braces, and paired delimiters) must have matching heights and be balanced around the math axis, without one side extending higher or lower than the other.
   - **Script & limit placement**: Subscripts, superscripts, `\prescript`, and integral/sum limits must not overlap the symbol body or each other.
   - **Matrices & systems of equations (`cases`)**: Columns must align, and the `{` brace must span the full height of all rows.
   - **Accents, bars & enclosures (`enclose`)**: Widths must fit the content underneath or inside, with no clipped strokes.
   - **Round-trip parity**: The `[Orig]`, `[via OMML]`, and `[via OLE/MTEF]` columns in `14_roundtrip_p1.png` & `14_roundtrip_p2.png` must show equivalent mathematical structures.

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

Each WPS host ships a self-contained `scripts/` tree and an explicit ordinary-script order in `index.html`. `main.js` only exposes the three Ribbon callbacks. `tests/wps/entry_scripts.js` derives loading from the shipped page; entry tests reject missing/reordered modules and load the independent Writer progress page. `node scripts/checks/check_addin_scripts.js` syntax-checks every shipped `.js`; `npm test --prefix tests/wps` runs that check and the host behavior/budget regressions. No bundler or host runtime dependency is required.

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
