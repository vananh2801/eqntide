# EqnTide Testing & AI Visual Inspection Guide

Rust integration tests, Python packaging tests, and WPS JavaScript tests are grouped in the `tests/` directory. Run the commands below from the repository root:

```text
tests/
├── run_all.sh                      # Full test runner (supports --quick and --visual)
├── run_all.bat                     # Native Windows test runner with the same modes
├── conversion_matrix.rs            # MathML ↔ OMML ↔ MTEF ↔ OLE ↔ EMF ↔ Flat OPC ↔ LaTeX ↔ PNG/SVG conversion matrix, DOCX, and HTTP service tests
├── cross_conversion.rs             # OMML ↔ MTEF cross-conversion regressions for complex structures
├── export_verification.rs          # Reference exports (.mathml, .omml.xml, .ole, .emf, .png) and white-background images for AI inspection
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

Internal `#[cfg(test)]` unit tests for private functions and structs remain alongside their modules in `src/`, `crates/`, and `desktop/`. They run automatically with `cargo test --workspace`.

OMML and DOCX packaging regression suites live alongside their corresponding modules:

| Area | Location | Coverage |
| --- | --- | --- |
| OMML decoder | [`src/omml/decode/tests.rs`](../src/omml/decode/tests.rs), [`decode/tests/text_style.rs`](../src/omml/decode/tests/text_style.rs) | OMML structures, token classification, and normal-text styles and whitespace. |
| OMML encoder | [`src/omml/encode/tests.rs`](../src/omml/encode/tests.rs), [`encode/tests/structural.rs`](../src/omml/encode/tests/structural.rs), [`encode/tests/text_style.rs`](../src/omml/encode/tests/text_style.rs) | Empty limit arguments, matrix dimensions and bounds, text styles, and font/size application. |
| Flat OPC | [`src/docx/flat_opc/tests.rs`](../src/docx/flat_opc/tests.rs), [`flat_opc/tests/omml.rs`](../src/docx/flat_opc/tests/omml.rs) | OMML packaging and MathType OLE roundtrips through Flat OPC. |
| OLE XML | [`src/docx/ole_xml/tests.rs`](../src/docx/ole_xml/tests.rs) | `ObjectID` range, VML shape-type identifiers, and references between elements. |
| Conversion service | [`src/service/tests.rs`](../src/service/tests.rs), [`service/tests/omml.rs`](../src/service/tests/omml.rs) | Shared OMML conversion services, text-style preservation, and errors for oversized matrices. |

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

- Core engine (`src/`): XML parsing, MathML AST, OMML encoding/decoding, MTEF v3/v5, OLE CFB, EMF/PNG/SVG rendering, LaTeX extensions, and HTTP services.
- Editor (`crates/eqntide-editor/`): caret movement, selection, template wrapping, matrix resizing, undo/redo, and command completion.
- Desktop UI (`desktop/`): three-row palette layouts at 1056×560 / 1100×650 / 1440×900, DPI scaling, live LaTeX debouncing, and session dirty-state/save guards.

---

### Tier 2 — Cross-Format Conversion Matrix (MathML / OMML / MathType / OLE / EMF / LaTeX / DOCX)

```bash
cargo test --test conversion_matrix --test cross_conversion
```

Checks include:

1. **Format Matrix (`conversion_matrix.rs`)**: Complete roundtrips through `LaTeX ↔ MathML ↔ OMML ↔ MTEF v5 ↔ OLE (CFB) ↔ EMF (EMR_COMMENT) ↔ Flat OPC (ModernOmml & ModernMathtypeOleEmf) ↔ PNG/SVG` using 15 representative equation groups drawn from all 20 palettes.
2. **Legacy Fixtures (`tests/fixtures/legacy_preview/`)**: Decode `angle`, `fraction`, and `system` (`.ole` and `.emf`), verify headerless MTEF repair, and convert to OMML / MathML / LaTeX / PNG / SVG.
3. **DOCX End-to-End**: Generate `.docx` documents containing multiple equations. Run `convert_bytes_with` (**To Modern MathType**, EMF, PNG, `EmbedMode::OmmlFallback`, and `retypeset_modern: true` / `false`) and `convert_bytes_to_omml_with` (**To OMML**, with `math_font`) on documents mixing OMML, legacy OLE, and modern MathType.
4. **Bridge Service (`convert_snippet`)**: Exercise every pair of `from` (`latex`, `mathml`, `omml`, `flat_opc`, `ole_base64`, `emf_base64`) → `to` (`flat_opc_omml`, `flat_opc_mathtype`, `omml`, `mathml`, `latex`, `emf_base64`, `png_base64`, `picture`, `pptx_omml`), including error code `422` for unsupported structures.

