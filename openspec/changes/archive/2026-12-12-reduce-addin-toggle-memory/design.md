# Design

## Context

See `proposal.md` for motivation and affected hosts. All four add-ins (`wps-docs`, `wps-slides`, `word`, `powerpoint`) must uphold the invariants in `office-addin-mutation-safety` (story retention, pre-mutation source revalidation, atomic/verified replacement, and per-transaction rollback) and `addin-communication-bounds` (bounded concurrency, chunked payloads, and local pre-filtering). Memory growth observed during and after `Toggle LaTeX` stems from how intermediate XML, COM wrappers, formatting snapshots, timers, and completed bridge sessions are retained around those safety checks rather than from the safety checks themselves.

## Goals / Non-Goals

**Goals:**
- Keep steady-state memory flat after `Toggle LaTeX`, `Insert Equation`, and `Edit Equation` finish in all four add-ins and the local bridge.
- Reduce peak RAM and COM/DOM object pressure during multi-formula `Toggle LaTeX` batches by compacting XML early, hashing binary signatures, snapshotting formatting per uniform run, and clearing processed chunks incrementally.
- Preserve all `office-addin-mutation-safety` guarantees (recovery, source conflict detection, story isolation, and mixed-formatting restoration).

**Non-Goals:**
- Removing Word's single `UndoRecord` wrapper (`Application.UndoRecord.StartCustomRecord`) or disabling host Undo history, which would regress user-facing Undo behavior.
- Removing the WPS Writer `ShowFieldCodes` refresh mitigation (`refreshToggleScreen`) documented in `docs/KNOWN_ISSUES.md`.
- Changing external batch chunk count/byte limits (`MAX_BATCH_CHUNK_ITEMS`, `MAX_BATCH_CHUNK_BYTES`, `MAX_SNIPPET_CHUNK_ITEMS`, `MAX_SNIPPET_CHUNK_BYTES`).

## Decisions

### 1. WPS Writer progress pane lifecycle (`wps-docs`)
- **Decision:** On `createToggleProgress.clear()`, attempt to close/delete `g_toggleProgressPane` (e.g. `pane.Delete()` / `pane.Close()` if exposed) and null `g_toggleProgressPane`. Regardless of whether the host build supports pane destruction or only `pane.Visible = false`, update `progress.js` so `setInterval(refreshProgress, 250)` is cleared whenever the message becomes empty/cleared or the pane hides/unloads, and only polls while an active batch is running (re-arming via `storage` event or pane activation).
- **Rationale:** Eliminates the persistent 4 Hz `PluginStorage.getItem` polling loop and frees the second WebView task pane on hosts that support destruction.
- **Alternative considered:** Keeping the hidden task pane alive with a 250 ms timer forever for faster second-run startup. Rejected because a second WebView + permanent 4 Hz IPC timer is a direct post-run RAM/CPU leak.

### 2. Early Flat OPC compaction and incremental chunk release (`wps-docs` & `word`)
- **Decision:**
  - Always pass `WordOpenXML` through `compactFlatOpcXml` / `CompactFlatOpc` before `DOMParser`, `captureWriterMutation`, `writerMutationSignature`, `CaptureWordSource`, `CaptureWordMutation`, `selectedEquationPicture`, and `retainWriterRecovery`.
  - In `word/EqnTide.bas`, update `WordSourceSignature` / `CanonicalWordNode` to hash referenced binary parts (`/word/embeddings/*`, `/word/media/*`) with a lightweight digest instead of inlining raw base64 blobs into `references(rId)`, and assemble the canonical node string in a growable string array joined once with `Join` rather than recursive `s = s & child` concatenation.
  - In `wps-docs` (`latex_to_equation.js`, `equation_to_latex.js`) and `word/EqnTide.bas`, clear each chunk's `result`/`FlatOpc` strings, `CaptureWordSource` dictionaries, and live `Range`/`InlineShape`/`OMath` references immediately after that chunk finishes applying, and clear unused tail slots of reusable chunk arrays when resetting counters.
- **Rationale:** Cuts per-equation XML/signature heap usage from hundreds of KB–MB down to a few KB and eliminates $O(N^2)$ VBA BSTR reallocations without relaxing equivalence checks (hash collisions across identical structure + distinct binary lengths/digests are negligible).
- **Alternative considered:** Skipping `WordSourceSignature` or `captureWriterMutation` altogether on text spans. Rejected because `office-addin-mutation-safety` requires verifying rich source integrity and atomic recovery.

