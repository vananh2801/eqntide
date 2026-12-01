# Design

## Context

See [proposal.md](proposal.md) for motivation and scope. Currently:
- Word (`word-template/EqnTide.dotm`) and WPS Writer (`wps-addin/`) rely on WordprocessingML `Range.InsertXML(flatOpc)` to embed inline `<w:object>` (MathType OLE + EMF) or `<m:oMath>` equations directly inside flowing paragraphs, and allow switching between `MathType` and `OMML` in EqnTide Desktop.
- Microsoft PowerPoint and WPS Presentation (`wpp`) use PresentationML (`ActivePresentation`, `Slides`, `Shapes`, `TextFrame`/`TextRange`) where `Range.InsertXML` does not exist and `Shapes.AddOLEObject("Equation.DSMT4")` requires a locally installed MathType COM server.
- The local HTTP bridge (`127.0.0.1:17890`) already renders vector EMF with embedded `AppsMFCC` MTEF (`render_emf_with_mtef`) and high-DPI PNG (`render_preview` at 8 px/pt), converts MathML to `<m:oMath>` (`mathml_to_omml_xml`), and tracks temporary `.emf` preview cleanup in `SessionManager`.

## Goals / Non-Goals

**Goals:**
- Provide parity for `Insert Equation`, `Edit Equation`, `Toggle LaTeX`, and `Batch Converter` across Microsoft PowerPoint (`.ppam` global add-in) and WPS Presentation (`wpp` JS add-in) without requiring MathType to be installed.
- Provide MathType-compatible picture output for both presentation hosts. Native OMML support is currently disabled.
  1. **EMF / MathType mode**: Floating vector EMF picture (`Shapes.AddPicture`, PNG fallback) with embedded `AppsMFCC` MTEF and shape metadata.
  2. **OMML mode (currently disabled for presentations)**: Inline `<a14:m><m:oMath>` inside the active textbox at the cursor (creating a new textbox automatically if not inside a textbox).
- Keep existing Word (`.dotm`) and WPS Writer (`wps-addin/`) behavior, Ribbon layout, and `/convert/document` `.docx`-only security boundaries intact.

**Non-Goals:**
- Direct `.pptx` Rust file-level parsing/conversion (`eqntide-cli` or `/convert/document` for `.pptx`).
- Automatic scanning/conversion of legacy external MathType OLE objects whose COM/binary data cannot be extracted without MathType installed.

## Decisions

### 1. Picture Output and Native OMML Restrictions
- **Decision (EMF / MathType mode):** Insert equations onto slides as floating pictures via `Shapes.AddPicture(path, LinkToFile:=false, SaveWithDocument:=true, Left, Top, Width, Height)` using vector `emf_path` as primary and `png_path` as automatic fallback, while storing MathML, LaTeX, `font_pt`, and `depth_pt` in `Shape.Tags` (when available) and `Shape.AlternativeText`.
- **Decision (PowerPoint output)**
  - Use MathType-compatible EMF/PNG pictures. Native OMML insertion and editing are disabled after compile errors in the packaged VBA were reported on Windows.
  - Sessions carry source_app "powerpoint", force MathType output, and disable desktop OMML with the tooltip "OMML insertion is not supported in PowerPoint."
  - Remove snapshot readback, native OMML insertion and clipboard helpers from the module. Reject native equation edits and OMML results before changing slide content.
- **Decision (WPS Presentation output)**
  - Use MathType-compatible EMF/PNG pictures. Native OMML insertion and editing are disabled across WPS Slides platforms after clipboard-free PPTX imports required new slides and native API experiments caused WPS to exhaust memory.
  - WPS Slides sessions carry source_app "wps_slides". The bridge forces their initial target to MathType and rejects OMML updates before generating output. Desktop disables OMML for the active WPS Slides session and shows the tooltip "OMML insertion is not supported in WPS Slides."
  - Add-in result handling rejects OMML before mutating the document. Native OMML Edit Equation is refused. Insert, picture Edit Equation, and LaTeX conversions use MathType pictures on the original slide.
