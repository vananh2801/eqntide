# Reorganize desktop editor navigation

## Why

The desktop editor's icon-only category grid makes some equation categories hard to identify at a glance. Moving the secondary view buttons into the global status bar gives the sidebar room to display every category name next to its icon.

## What Changes

- Display 13 palette categories in a single sidebar column with one left-aligned icon and full labels. Remove the Recent category, insertion history tracking, and persisted history, and use the first assigned icon for every visible category. Preserve the button height, row spacing, and panel margins. Use balanced horizontal button padding and show button backgrounds on hover and selection.
- Place a sidebar label toggle followed by Batch DOCX, Settings, and About at the left of a 40-pixel status bar, followed by the readiness dot and messages, with vertical dividers after the first button and before the dot. In secondary views the first button displays a pencil and performs the Back action. Use transparent idle buttons and highlight the active secondary view with the output target selection styling.
- Support a 210-pixel labeled sidebar and a 68-pixel icon-only sidebar with balanced 12-pixel icon padding, and persist the selected mode across restarts.
- Adjust the sidebar width and the minimum and default window dimensions to fit the category labels and the full footer row in standalone and Office sessions.

## Capabilities

### New Capabilities

### Modified Capabilities

- `desktop-palette-navigation` covers the single-column category list, visible labels, category visibility, and removal of Recent.
- `desktop-ui-theme` covers status bar icon styling, and minimum and default window layout.
- `desktop-settings-persistence` covers sidebar label visibility persistence, removal of saved palette history, and legacy preferences.

- `desktop-status-bar` covers the global navigation row, sidebar toggle, and increased status bar height.

## Impact

The desktop shell layout, viewport minimums, palette insertion paths, settings schema, Recent icon assets, and existing tests will change. Legacy settings with the Recent category fall back to Fractions and omit history on subsequent saves. Status bar buttons open the existing secondary views and their Back buttons will return to the editor.