### 3. Run-level formatting snapshots for presentation text (`wps-slides` & `powerpoint`)
- **Decision:** Replace per-character loops in `spanReplacer` (`wps-slides/scripts/editing.js`) and `CapturePptText` (`powerpoint/EqnTide.bas`) with run-level snapshots over `TextFrame.TextRange.Runs` (and matching `TextFrame2.TextRange` spans). For any run whose font/color properties resolve cleanly as uniform scalar values, store one run snapshot (`start`, `length`, `font`, `paragraph`). If a host reports mixed/unresolved properties (`9999999` / mixed `Bold`/`Italic`/color) or `Runs` is unavailable, recursively bisect that sub-range down to uniform runs (falling back to single characters only for genuinely mixed boundaries).
- **Rationale:** A typical 40-character uniform LaTeX formula drops from ~40 COM calls * 40 characters (= 1,600 COM calls + 160 `Scripting.Dictionary`/JS objects) to 1 run (~40 COM calls + 4 objects), while retaining exact character-accurate restoration on mixed-formatting spans.
- **Alternative considered:** Capturing only the first character's font and discarding intra-formula bold/color formatting. Rejected because `office-addin-mutation-safety` requires restoring supported formatting across the whole replaced span on rollback.

### 4. Bounded XHR timeouts, DOM cleanup, and action-scoped FSO reuse
- **Decision:**
  - Add an explicit 60 s timeout (`60000`) to single-equation `/convert/snippet` `ajaxPost` calls in `wps-docs/scripts/toggle.js`.
  - Remove injected `<script>` tags in `refreshBridgeToken` (`wps-docs` and `wps-slides`) inside `onload` and `onerror`.
  - In `powerpoint/EqnTide.bas`, reuse a lazy module-scoped `FileSystemObject` released in `EndNativeAction` instead of calling `CreateObject("Scripting.FileSystemObject")` inside `DeleteTempFileQuietly` and `InsertPictureEquation`.
  - In `wps-slides/scripts/mutation.js`, omit `fonts` arrays from `retainSlideRecovery`.

### 5. Prompt release of completed `Ready` bridge sessions (`crates/eqntide-bridge`)
- **Decision:**
  - Add `ready_at: Option<Instant>` to `SessionData` (recorded when transitioning to `SessionState::Ready`).
  - Add an idempotent `POST /session/:id/ack` route (reusing `handle_session_cancel` pattern or a dedicated handler) that removes a `Ready` session and its tracked temp files immediately after the add-in finishes reading/applying the response; wire `wps-docs`, `wps-slides`, `word`, and `powerpoint` to fire best-effort `/ack` once a `Ready` session result is received/applied.
  - In `evict_expired_locked` / `cleanup_stale`, evict `Ready` sessions older than `READY_SESSION_MAX_AGE` (120 seconds) while keeping `Waiting` sessions at `SESSION_MAX_AGE` (3600 seconds), and run `cleanup_stale` periodically from `/convert/*` as well as `/session/open`.
- **Rationale:** Preserves a 120 s recovery window if an add-in disconnects mid-`/wait` before acknowledging, while releasing heavy `flat_opc`/`omml` memory immediately on normal completion and bounding unacknowledged sessions to 2 minutes instead of 1 hour.
- **Alternative considered:** Deleting the `Ready` session inside `handle_session_wait` before writing the HTTP response. Rejected because a transient socket failure during response delivery would prevent retry.

## Risks / Trade-offs

- **WPS TaskPane `Delete()` API compatibility across WPS versions:** Some older WPS Office builds expose `Visible` on TaskPane objects without `Delete()` or `Close()`. -> **Mitigation:** Wrap `pane.Delete()` / `pane.Close()` in `try/catch`, fall back to `pane.Visible = false`, and ensure `progress.js` unconditionally stops `setInterval` whenever hidden or cleared so no timer keeps running regardless of host build.
- **Presentation `Runs()` alignment between `TextFrame` and `TextFrame2`:** PowerPoint/WPS `TextFrame.TextRange.Runs` and `TextFrame2.TextRange.Runs` can occasionally differ around soft line breaks or mixed styles. -> **Mitigation:** Slice `TextFrame2.TextRange.Characters(runStart, runLen)` explicitly for each `TextFrame` run and verify non-mixed `Font` / `Color` / `ActionSettings` scalars; fall back to binary bisection on any mixed/error run.
- **Word Undo stack memory:** Wrapping large batch conversions in `StartCustomRecord` causes Microsoft Word itself to keep pre-mutation OLE/EMF Undo snapshots until document close. -> **Mitigation:** Explicitly out of scope (required for 1-click Undo); documented so users/testers distinguish VBA/add-in RAM from Word's Undo buffer.
- **Hash digest collision in `WordSourceSignature`:** Hashing binary parts instead of embedding raw base64 trades mathematical injection for digest collision probability. -> **Mitigation:** Pair length + dual 32-bit / 64-bit hash (`len:h1:h2`) over the normalized binary string, matching `wps-docs`'s proven `hashToggleSource`.
