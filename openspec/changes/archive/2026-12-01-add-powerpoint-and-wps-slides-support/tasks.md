# Tasks

## 1. Local Bridge Dual-Mode Slide Support, Target Sync & Static Assets

- [x] 1.1 Extend `ConvertSnippetResponse`, `SessionState::Ready`, and `SessionWaitResponse` (`src/bridge/protocol.rs`, `src/bridge/session.rs`, `src/bridge/server/session_routes.rs`) with `target_mode`, `png_path`, `pptx_path`, `mathml`, and `latex`; add `to: "picture"` (emitting EMF + PNG + dimensions) and `to: "pptx_omml"` (emitting a minimal 1-slide inline `<a14:m><m:oMath>` `.pptx` package while enforcing `check_omml_unsupported` -> HTTP `422` and `font_pt` bounds -> HTTP `400`) in `src/service/mod.rs` and session updates (writing temp files only after session validation); verify with Rust unit tests in `src/service/tests.rs` and `src/bridge/server/tests.rs`.
- [x] 1.2 Add authenticated `GET /target` and `POST /target` endpoints in `src/bridge/server/` backed by shared state (seeded from `settings.json` via `directories` with `"omml"` fallback, and synchronized by `desktop/src/app/{events.rs,shell.rs}` on startup and whenever the user switches `MathType` / `OMML`), and ensure `SessionManager` (`src/bridge/session.rs`) cleans up temporary `.png` and `.pptx` files alongside `.emf` in `cancel_session`, `remove_session`, and `cleanup_stale`, plus periodic sweeping of expired `eqntide_snippet_*.{emf,png,pptx}` temp files.
- [x] 1.3 Extend `src/bridge/server/auth.rs` (`wps_jsaddons_install_dirs`) to sync `bridge-token.js` to `EqnTideSlides` and `EqnTideSlides_1.0.0`, extend `src/bridge/server/addin_assets.rs` to serve `/wps-slides-addin/*` using `is_safe_relative_addin_path` root-containment and `bridge-token.js` exclusion rules, and verify traversal/secret rejection, `/target` auth checks, and invalid-session temp-write rejection with unit tests in `src/bridge/server/tests.rs`.

- [x] 1.4 Keep Word/WPS Writer Flat OPC saves independent of presentation PNG/PPTX generation and cover oversized PNG previews and missing temporary directories with isolated regression tests.

## 2. Microsoft PowerPoint Global Add-in (`EqnTide.ppam`)

- [x] 2.1 Implement the PowerPoint Ribbon and MathType EMF/PNG picture insertion, editing, LaTeX conversion, and bridge authentication.
- [x] 2.2 Package and validate the PPAM PresentationML, Ribbon callbacks and VBA module.
- [x] 2.3 Record the native OMML compile-error limitation and remove OMML snapshot, clipboard and insertion helpers.
- [x] 2.4 Restrict PowerPoint sessions to MathType in the macro, bridge and desktop, show the disabled OMML tooltip, and verify host restrictions.

## 3. WPS Presentation (`wpp`) JS Add-in (`wps-slides-addin/`)

- [x] 3.1 Create `wps-slides-addin/index.html`, `wps-slides-addin/ribbon.xml`, and `wps-slides-addin/assets/` (syncing `icon-32.png` and Ribbon PNGs via `scripts/render_icons.py` and `scripts/export_brand_icons.py`), verifying `scripts/render_icons.py --check` and `tests/python/test_icons.py` pass.
- [x] 3.2 Implement WPS Slides picture insertion/editing, metadata, bridge authentication, LaTeX conversion, and batch converter launching.
- [x] 3.3 Test WPS Slides commands, EMF/PNG fallback, metadata, OMML rejection, and unchanged slide and clipboard state for blocked output.
- [x] 3.4 Investigate inline OMML with PPTX and native API probes. Record the original-slide and memory limitations in KNOWN_ISSUES.md and remove experimental code from the add-in.
- [x] 3.5 Disable native OMML insertion/editing in WPS Slides, enforce MathType sessions in the bridge, and disable the desktop OMML button with a tooltip only for WPS Slides sessions.

- [x] 3.6 Activate EqnTide on single equation selection with deferred, deduplicated Presentation events and regression coverage for stale selections and unsupported hosts.

## 4. Installers, Packaging & Documentation

- [x] 4.1 Update `scripts/configure_wps.py` to register and cleanly uninstall both `EqnTide` (`type="wps"`) and `EqnTideSlides` (`type="wpp"`) in `publish.xml` and `authaddin.json` while preserving third-party add-ins, and update `scripts/install-addin.sh` and `scripts/install-session-addins.py` (including `wps-slides-addin/` in `payload_digest` and `jsaddons/EqnTideSlides/main.js` in installed target checks) to deploy `wps-slides-addin/` alongside `wps-addin/`.
- [x] 4.2 Update `scripts/install-addin.ps1`, `scripts/installer.nsi` (including PowerPoint close prompt and fallback uninstall cleanup for `EqnTide.ppam`, `PowerPoint\AddIns\EqnTide`, `EqnTideSlides*`, `$INSTDIR\wps-slides-addin`, and `$INSTDIR\powerpoint-template`), and `scripts/package_native.py` to stage and install/uninstall `wps-slides-addin/` (`wpp`) and `powerpoint-template/EqnTide.ppam` (`%APPDATA%\Microsoft\AddIns\EqnTide.ppam` plus `HKCU\Software\Microsoft\Office\<ver>\PowerPoint\AddIns\EqnTide` `AutoLoad=1`), and extend `tests/python/test_native_integration.py` to verify staging, `configure_wps.py` dual `wps`/`wpp` behavior, and session digests.
- [x] 4.3 Document PowerPoint (`.ppam`) and WPS Presentation (`wpp`) add-in installation and dual-mode (EMF picture vs. OMML textbox) usage in `README.md` (and `tests/TESTING.md` if new test files were added) and verify links and command examples match repo paths.

## 5. Final Integration Verification

- [x] 5.1 Validate OpenSpec change artifacts (`openspec validate add-powerpoint-and-wps-slides-support --strict`) and run full workspace checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and `./tests/run_all.sh --quick`) with zero warnings or failures.
