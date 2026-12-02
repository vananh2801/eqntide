# Tasks

## 1. Bridge HTTP Route Cleanup

- [x] 1.1 Remove the `POST /convert/document` route from `src/bridge/server/mod.rs` and remove `handle_document_conversion` (plus `is_upgrade_target` and `document_report_meta`) from `src/bridge/server/convert_routes.rs` while keeping `ConvertDocumentRequest`, `ConvertDocumentResponse`, and `eqntide::service::convert_document*` intact for CLI and Desktop Batch Converter; update `src/bridge/server/tests.rs` to assert `POST /convert/document` returns HTTP `404` and verify bridge tests pass.

## 2. Ribbon Icons & Manifest Sync

- [x] 2.1 Remove `"arrow-big-up-lines"` from `RIBBON_ICONS` in `scripts/render_icons.py`, delete its SVG/PNG/mirror assets, re-run `python3 scripts/render_icons.py` to update `assets/icons/generated/desktop/manifest.json`, and verify `python3 scripts/render_icons.py --check` exits 0 with 4 Ribbon icons.
- [x] 2.2 Update `tests/python/test_icons.py` for 4 `RIBBON_ICONS` and the 4 Word `.dotm` Ribbon button-to-icon mappings (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`), and verify `test_icons.py` passes once `EqnTide.dotm` is rebuilt.

## 3. Microsoft Word Template Cleanup (`word-template/`)

- [x] 3.1 Remove `btnUpgradeMathType`, `iconUpgradeMt`, `UPGRADEMATHTYPEMACRO`, and the `&amp; Upgrade` label suffix in `word-template/build_dotm.py`.
- [x] 3.2 Remove `RibbonUpgradeMathType` and `UpgradeMathTypeMacro` from `word-template/EqnTide.bas` without modifying any other macro or helper.
- [x] 3.3 Rebuild `word-template/EqnTide.dotm` via `python3 word-template/build_dotm.py`, update `tests/python/test_word_ribbon.py` to verify the 4 Ribbon buttons and absence of `UpgradeMathTypeMacro`, `RibbonUpgradeMathType`, `UPGRADEMATHTYPEMACRO`, and `/convert/document`, and verify `python3 -m unittest discover -s tests/python` passes.

## 4. WPS Writer Add-in & Taskpane Removal (`wps-addin/`)

- [x] 4.1 Update `wps-addin/ribbon.xml` to rename `GroupConvert` to `Tools`, remove `btnUpgradeLegacy`, and remove the disk-upgrade phrase from `btnBatchConverter`'s `supertip`; delete `wps-addin/taskpane.html`, `wps-addin/taskpane.css`, and `wps-addin/taskpane.js` (keeping `wps-addin/toggle-progress.html`).
- [x] 4.2 Update `wps-addin/main.js` to remove `btnUpgradeLegacy` cases, `UpgradeLegacyEquations`, `OpenTaskpane`, `isWindowsClient`, `isDocumentOpenInApp`, and `reopenDocumentInApp` without modifying any other add-in feature.
- [x] 4.3 Update `tests/wps/test_wps_ribbon.js` and `tests/wps/test_wps_insertion.js` to remove taskpane and `/convert/document` assertions and assert `btnUpgradeLegacy`, `UpgradeLegacyEquations`, `OpenTaskpane`, and `taskpane.{html,css,js}` are removed; verify `node --check wps-addin/main.js` and `npm test --prefix tests/wps` pass.

## 5. CI, Docs, Skills & Full Pre-Commit Verification

- [x] 5.1 Remove `node --check wps-addin/taskpane.js` from `.github/workflows/ci.yml`, `tests/TESTING.md`, `tests/run_all.sh`, `.agents/skills/eqntide-precommit/SKILL.md`, and `.agents/skills/eqntide-release/SKILL.md`, and update `KNOWN_ISSUES.md` and `README.md` to remove stale `taskpane.js` and HTTP `/convert/document` references.
- [x] 5.2 Validate OpenSpec (`openspec validate remove-upgrade --strict`) and run the full workspace verification gate (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, Python tests, and WPS tests) with zero warnings.