- **Mode Transitions During Edit Equation**
  - PowerPoint uses MathType picture output. WPS Slides supports editing pictures and delimited LaTeX with MathType output.

### 2. Bridge Target Sync, Token Sync, Snippet Endpoints & Lifecycle Cleanup
- **Decision:**
  - Add authenticated `GET /target` and `POST /target` routes in `src/bridge/server/mod.rs` / `session_routes.rs` backed by shared mutex state on `SessionManager`. On standalone bridge startup (`eqntide-cli --server`), initialize the default target by reading `target` from `settings.json` under `directories::ProjectDirs::from("com", "eqntide", "EqnTide").config_dir()` (falling back to `"omml"` when absent/invalid); EqnTide Desktop pushes `POST /target` on startup and whenever the user clicks `[MathType] | [OMML]` in `desktop/src/app/shell.rs`.
  - Slide add-ins query `GET /target` before `Toggle LaTeX` (`$...$` -> equation) and when opening a new `Insert Equation` session (preserving Desktop's active target instead of hardcoding `"mathtype"`, while `Edit Equation` preloads the existing equation's mode and allows switching in Desktop).
  - Session responses preserve document Flat OPC and legacy MathType EMF output. Generate PNG only for identified presentation sessions and generate PPTX only for explicit snippet conversions. Document OMML saves require no temporary slide files. Validate session IDs and payloads before producing artifacts.
  - Add `to: "picture"` and `to: "pptx_omml"` to `POST /convert/snippet` (`src/service/mod.rs`), extending `ConvertSnippetResponse` with optional `png_path`, `pptx_path`, `mathml`, and `latex`. Validate `font_pt` bounds (HTTP `400`) and `check_omml_unsupported` (HTTP `422`) for `pptx_omml`.
  - Build minimal 1-slide `.pptx` OMML packages in a dedicated helper module (using existing `zip` + `mathml_to_omml_xml` + minimal PresentationML XML parts) without touching `.docx` `/convert/document` restrictions.
  - **Temp file cleanup (sessions + snippets):** Track and delete temporary `.emf`, `.png`, and `.pptx` files in `SessionManager` (`cancel_session`, `remove_session`, `cleanup_stale`). For stateless `/convert/snippet` temp files (`eqntide_snippet_<uuid>.{emf,png,pptx}`), slide add-ins best-effort remove consumed temp files after `AddPicture`/`InsertFromFile`, and the bridge periodically sweeps expired `eqntide_snippet_*.{emf,png,pptx}` files in `std::env::temp_dir()` older than `SESSION_MAX_AGE` during stale cleanup.
  - Extend `src/bridge/server/auth.rs` (`wps_jsaddons_install_dirs`) to sync `bridge-token.js` into `EqnTideSlides` and `EqnTideSlides_1.0.0` alongside `EqnTide` and `EqnTide_1.0.0`, and extend `src/bridge/server/addin_assets.rs` to serve `/wps-slides-addin/*` using `is_safe_relative_addin_path` and `serve_addin_file`.

### 3. PowerPoint `.ppam` Packaging & Windows Auto-Load
- **Decision:** Create `powerpoint-template/EqnTide.bas` and `powerpoint-template/build_ppam.py` (reusing `word-template/excel_press.py` and `word-template/filetime_compat.py`) to build `powerpoint-template/EqnTide.ppam`. Package a valid minimal PresentationML deck (`presentation.xml`, `slide1.xml`, `slideLayout1.xml`, `slideMaster1.xml`, `theme1.xml`, `presProps.xml`, `viewProps.xml`, `tableStyles.xml`), `customUI/customUI14.xml` + `customUI/images/`, and MS-OVBA `ppt/vbaProject.bin` (`PROJECT_NAME = "EqnTide"`, `MODULE_NAME = "EqnTideMacros"`, `stdole` + `Office` TypeLib references, late-bound PowerPoint calls, and `Auto_Open`).
- **Installation:** Unlike Word's `STARTUP` folder, PowerPoint requires `%APPDATA%\Microsoft\AddIns\EqnTide.ppam` plus `HKCU\Software\Microsoft\Office\<ver>\PowerPoint\AddIns\EqnTide` (`Path` + `AutoLoad = 1`). `scripts/install-addin.ps1` and `scripts/installer.nsi` (including NSIS fallback uninstall cleanup and close-Office prompt) will write/clean `16.0` (and any existing `14.0`/`15.0` PowerPoint keys) cleanly.

