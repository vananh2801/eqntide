# Spec Delta

## ADDED Requirements

### Requirement: Bounded work during horizontal palette motion
Once a category is ready, scrolling alone SHALL preserve the category layout and artwork. Per-frame tile preparation for display SHALL scale with the visible columns and a bounded margin, independent of the number of distant hidden columns. All tile actions and accessible names SHALL remain available.

#### Scenario: Moving within a large category
- **WHEN** the user repeatedly scrolls Logic, Sets & Symbols in a narrow window with unchanged display scale and icon settings
- **THEN** the current category keeps its layout and artwork without repeated reconstruction or icon uploads
- **AND** diagnostics show that display preparation skips distant hidden columns while both partially visible columns render correctly

#### Scenario: Interaction after columns enter the viewport
- **WHEN** the user wheels or drags a previously hidden column into view and stops
- **THEN** the tile under the pointer has the correct accessible name, tooltip and click action
- **AND** the drag itself activates no tile and the edge indicators continue to block clicks through their solid strips

#### Scenario: Reflow after a change of window or display
- **WHEN** a scrolled palette is resized, moved to another display scale, or switched to a different category or icon style
- **THEN** the palette shows the correct artwork, bounds and indicators for the current view
- **AND** every column remains reachable, including the trailing matrix controls when present
