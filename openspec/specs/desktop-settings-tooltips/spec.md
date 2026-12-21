# desktop-settings-tooltips Specification

## Purpose

Provides concise, self-documenting hover tooltips on every interactive option control in the desktop Settings view while keeping card headings tooltip-free and preserving idle-rendering invariants.

## Requirements

### Requirement: Hover tooltips on every Settings option control
The desktop Settings view SHALL attach a concise, descriptive hover tooltip to every interactive option control inside every Settings card—including option buttons, action buttons, checkboxes, opacity level controls, dropdown filters, search inputs, and shortcut buttons—across both enabled and disabled states.

#### Scenario: Hovering option buttons displays a descriptive tooltip
- **WHEN** the user hovers the pointer over an option button in **Settings** (`Light`, `Dark`, `Math`, `Outline`, `Solid`, `Image`, `Textbook`, `AMS`, `Equation canvas`, `LaTeX source`, `Off`, `On`, or any Language option when present)
- **THEN** a hover tooltip appears explaining the effect of that specific option

#### Scenario: Hovering App background image controls displays descriptive tooltips even when disabled
- **WHEN** the user hovers over `Choose image…`, `Clear`, `Match accent color to background`, `Overlay opacity`, or `Canvas opacity` under **App background** in either enabled or disabled state
- **THEN** a hover tooltip appears explaining that control's purpose (and interaction hint for opacity controls)

#### Scenario: Hovering Keyboard Shortcuts controls displays descriptive tooltips
- **WHEN** the user hovers over `Reset to defaults` (enabled or disabled), the category filter dropdown, the shortcut search field, a palette shortcut button, or a shortcut clear (`×`) button in **Keyboard Shortcuts**
- **THEN** a hover tooltip appears explaining that control's action

### Requirement: Settings card headings remain tooltip-free
The desktop Settings view SHALL NOT attach hover tooltips to section card headings (`Appearance`, `Language`, `Icon style`, `App background`, `Symbol notation`, `Startup focus`, `Active region underline`, and `Keyboard Shortcuts`).

#### Scenario: Hovering a Settings card heading shows no tooltip
- **WHEN** the user hovers the pointer over a Settings card heading label without hovering any interactive option control below it
- **THEN** no tooltip is displayed

### Requirement: Tooltips preserve idle rendering and persistence invariants
Hovering Settings option controls to view tooltips SHALL NOT mark settings dirty, trigger preference file writes, or leave continuous repaints running after the pointer moves away.

#### Scenario: Passive hover over Settings options does not write settings
- **WHEN** the user hovers across Settings option controls without clicking or changing any value
- **THEN** `settings.<version>.json` is not written and `settings_dirty` remains false