### 4. Dedicated `wps-slides-addin/` (`type="wpp"`) Alongside `wps-addin/` (`type="wps"`)
- **Decision:** Keep `wps-addin/` dedicated to WPS Writer (`type="wps"`) and create `wps-slides-addin/` (`index.html`, `main.js`, `ribbon.xml`, `assets/`) for WPS Presentation (`type="wpp"`).
- **Rationale:** `wps-addin/main.js` is over 3,300 lines of Word-object-model logic (`ActiveDocument`, `InlineShapes`, `OMaths`, `Range.InsertXML`, `View.ShowFieldCodes`). Separating `wps-slides-addin/` avoids cross-host regressions while sharing icon assets (`render_icons.py` / `export_brand_icons.py`), token discovery, and `ColdStartDesktopEditor` patterns.
- **Registration:** Update `scripts/configure_wps.py`, `scripts/install-addin.sh`, `scripts/install-addin.ps1`, `scripts/install-session-addins.py` (including `wps-slides-addin/` in `payload_digest` and `jsaddons/EqnTideSlides/main.js` in target checks), `scripts/package_native.py`, and `scripts/installer.nsi` (including fallback cleanup of `EqnTideSlides*` and `$INSTDIR\wps-slides-addin`) so `publish.xml` registers both `EqnTide` (`type="wps"`, `EqnTide_1.0.0/`) and `EqnTideSlides` (`type="wpp"`, `EqnTideSlides_1.0.0/`), and `authaddin.json` populates both `auth["wps"]` and `auth["wpp"]`.

### 5. Slide Placement and Bidirectional `Toggle LaTeX` Semantics
- **Decision:**
  - **Insert Equation:**
    - In **EMF mode**, insert a floating picture at `BoundLeft`/`BoundTop` (if inside a text range), shape bounds, or slide center. Default slide fallback font size is `18.0` pt when host font size is unavailable or mixed.
  - **Toggle LaTeX:**
    - Selected EqnTide pictures become delimited LaTeX textboxes at their original coordinates.
    - Text selections and text shapes containing delimited LaTeX are converted through the picture snippet endpoint.
    - Native OMML equations are left intact and reported as unsupported.

## Risks / Trade-offs

- **WPS Slides OMML limitation.** Native OMML operations are disabled. See KNOWN_ISSUES.md for experimental findings.
- **[Risk] Linux WPS Presentation `AddPicture` rejects `.emf` or omits `Shape.Tags`** → Always pass `png_path` alongside `emf_path` from the bridge so `wps-slides-addin` falls back to `png_path` automatically, and store metadata in both `Tags` and `AlternativeText`.
- **[Risk] Hand-assembled `.ppam` fails PowerPoint schema or VBE validation** → Include complete minimal PresentationML relationships/content types and add Python `zipfile` + `olefile`/`oletools` verification tests mirroring `tests/python/test_word_ribbon.py`.
- **[Risk] Existing `configure_wps.py` tests assume `authaddin.json` cleanup deletes `Kingsoft` dir when empty** → Update `configure_wps.py` and `test_native_integration.py` so `--uninstall` cleanly prunes both `wps` and `wpp` entries before checking emptiness.
