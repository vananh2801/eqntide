# office-addin-dialogs Specification

## Purpose

Defines the unified EqnTide notification dialog protocol (`POST /dialog/notify`), standalone localized popup rendering (`eqntide-desktop --dialog`), and consistent notification trigger and fallback rules across Word, PowerPoint, WPS Writer, and WPS Presentation add-ins.

## Requirements

### Requirement: Authenticated local bridge dialog notification endpoint
The local bridge server SHALL expose an authenticated `POST /dialog/notify` endpoint requiring the per-user `X-EqnTide-Token` header and loopback host/origin validation. It SHALL validate and bound structured notice payloads (`code`, `level`, `source_app`, optional `stats`, optional `detail`, and fallback text), return HTTP `202 Accepted` immediately without blocking the caller, and replace any previously active notice dialog before displaying the new notice.

#### Scenario: Authenticated add-in posts a structured notice
- **WHEN** an Office or WPS add-in sends a valid `POST /dialog/notify` request with `X-EqnTide-Token`
- **THEN** the bridge accepts the payload, replaces any previously open notice popup, dispatches the dialog request asynchronously, and responds immediately with HTTP `202`

#### Scenario: Unauthenticated or malformed notice requests are rejected
- **WHEN** a client sends `POST /dialog/notify` without a valid `X-EqnTide-Token` or with malformed JSON
- **THEN** the bridge rejects the request with HTTP `401`/`403` or `400` without launching a dialog

### Requirement: Lightweight standalone EqnTide popup dialog with three-language localization
`eqntide-desktop --dialog` SHALL read a JSON notice payload from standard input, load persisted desktop settings, and render a compact always-on-top EqnTide popup without activating the main editor window. It SHALL localize canonical notice codes into English (`en`), Vietnamese (`vi`), or Russian (`ru`), show conversion counts and copyable error details when present, and dismiss on **OK**, `Enter`, or `Escape`.

#### Scenario: Popup displays localized notice in active desktop language
- **WHEN** `eqntide-desktop --dialog` receives a notice with a known `code` while the persisted desktop language is Vietnamese or Russian
- **THEN** the popup renders the title, body, count labels, and buttons in the configured language using EqnTide's active Ayu Light or Dark theme

#### Scenario: Popup renders copyable error details and stays open until dismissed
- **WHEN** a notice includes non-empty `detail` text
- **THEN** the popup shows the detail in a scrollable block alongside a **Copy details** button and an **OK** button, and remains open after copying until the user clicks **OK** or presses `Enter` or `Escape`

#### Scenario: Unknown notice code falls back safely to supplied English text
- **WHEN** `eqntide-desktop --dialog` receives an unrecognized `code`
- **THEN** it renders the payload's sanitized fallback title and message rather than failing or exposing raw internal keys

### Requirement: Popup theme, borderless card layout, and cross-platform presentation
`eqntide-desktop --dialog` SHALL use the desktop Ayu Light/Dark theme (applying adaptive image accent only when an existing background image is active), render borderless stats and detail cards on a seamless `app_bg` canvas with content-fitted height, style right-aligned footer buttons with shared borderless focus-follows-accent states and geometry, set Wayland `app_id = "eqntide"` on Linux, and render its initial hidden frame before centering on Windows.

#### Scenario: Adaptive accent applies only when image background mode is active
- **WHEN** persisted settings use `Solid` background mode with a stale cached `background_accent`, or disable adaptive accent
- **THEN** the popup renders with the pure Ayu Light or Dark accent color
- **AND** when persisted settings use `Image` background mode with adaptive accent enabled and an existing background image file, the popup applies that image accent color

#### Scenario: Dialog height fits content cleanly without footer contrast strip or detail clipping
- **WHEN** the popup renders a short informational notice or an error notice with stats and detail lines
- **THEN** the footer shares the same `app_bg` canvas as the body, the stats and detail blocks render as borderless cards, and the window height resizes to fit all content without clipping the detail block

