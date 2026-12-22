# Tasks

## 1. Bridge Dialog Notification Protocol & Endpoint

- [x] 1.1 Add `DialogLevel`, `DialogNoticeStats`, and `DialogNotifyRequest` DTOs to `crates/eqntide-bridge/src/protocol.rs`, export them from `crates/eqntide-bridge/src/lib.rs`, and verify serialization/default unit tests pass via `cargo test -p eqntide-bridge`.
- [x] 1.2 Add authenticated `POST /dialog/notify` route in `crates/eqntide-bridge/src/server/` with payload validation, length/control-character sanitization, immediate HTTP `202 Accepted` response, injectable test callback, and single-child `--dialog` process replacement (terminating/reaping any previous dialog child before spawning a new one with piped `stdin` JSON); verify unit and HTTP integration tests pass via `cargo test -p eqntide-bridge`.

## 2. Desktop Standalone Popup (`--dialog`) & Three-Language Localization

- [x] 2.1 Add canonical add-in dialog keys (titles, messages, stat labels, buttons, copied state) across `locales/en/desktop.json`, `locales/vi/desktop.json`, and `locales/ru/desktop.json` with consistent terminology, and verify `cargo test -p eqntide-desktop i18n` passes.
- [x] 2.2 Implement `apps/desktop/src/dialog/` (`--dialog` stdin JSON loader, canonical `code` + `source_app` localized resolver with safe fallback to sanitized English text, compact always-on-top `winit` + `egui` + `SoftwarePainter` popup matching modal styling with **OK** `Enter`/`Esc` dismissal and **Copy** button for error details) and wire `--dialog` before `instance::acquire` in `apps/desktop/src/bootstrap.rs`; verify unit tests pass via `cargo test -p eqntide-desktop`.

## 3. Word & PowerPoint VBA Unified Dialogs

- [x] 3.1 Add a unified `NotifyEqnTide` helper in `addins/word/EqnTide.bas` posting to `POST /dialog/notify` with short timeouts and English `MsgBox` fallback (no cold-start, no `start-server.bat` text), replace scattered `MsgBox` calls, make 100% successful `Toggle LaTeX` silent, rebuild `addins/word/EqnTide.dotm`, and update/run `python3 -m unittest tests/python/test_word_ribbon.py`.
- [x] 3.2 Add a unified `NotifyEqnTide` helper in `addins/powerpoint/EqnTide.bas` posting to `POST /dialog/notify` with short timeouts and English `MsgBox` fallback (no cold-start, no `start-server.bat` text), replace scattered `MsgBox` calls, keep 100% successful `Toggle LaTeX` silent, rebuild `addins/powerpoint/EqnTide.ppam`, and update/run `python3 -m unittest tests/python/test_powerpoint_ribbon.py`.

## 4. WPS Writer & WPS Presentation Unified Dialogs

- [x] 4.1 Add a unified `notifyEqnTide` helper in `addins/wps-docs/` posting to `POST /dialog/notify` with short timeout and standardized English `alert()` fallback, replace scattered `alert()` calls, make 100% successful `Toggle LaTeX` silent, and update/run `node scripts/checks/check_addin_scripts.js` and `npm test --prefix tests/wps`.
- [x] 4.2 Add a unified `notifyEqnTide` helper in `addins/wps-slides/` posting to `POST /dialog/notify` with short timeout and standardized English `alert()` fallback, replace scattered `alert()` calls, keep 100% successful `Toggle LaTeX` silent, and update/run `node scripts/checks/check_addin_scripts.js` and `npm test --prefix tests/wps`.

## 5. Cross-Crate Integration & Pre-Commit Verification

- [x] 5.1 Run full workspace pre-commit and add-in verification gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, `python3 -m unittest discover -s tests/python`, `node scripts/checks/check_addin_scripts.js`, `npm test --prefix tests/wps`) and verify zero warnings or failures.
