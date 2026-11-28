# Spec Delta

## MODIFIED Requirements

### Requirement: Uniform button typography and height tiers
The desktop application SHALL define explicit UI text styles and standardize interactive text buttons into consistent height tiers (`30px` standard buttons including footer `MathType`/`OMML`, `Save`, `Undo`/`Redo`, `Font size`, `Zoom`, Settings opacity controls, and `Batch DOCX`/`Settings`/`About` sidebar navigation tabs; and `24px` compact inline action buttons with non-zero vertical padding) so adjacent controls share matching font size and balanced visual proportions.

#### Scenario: Footer controls and Save button align at standard button height
- **WHEN** the editor footer is rendered in either standalone or Office mode
- **THEN** the `MathType`, `OMML`, `Save`, `Undo`, `Redo`, `Font size`, and `Zoom` controls share the `30px` standard control height and consistent button font sizing

#### Scenario: Compact inline controls avoid collapsed zero-padding text buttons
- **WHEN** contextual matrix controls (`+ row`, `− row`, `+ col`, `− col`) or status bar action buttons (`Retry`, `Next session`) are displayed
- **THEN** they render at the `24px` compact button height with balanced vertical padding and the same UI text family scale

### Requirement: Consistent Tabler UI iconography across desktop views
The desktop application SHALL render Tabler UI icons across primary navigation, editor history controls, batch document conversion controls, and About metadata using theme-aware tinting while preserving existing button height tiers (`30px`, `24px`) and full-width secondary card layouts.

#### Scenario: Footer Undo and Redo controls display themed Tabler icons
- **WHEN** the editor footer renders in Light or Dark mode
- **THEN** the `Undo` and `Redo` buttons display `arrow-back-up` and `arrow-forward-up` icons tinted to match enabled or disabled theme foreground contrast at the `30px` standard button height

#### Scenario: Sidebar tabs, Back buttons, Batch DOCX actions, and About metadata show assigned icons
- **WHEN** the user navigates between the editor, `Batch DOCX`, `Settings`, and `About` views
- **THEN** `Batch DOCX` (`file-type-docx`), `Settings` (`settings`), and `About` (`info-circle`) sidebar tabs, `Back` buttons (`chevron-left`), `Batch DOCX` actions (`Add DOCX files…` with `file`, `Add folder…` with `folder`, `Convert` with `arrows-left-right`, `Open output folder` with `folder-open`, empty drop-zone with `file-upload`), and `About` metadata rows (`Author` with `user`, `License` with `license`, `GitHub` with `brand-github`) render their assigned Tabler icons legibly in both themes
