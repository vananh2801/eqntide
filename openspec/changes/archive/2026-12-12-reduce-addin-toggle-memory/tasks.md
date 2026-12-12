# Tasks

## 1. Rust Bridge Ready-Session Lifecycle

- [x] 1.1 Track `ready_at` on `SessionData` in `crates/eqntide-bridge/src/session/mod.rs` and evict `Ready` sessions older than `READY_SESSION_MAX_AGE` (120 s) in `crates/eqntide-bridge/src/session/capacity.rs` while keeping `Waiting` sessions at `SESSION_MAX_AGE` (3600 s); add unit tests in `crates/eqntide-bridge/src/session/tests.rs` and verify with `cargo test -p eqntide-bridge`.
- [x] 1.2 Add an idempotent `POST /session/:id/ack` handler in `crates/eqntide-bridge/src/server/session_routes.rs` that removes completed `Ready` sessions immediately and triggers periodic `cleanup_stale` across conversion routes; add integration tests in `crates/eqntide-bridge/src/server/tests.rs` and verify with `cargo test -p eqntide-bridge`.

## 2. WPS Writer Memory & Progress Cleanup (`addins/wps-docs/`)

- [x] 2.1 Update `createToggleProgress` in `addins/wps-docs/scripts/batch.js` and `addins/wps-docs/scripts/progress.js` so `clear()` closes/deletes the task pane when supported and unconditionally stops the `setInterval` polling loop when hidden, empty, or unloaded; add mock tests in `tests/wps/test_wps_ribbon.js` and verify with `node tests/wps/test_wps_ribbon.js`.
- [x] 2.2 Compact Flat OPC XML (`compactFlatOpcXml`) before `DOMParser`, `captureWriterMutation`, `writerMutationSignature`, `selectedEquationPicture`, `findAllEquationTargetsInRange`, `findMathTypeFieldTargetsInRange`, `replaceEquationWithLatex`, and `retainWriterRecovery`, and avoid redundant `WordOpenXML` reads in `applyParagraphOmmlGroup` / `replaceOmmlParagraphXml`; add assertions in `tests/wps/test_wps_collection_performance.js` and `tests/wps/test_mutation_recovery.js` and verify both pass.
- [x] 2.3 Release `chunk[i].result`, `chunks[idx]`, and `activeTargets[idx]` (`sourceObject`, `sourceRange`, `validationRange`) incrementally per chunk in `latex_to_equation.js` and `equation_to_latex.js`, drop unused `rangeSnapshot.sourceRange` in `toggle.js`, add `60000` ms timeout to single-item `/convert/snippet` calls in `toggle.js`, remove injected `<script>` nodes in `bridge.js`, and send best-effort `/session/:id/ack` in `session.js`; verify with `node tests/wps/test_wps_insertion.js`, `node tests/wps/test_session_lifecycle.js`, and `node scripts/checks/check_addin_scripts.js`.

## 3. WPS Slides Run-Level Snapshots & Cleanup (`addins/wps-slides/`)

- [x] 3.1 Replace per-character COM/font snapshots in `spanReplacer` (`addins/wps-slides/scripts/editing.js`) with uniform formatting-run snapshots (with recursive bisection fallback on mixed/unresolved runs) and omit `fonts` arrays from `retainSlideRecovery` (`addins/wps-slides/scripts/mutation.js`); add tests covering uniform, mixed-run, and failed recovery cases in `tests/wps/test_slides_mutation.js` and verify with `node tests/wps/test_slides_mutation.js`.
- [x] 3.2 Clear processed chunks and source references incrementally in `addins/wps-slides/scripts/batch.js` and `toggle.js`, remove injected `<script>` tags in `addins/wps-slides/scripts/bridge.js`, and send best-effort `/session/:id/ack` in `addins/wps-slides/scripts/insertion.js`; verify with `node tests/wps/test_wps_slides.js` and `node scripts/checks/check_addin_scripts.js`.

## 4. Word VBA Signature & Buffer Bounds (`addins/word/EqnTide.bas`)

- [x] 4.1 Apply `CompactFlatOpc` in `CaptureWordSource` and `CaptureWordMutation`, and refactor `WordSourceSignature` / `CanonicalWordNode` in `addins/word/EqnTide.bas` to hash referenced binary parts and join node tokens linearly rather than inlining full base64 blobs via recursive concatenation; rebuild `addins/word/EqnTide.dotm` via `python3 addins/word/build_dotm.py` and verify with `pytest tests/python/test_word_ribbon.py`.
- [x] 4.2 Release `allShapes`, `omList`, `matchRanges`, chunk source arrays, and tail slots of `shpChunkRanges` / `omChunkObjs` / `chunkRanges` incrementally per chunk in `addins/word/EqnTide.bas`, clear `shpBatchXml` / `omBatchXml` / `payload` immediately after use, and send best-effort `POST /session/:id/ack` after `EditInNativeDesktop` applies a `Ready` result; rebuild `EqnTide.dotm` and verify with `pytest tests/python/test_word_ribbon.py`.

## 5. PowerPoint VBA Run-Level Snapshots & Cleanup (`addins/powerpoint/EqnTide.bas`)

- [x] 5.1 Refactor `CapturePptText`, `RestorePptText`, and `DeletePptText` in `addins/powerpoint/EqnTide.bas` to snapshot formatting by uniform runs (with bisection fallback on mixed runs) instead of per-character `Scripting.Dictionary` objects, reuse a single `FileSystemObject` cleared in `EndNativeAction`, clear chunk array tail slots after flushing, and send best-effort `POST /session/:id/ack` after `ApplySessionReadyResult`; rebuild `addins/powerpoint/EqnTide.ppam` via `python3 addins/powerpoint/build_ppam.py` and verify with `pytest tests/python/test_powerpoint_ribbon.py`.

## 6. Cross-Workspace Verification

- [x] 6.1 Run all add-in JS/Python test suites (`node scripts/checks/check_addin_scripts.js`, `tests/wps/*.js`, `tests/python/test_word_ribbon.py`, `tests/python/test_powerpoint_ribbon.py`) and all EqnTide Rust precommit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify zero warnings or failures.