---

### Tier 3 — Office Add-ins (Word `.dotm`, PowerPoint `.ppam` & WPS JS) & Native Packaging

**Python (`tests/python/`):**

```bash
python3 -m unittest discover -s tests/python -p "test_*.py" -v
```

If `olefile` / `oletools` are installed for a different Python interpreter, add the appropriate directory to `PYTHONPATH`; `tests/run_all.sh` detects this path automatically. Install the Word/PowerPoint VBA test dependencies with `pip install -r addins/shared/test-requirements.txt`.

**WPS Add-in Node.js (`tests/wps/`):**

```bash
node --check addins/wps-docs/main.js
node --check addins/wps-slides/main.js
npm ci --prefix tests/wps
npm test --prefix tests/wps
```

---

### Tier 4 — Export Images for AI Visual Inspection

By default, `render_preview` generates PNG images with **black text on a transparent background**. This suits insertion into Word/WPS but can be difficult to inspect against a dark background or with AI image tools. To make inspection easier, `tests/export_verification.rs` post-processes the PNG palette (`PLTE`, reversing the grayscale palette onto an opaque white background and removing `tRNS`) and exports a separate visual inspection set to `target/test_exports/visual/`.

#### Step 1: Export the Inspection Images

```bash
cargo test --test export_verification -- --nocapture
```

Main outputs:

- `target/test_exports/visual/INDEX.md`: Image paths, dimensions, descriptions, and inspection checklist.
- `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png`: Side-by-side `[Orig]` vs `[via OMML]` vs `[via OLE/MTEF]` comparisons of eight complex equations to reveal layout differences after roundtrip conversion.
- `target/test_exports/visual/15_layout_edge_cases.png`: Layout edge cases, including `\|...\|` delimiters around fractions, three-level nested fractions, scripts on compound expressions such as `f'_0^1`, stacked sum/product limits, long division (`longdiv`), and wide accents (`widehat`/`overbrace`).
- `target/test_exports/visual/01_*.png` .. `13_*.png`: White-background images of six individual samples and seven structure sheets.
- `target/test_exports/visual/catalog/*.png`: Sheets covering every button in all 20 palette groups.

#### Step 2: Inspect the Images with AI

When visual inspection is needed after changes to `src/render/`, `src/omml/`, `src/mtef/`, or `src/catalog.rs`:

1. Open `target/test_exports/visual/14_roundtrip_p1.png` & `14_roundtrip_p2.png` and `target/test_exports/visual/15_layout_edge_cases.png`, along with relevant sheets in `visual/` or `visual/catalog/`, using an image viewer (`view_file`).
2. Check these five criteria:
   - **Baseline & vertical balance**: Left/right delimiters (`\left\| ... \right\|`, curly braces, and paired delimiters) must have matching heights and be balanced around the math axis, without one side extending higher or lower than the other.
   - **Script & limit placement**: Subscripts, superscripts, `\prescript`, and integral/sum limits must not overlap the symbol body or each other.
   - **Matrices & systems of equations (`cases`)**: Columns must align, and the `{` brace must span the full height of all rows.
   - **Accents, bars & enclosures (`enclose`)**: Widths must fit the content underneath or inside, with no clipped strokes.
   - **Round-trip parity**: The `[Orig]`, `[via OMML]`, and `[via OLE/MTEF]` columns in `14_roundtrip_p1.png` & `14_roundtrip_p2.png` must show equivalent mathematical structures.