#### Scenario: Notice footer buttons use borderless focus-follows-accent styling and shared dialog button geometry
- **WHEN** `eqntide-desktop --dialog` displays **OK** alone or **Copy details** alongside **OK**
- **THEN** both buttons render borderless (`Stroke::NONE`) at `30px` height, `>= 80px` minimum width, `16px × 6px` internal padding, and `12px` horizontal spacing in a right-aligned footer; **OK** initially holds keyboard focus with `selected_bg`/`selected_fg` (`selected_hover_bg` when hovered or pressed), moving keyboard focus to **Copy details** moves the `selected_bg`/`selected_fg` tint to **Copy details** (including its icon) while **OK** returns to neutral `control_bg`/`text_primary`, and hovering an unfocused button uses neutral `control_hover_bg`/`text_primary`

#### Scenario: Cross-platform window presentation works on Linux Wayland and Windows
- **WHEN** `eqntide-desktop --dialog` launches on Linux Wayland or Windows
- **THEN** Linux sets `app_id = "eqntide"` with the bundled window icon and desktop decorations, and Windows renders the initial hidden frame directly in `about_to_wait`, centers the popup on the active monitor, and displays it without stalling on `WM_PAINT`

### Requirement: Unified notification trigger rules and ribbon-language fallback across all add-ins
Word, PowerPoint, WPS Writer, and WPS Presentation add-ins SHALL route user-facing notifications through a unified helper posting to `POST /dialog/notify` with a short timeout and fallback to a Unicode-safe host alert (`MessageBoxW` in VBA, `alert()` in WPS) localized into the active startup host session language (`en`, `vi`, or `ru`) when unreachable. All four add-ins SHALL stay silent when `Toggle LaTeX` converts 100% of found items.

#### Scenario: 100% successful Toggle LaTeX completes silently across all four add-ins
- **WHEN** `Toggle LaTeX` converts all found formulas or equations with zero skipped items and zero errors in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in completes without calling `/dialog/notify`, `MessageBoxW`, `MsgBox`, or `alert()`

#### Scenario: Partial or failed Toggle LaTeX opens the unified notice with counts and detail
- **WHEN** `Toggle LaTeX` skips unsupported items or encounters conversion or recovery errors in any add-in
- **THEN** the add-in posts a structured notice containing `found`, `converted`, and `skipped` counts plus error details to `/dialog/notify`, or displays the localized summary in the active desktop language via `MessageBoxW`/`alert()` if the bridge is unreachable

#### Scenario: Single-formula Toggle LaTeX failure reports full counts in both cursor and selection modes
- **WHEN** `Toggle LaTeX` fails to convert a single formula (whether the cursor is collapsed inside the formula or the formula is highlighted) in Word, PowerPoint, WPS Writer, or WPS Presentation
- **THEN** the add-in posts `code: "toggle_failed"` with `level: "error"`, `stats: { found: 1, converted: 0, skipped: 1 }`, and error detail to `/dialog/notify` (or includes the localized `Found` / `Converted` / `Skipped / Errors` counts in the offline fallback alert)

#### Scenario: Offline bridge falls back immediately to standardized English host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is English (or not yet set)
- **THEN** it falls back to `MessageBoxW`/`MsgBox` or `alert()` using standardized English wording without cold-starting EqnTide desktop just to display an error

#### Scenario: Offline bridge falls back immediately to a localized Unicode host alert
- **WHEN** an add-in triggers a pre-bridge validation notice or connection error while the local bridge is offline and the saved desktop language is Vietnamese or Russian
- **THEN** Word and PowerPoint VBA render the localized message and count labels through Win32 `MessageBoxW` without Windows ANSI codepage corruption (`???`), and WPS Writer and WPS Presentation render the localized UTF-8 text through `alert()` without cold-starting EqnTide desktop just to display an error
