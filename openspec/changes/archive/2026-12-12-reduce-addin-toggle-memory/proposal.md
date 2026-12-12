# Proposal

## Why

Batch and single-item `Toggle LaTeX` operations across the four add-ins (`wps-docs`, `wps-slides`, `word`, `powerpoint`) currently spike memory and COM/DOM object counts during execution, and `wps-docs` retains a second WebView task pane with a 250 ms polling timer indefinitely after the first batch run. Bounding intermediate buffers, compacting Flat OPC XML before parsing/hashing, replacing per-character formatting snapshots with run-level snapshots, and releasing completed task panes, COM wrappers, and bridge session payloads will keep memory flat during and after add-in runs.

## What Changes

- **WPS Writer (`addins/wps-docs/`):**
  - Stop the progress task pane polling timer when hidden/finished and release/destroy the idle task pane cleanly after batch completion or cancellation.
  - Clear processed chunk payloads, conversion results, and live COM target wrappers incrementally after each chunk, and remove the unused `rangeSnapshot.sourceRange` duplicate.
  - Compact bloated Flat OPC parts (`compactFlatOpcXml`) before XML DOM parsing, signature hashing, mutation capture, selection picture inspection, and recovery retention, and avoid redundant `WordOpenXML` reads in OMML paragraph replacement.
  - Add an explicit timeout to single-equation `/convert/snippet` XHR calls and clean up dynamic `<script>` tags in `refreshBridgeToken`.
- **WPS Slides (`addins/wps-slides/`):**
  - Replace per-character COM/font snapshots in `spanReplacer` with uniform formatting-run snapshots that preserve exact recovery fidelity at a fraction of the COM calls and heap objects.
  - Clear processed chunk payloads and source references incrementally during `convertSnippetsChunked`, strip `recoverySnapshot.fonts` from `retainSlideRecovery`, and remove dynamic `<script>` tags in `refreshBridgeToken`.
- **Microsoft Word VBA (`addins/word/EqnTide.bas`):**
  - Apply `CompactFlatOpc` before `WordSourceSignature` in `CaptureWordSource` and `CaptureWordMutation`, and replace full-base64 inlining and quadratic string concatenation in `CanonicalWordNode` with bounded hashed binary signatures and linear chunk joining.
  - Defer `CaptureWordSource` / release `shpSources`, `omSources`, `allShapes`, `omList`, `matchRanges`, and chunk array slots immediately after each item/chunk finishes rather than holding all COM objects and signatures until macro exit.
- **Microsoft PowerPoint VBA (`addins/powerpoint/EqnTide.bas`):**
  - Replace per-character `Scripting.Dictionary` / `CallByName` snapshots in `CapturePptText` with uniform formatting-run snapshots, reuse a single `FileSystemObject` per action instead of recreating it per temp file, and clear chunk array tail slots after flushing.
- **Local Rust Bridge (`crates/eqntide-bridge/`):**
  - Evict or release heavy `SessionState::Ready` payloads (`flat_opc`, `omml`, `mathml`) promptly once acknowledged or after a short post-delivery grace period instead of retaining them for up to 1 hour / 128 sessions.

## Capabilities

### New Capabilities

### Modified Capabilities
- `addin-communication-bounds`: Require add-ins to release completed chunk buffers, COM/DOM wrappers, and idle UI/timer resources promptly, compact Flat OPC XML before host parsing/signature work, bound host formatting snapshots to uniform runs, and enforce timeouts on all single-equation conversion requests.
- `office-addin-batch-reliability`: Require the WPS batch progress UI to stop polling timers and release idle pane resources on completion/failure, and require incremental per-chunk memory/wrapper release across batch Toggle LaTeX runs.
- `bridge-addin-compute`: Require the bridge to release completed `Ready` editing session payloads promptly after delivery/acknowledgment rather than retaining heavy equation packages for the full waiting-session TTL.

## Impact

- `addins/wps-docs/` (`scripts/batch.js`, `scripts/progress.js`, `scripts/toggle.js`, `scripts/latex_to_equation.js`, `scripts/equation_to_latex.js`, `scripts/extraction.js`, `scripts/mutation.js`, `scripts/replacement.js`, `scripts/ribbon.js`, `scripts/bridge.js`)
- `addins/wps-slides/` (`scripts/editing.js`, `scripts/conversion.js`, `scripts/toggle.js`, `scripts/batch.js`, `scripts/mutation.js`, `scripts/bridge.js`)
- `addins/word/EqnTide.bas` (and rebuilt `EqnTide.dotm`)
- `addins/powerpoint/EqnTide.bas` (and rebuilt `EqnTide.ppam`)
- `crates/eqntide-bridge/` (`src/session/`, `src/server/session_routes/`)
- Existing mock and unit test suites for WPS, VBA builders, and `eqntide-bridge`
