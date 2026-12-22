# Design

## Context

Office (`addins/word/EqnTide.bas`, `addins/powerpoint/EqnTide.bas`) and WPS (`addins/wps-docs/`, `addins/wps-slides/`) add-ins currently display 113 scattered `MsgBox` and `alert()` notifications with diverging wording and trigger rules across hosts (see `proposal.md` for motivation). All four add-ins already authenticate against the local HTTP bridge server (`127.0.0.1:17890`) via `X-EqnTide-Token`. Meanwhile, `eqntide-desktop` already bundles `SoftwarePainter` (CPU `softbuffer` + `egui_software_backend`), Nunito/JetBrains Mono fonts, `ThemeTokens` (Light/Dark + accent), persisted `Settings` (including `Language::{En, Vi, Ru}`), and a headless CLI dispatch hook in `apps/desktop/src/bootstrap.rs` (`--batch-worker`) running before single-instance locking.

## Goals / Non-Goals

**Goals:**
- Provide one authenticated non-blocking bridge endpoint (`POST /dialog/notify`) that validates/sanitizes structured add-in notices and spawns a lightweight standalone EqnTide popup (`eqntide-desktop --dialog`).
- Ensure the popup never raises or focuses the main editor window, replaces any previous open popup instead of stacking windows, and renders in the saved desktop theme and language (`en`, `vi`, `ru`).
- Unify trigger rules (100% successful `Toggle LaTeX` is silent on all four add-ins) and standardize notice codes + English fallback wording across Word, PowerPoint, WPS Writer, and WPS Presentation.
- Preserve `#![forbid(unsafe_code)]` across all workspace crates.

**Non-Goals:**
- Interactive Yes/No confirmations or text input dialogs (all 113 current host dialogs are one-way OK notifications).
- Localizing Office/WPS Ribbon button labels or VBA fallback `MsgBox` text (Ribbon UI remains English, and fallback alerts match the Ribbon language).
- Refactoring `wgpu_runner` into a multi-viewport window manager.

## Decisions

### 1. Subprocess `--dialog` with `SoftwarePainter` + piped `stdin` JSON
- **Decision:** Run `eqntide-desktop --dialog` as a short-lived process dispatched before `instance::acquire`, receiving a single JSON `DialogNotifyRequest` over `stdin` and rendering a compact `winit` + `egui` + `SoftwarePainter` window with `WindowLevel::AlwaysOnTop`.
- **Rationale:** Avoids initializing a `wgpu` GPU adapter (fast ~50–150 ms startup), keeps the main editor window untouched/minimized, avoids modifying the single-window `wgpu_runner`, avoids OS command-line length limits and process-list leakage of error details, and mirrors the proven `--batch-worker` stdio pattern.
- **Alternatives considered:**
  - *In-window modal inside main `App`*: Rejected because popping up the full equation editor window over Word/WPS for a brief validation alert is disruptive.
  - *`rfd::MessageDialog`*: Rejected because it still looks like a generic OS `MsgBox` without EqnTide theme/styling, copyable detail pane, or structured stats layout.
  - *WPS `wps.ShowDialog` HTML*: Rejected because it only covers WPS and would fork UI maintenance from Word/PowerPoint.

### 2. Fire-and-forget `202 Accepted` + single active dialog replacement in `eqntide-bridge`
- **Decision:** `POST /dialog/notify` validates and sanitizes the JSON body, returns `202 Accepted` immediately, and dispatches through a bridge `DialogManager` (`Mutex<Option<Child>>`, overridable via a test callback) that kills/reaps any previous still-open `--dialog` child process before spawning the new one and writing the JSON payload to its `stdin`.
- **Rationale:** Word and PowerPoint VBA use synchronous `MSXML2.ServerXMLHTTP.6.0`; blocking HTTP until the user clicks OK would freeze the Office UI thread. Single-child tracking prevents stacked popups if the user clicks a Ribbon button repeatedly.

