# Spec Delta

## MODIFIED Requirements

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
