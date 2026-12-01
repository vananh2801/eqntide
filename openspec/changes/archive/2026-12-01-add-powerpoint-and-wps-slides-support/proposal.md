# Proposal

## Why

EqnTide currently integrates only with word processors (Microsoft Word via `word-template/EqnTide.dotm` and WPS Writer via `wps-addin/`), leaving presentation authors in Microsoft PowerPoint and WPS Presentation (Slides) unable to insert, edit, or toggle LaTeX equations with the desktop editor and local HTTP bridge. Presentation authors also need the same dual-output choice available in Word/WPS Writer—inserting either floating vector EMF pictures (MathType-compatible) or native inline OMML equations inside text boxes.

## What Changes

- **Microsoft PowerPoint Global Add-in (`powerpoint-template/`)**:
  - Add PowerPoint VBA macros (`powerpoint-template/EqnTide.bas`) and an OOXML/MS-OVBA packager (`powerpoint-template/build_ppam.py`) producing `powerpoint-template/EqnTide.ppam` with an `EqnTide` Ribbon tab (`Insert Equation`, `Edit Equation`, `Toggle LaTeX`, `Batch Converter`).
  - Support MathType-compatible EMF/PNG picture insertion and editing with metadata. Disable native OMML insertion/editing and the desktop OMML target during PowerPoint sessions.
  - Register/unregister `EqnTide.ppam` in `%APPDATA%\Microsoft\AddIns\` and `HKCU\Software\Microsoft\Office\<ver>\PowerPoint\AddIns\EqnTide` via Windows installer and add-in setup scripts.
- **WPS Presentation (Slides) JS Add-in (`wps-slides-addin/`)**:
  - Add a dedicated WPS Presentation (`wpp`) JS add-in (`wps-slides-addin/index.html`, `main.js`, `ribbon.xml`, `assets/`) using WPS `WppApplication` / `ActivePresentation` / `SlideRange` / `ShapeRange` / `TextRange` APIs to support `Insert Equation`, `Edit Equation`, `Toggle LaTeX`, and `Batch Converter`.
  - Support both output modes:
    - **EMF / MathType mode**: Insert as a floating picture (`Shapes.AddPicture`, `emf_path` primary + `png_path` fallback) with `Tags` and `AlternativeText` metadata.
    - **Native OMML limitation**: Disable insertion and editing of native OMML equations. WPS Slides sessions use MathType output and disable the desktop OMML button with an explanatory tooltip.
  - Register both `type="wps"` (Writer) and `type="wpp"` (Presentation) add-in entries cleanly in `publish.xml` and `authaddin.json` across `scripts/configure_wps.py`, `scripts/install-addin.sh`, `scripts/install-addin.ps1`, `scripts/install-session-addins.py`, `scripts/package_native.py`, and `scripts/installer.nsi`.
- **Local Bridge, Desktop Sync & Slide Snippet Support (`src/bridge/`, `src/service/`, `desktop/`)**:
  - Expose authenticated `GET /target` and `POST /target` (seeded from `settings.json` on standalone startup and synced with EqnTide Desktop's `MathType`/`OMML` footer selector) so `Toggle LaTeX` and new slide sessions follow the user's selected mode, and include `target_mode` on `SessionWaitResponse`.
  - Extend `/convert/snippet` (`to: "picture"` and `to: "pptx_omml"`) and `/session/:id/wait` with `png_path` (for `mathtype`) and `pptx_path` (for `omml`), plus `mathml` and `latex` metadata fields, with temporary `.png` and `.pptx` cleanup tracked alongside `.emf` in `SessionManager` plus periodic cleanup of expired snippet temp files.
  - Extend `src/bridge/server/auth.rs` to sync `bridge-token.js` to `EqnTideSlides` / `EqnTideSlides_1.0.0` alongside `EqnTide`, and serve `/wps-slides-addin/*` in `src/bridge/server/addin_assets.rs` under the same strict path-containment rules as `/wps-addin/*`.
- **Non-goals / Out of Scope**:
  - Direct Rust `.pptx` file-level batch conversion or legacy OLE `.pptx` upgrade via `eqntide-cli` or `/convert/document` (the `.docx`-only constraint on `/convert/document` remains unchanged).

## Capabilities

### New Capabilities
- `powerpoint-macro-addin`: Microsoft PowerPoint global `.ppam` add-in (`EqnTide.ppam`), Ribbon UI, VBA macro workflows (`Insert Equation`, `Edit Equation`, `Toggle LaTeX`, `Batch Converter`), MathType picture insertion/editing with metadata and disabled native OMML, and Windows auto-load installation.
- `wps-slides-addin`: WPS Presentation (`wpp`) JavaScript add-in (`wps-slides-addin/`), Ribbon UI, floating EMF picture insertion/editing/LaTeX toggling and disabled native OMML, bridge token sync & cold-start support, and Linux/Windows `jsaddons` registration alongside WPS Writer.

### Modified Capabilities
- `bridge-and-parser-security`: Extend static add-in containment rules to `/wps-slides-addin/*`, sync `bridge-token.js` for `EqnTideSlides`, expose authenticated target-mode sync (`GET /target`, `POST /target`), emit `png_path`/`pptx_path` slide artifacts (only after session validation for session updates), and clean up temporary `.png` and `.pptx` session/snippet files alongside `.emf` previews while keeping `/convert/document` `.docx`-only.
- `office-addin-icons`: Embed distinct `32x32` `#1D78B8` Tabler-derived Ribbon icons in `powerpoint-template/EqnTide.ppam` and resolve them in `wps-slides-addin/` `GetImage(control)`.

## Impact

- **New directories/files**: `powerpoint-template/` (`EqnTide.bas`, `build_ppam.py`, `EqnTide.ppam`), `wps-slides-addin/` (`index.html`, `main.js`, `ribbon.xml`, `assets/`), plus Python/Node regression tests under `tests/python/` and `tests/wps/`.
- **Rust bridge/service/desktop**: `src/bridge/protocol.rs`, `src/bridge/session.rs`, `src/bridge/server/{mod.rs,auth.rs,session_routes.rs,addin_assets.rs}`, `src/service/mod.rs` (plus minimal 1-slide `.pptx` OMML snippet builder), and `desktop/src/app/{events.rs,shell.rs}`.
- **Installers & packaging**: `scripts/configure_wps.py`, `scripts/install-addin.sh`, `scripts/install-addin.ps1`, `scripts/install-session-addins.py`, `scripts/package_native.py`, `scripts/installer.nsi`, and `tests/run_all.sh`.