### 3. Canonical `code` catalog with localized resolution on desktop + standardized English fallback on add-ins
- **Decision:** Define a compact set of canonical notice codes shared by all four add-ins and resolved by `apps/desktop/src/dialog/`:
  - `action_busy`: Conversion already running.
  - `no_active_document`: No open document (Word / WPS Writer).
  - `no_active_slide`: No open presentation/slide (PowerPoint / WPS Slides).
  - `toggle_nothing_found`: Cursor/selection has no equation or delimited LaTeX (host-aware: equation vs EqnTide equation).
  - `toggle_partial`: Toggle LaTeX completed with skipped items or errors (`stats` + optional `detail`).
  - `toggle_failed`: Toggle LaTeX converted 0 items due to errors/unsupported formulas (`stats` + optional `detail`), used consistently for both single-formula (collapsed-cursor or selection) and multi-formula failures across all four add-ins.
  - `toggle_recovery_stopped`: Toggle LaTeX stopped because the document/slide changed or host recovery was required (`stats` + optional `detail`).
  - `toggle_unsupported_formula`: Optional single-item HTTP 422 code retained in desktop localization for compatibility.
  - `edit_multiple_selected`: Multiple equations/objects selected (host-aware).
  - `edit_select_single_equation`: Selection is not a single editable equation (host-aware).
  - `edit_invalid_picture_metadata`: Selected picture lacks EqnTide metadata (slides).
  - `omml_unsupported_in_slides`: Native OMML not supported in PowerPoint / WPS Slides (host-aware).
  - `insert_failed`: Equation insertion failed (`detail`).
  - `edit_failed`: Equation edit failed (`detail`).
  - `toggle_error`: Unexpected Toggle LaTeX runtime/analyze error (`stats?` + `detail`).
  - `bridge_request_failed`: Bridge HTTP error (`detail`).
  - `bridge_unavailable`: Bridge unreachable / did not start (always fallback when offline; still mapped if ever posted).
  - `uri_handler_missing`: Desktop URI handler missing (fallback only).
  - `generic`: Safe extensible fallback rendering sanitized payload `title` and `message`.
- **Rationale:** Keeps all 3-language translations (`en`, `vi`, `ru`) inside `locales/{en,vi,ru}/desktop.json` with compile-time completeness checks, while add-ins send structured JSON plus standardized English fallback text (matching the English Ribbon) for offline `MsgBox`/`alert()` fallback.

### 4. Short-timeout notify transport with offline fallback (no cold-start for errors)
- **Decision:**
  - Word / PowerPoint VBA (`NotifyEqnTide` helper): checks cached token / reads token file, posts to `http://127.0.0.1:17890/dialog/notify` with short timeouts (`resolve=250ms, connect=250ms, send=400ms, receive=600ms`), never launches `eqntide://open` on failure, and falls back to `MsgBox` with standardized English text if HTTP status is not `202`/`200`.
  - WPS Writer / Slides JS (`notifyEqnTide` helper): sends `POST /dialog/notify` with `X-EqnTide-Token` and a `500ms` timeout (async XHR with fallback to `alert(fallbackText)` on error/timeout/non-2xx); when `g_bridgeToken` is missing it attempts a non-blocking read via `getBridgeToken()` and falls back to `alert()` immediately if unavailable.
- **Rationale:** Pre-bridge validation errors stay instantaneous even when EqnTide desktop is closed, while in-session errors and Toggle LaTeX summaries always use the EqnTide popup.

### 5. Popup UI behavior, theming, and cross-platform window lifecycle
- **Decision:** Match the desktop app's Ayu Light/Dark theme (`ThemeTokens::for_mode(dark)`), applying the adaptive image-background accent only when `background_mode == BackgroundMode::Image`, `background_accent_enabled == true`, and the managed background image file exists. Render stats (`Found` / `Converted` / `Skipped / Errors`) and scrollable monospace details in borderless surface cards (`widgets::full_width_card`) on a seamless `app_bg` canvas with no contrasting footer strip, and dynamically measure content height (`136..460` DIP) before showing. Buttons: `[Copy details]` (left/secondary, only when `detail` is non-empty, switches to `Copied` without closing the dialog) and `[OK]` (primary, focused by default, triggered by `Enter`/`Escape`). On Linux Wayland, set `app_id = "eqntide"` with bundled icon and CSD decorations; on Windows, render the initial hidden frame directly in `about_to_wait` (since hidden Win32 windows do not emit `WM_PAINT` from `request_redraw()`), center the window on the active monitor, and then reveal it.
- **Rationale:** Keeping the popup open after clicking **Copy details** preserves X11/Wayland clipboard ownership until the user finishes pasting or clicks **OK**, while hidden-frame pre-measurement prevents resize flicker and guarantees reliable display on Windows and Wayland.

## Risks / Trade-offs

- **Windows background focus stealing (`SetForegroundWindow`) and hidden-window paint** → Set `WindowLevel::AlwaysOnTop`, render directly while hidden in `about_to_wait`, center on the active monitor, and reveal once the measured frame is painted.
- **Linux Wayland window positioning & titlebar icon** → Compositors control initial placement; set `app_id = "eqntide"` and compact dynamic heights (`136..460` DIP) to match content cleanly without resize flicker.
- **macOS secondary process Dock icon** → Spawning `--dialog` as a child of `eqntide-desktop` may briefly show an auxiliary process until dismissed; acceptable for now and isolated to the `--dialog` lifecycle.
- **Existing test assertions on legacy wording** → Update `tests/python/test_word_ribbon.py`, `tests/python/test_powerpoint_ribbon.py`, and `tests/wps/*.js` to verify both `/dialog/notify` dispatch and the unified English fallback wording, plus silent 100% Toggle LaTeX across all four hosts.
