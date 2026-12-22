# Proposal

## Why

Ribbon actions across the Microsoft Word, Microsoft PowerPoint, WPS Writer, and WPS Presentation add-ins currently display native host `MsgBox` or JavaScript `alert()` popups with inconsistent wording, inconsistent trigger rules (for example, Word and WPS Writer pop up a success alert for multi-formula Toggle LaTeX while PowerPoint and WPS Slides stay silent), and English-only text that clashes with EqnTide's visual design and localization. Replacing host alerts with a unified EqnTide popup dialog driven through the local bridge gives users consistent behavior, EqnTide's theme and 3-language support (`en`, `vi`, `ru`), and copyable error details across all four hosts.

## What Changes

- Add an authenticated `POST /dialog/notify` endpoint on `eqntide-bridge` that accepts a structured notice payload (`code`, `level`, `source_app`, optional `stats` and `detail`, and English fallback text), returns `202 Accepted` immediately so host UI threads never freeze, and replaces any previously open notice popup before launching a new one.
- Add a lightweight `eqntide-desktop --dialog` popup mode rendered with `egui` and `SoftwarePainter` matching EqnTide's existing modal dialog styling (`Light`/`Dark`, accent color, Nunito/JetBrains Mono fonts, `AlwaysOnTop`, **OK** button with `Enter`/`Esc` dismissal, and **Copy** button when error details are present) without raising or activating the main editor window.
- Add localized notice catalog keys (`en`, `vi`, `ru`) in `locales/{en,vi,ru}/desktop.json` so `--dialog` renders add-in notices in the user's configured desktop `Language`, while falling back to the standardized English ribbon language when the bridge is unreachable.
- Unify notification trigger rules and message wording across all four add-ins (`addins/word/EqnTide.bas`, `addins/powerpoint/EqnTide.bas`, `addins/wps-docs/`, `addins/wps-slides/`):
  - Make 100% successful `Toggle LaTeX` (including multi-formula batches with zero skipped/error items) completely silent across all four hosts.
  - Show popups only for errors, skipped/unsupported items, empty/invalid selections, busy/no-document guards, and bridge connectivity failures.
  - Route notices through a single host helper per add-in that posts to `POST /dialog/notify` with a short timeout and falls back cleanly to `MsgBox` / `alert()` with standardized English wording when the bridge is offline (removing obsolete `start-server.bat` references).
- Rebuild packaged Word (`.dotm`) and PowerPoint (`.ppam`) add-ins and update Python, JavaScript, and Rust test suites.

## Capabilities

### New Capabilities
- `office-addin-dialogs`: Unified EqnTide notification dialog protocol (`POST /dialog/notify`), lightweight standalone `eqntide-desktop --dialog` popup rendering with 3-language localization, single-popup replacement, and unified add-in trigger and fallback rules across Word, PowerPoint, WPS Writer, and WPS Presentation.

### Modified Capabilities
- `office-addin-batch-reliability`: Update batch Toggle LaTeX completion reporting so 100% successful multi-formula batches complete silently (logging counts without a modal popup) while partial/error/skipped batches report structured counts through the unified dialog.
- `desktop-i18n`: Include add-in notification dialog strings in the shipped `en`, `vi`, and `ru` desktop locale catalogs.

## Impact

- `crates/eqntide-bridge/`: New protocol DTOs (`DialogLevel`, `DialogNoticeStats`, `DialogNotifyRequest`), `POST /dialog/notify` route handler, input bounds/sanitization, and single-child `--dialog` spawner/callback support.
- `apps/desktop/`: New `--dialog` startup mode in `bootstrap.rs`, standalone software-rendered popup module (`src/dialog_window.rs` or `src/dialog/`), and localized notice formatting in `locales/{en,vi,ru}/desktop.json`.
- `addins/word/`, `addins/powerpoint/`, `addins/wps-docs/`, `addins/wps-slides/`: Unified notification helper replacing scattered `MsgBox`/`alert()` calls, silent 100% Toggle LaTeX completion, standardized English fallback strings, and rebuilt `EqnTide.dotm` / `EqnTide.ppam`.
- `tests/python/`, `tests/wps/`, `crates/eqntide-bridge/`, `apps/desktop/`: Unit and integration tests covering bridge route auth/validation, `--dialog` notice localization and state, and add-in notification routing and fallback wording.
