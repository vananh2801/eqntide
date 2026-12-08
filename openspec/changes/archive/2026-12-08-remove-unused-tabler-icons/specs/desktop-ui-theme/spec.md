# Spec Delta

## MODIFIED Requirements

### Requirement: Consistent Tabler icon assignments across desktop views
The desktop application SHALL render Tabler UI icons across primary navigation, editor history controls, batch document conversion controls, and About metadata using theme-aware tinting while preserving existing button height tiers (`30px`, `24px`) and full-width secondary card layouts.

#### Scenario: Footer Undo and Redo controls display themed Tabler icons
- **WHEN** the editor footer renders in Light or Dark mode
- **THEN** the **Undo** and **Redo** buttons display `arrow-back-up` and `arrow-forward-up` icons tinted to match enabled or disabled theme foreground contrast at the `30px` standard button height

#### Scenario: Status bar navigation, Back buttons, Batch DOCX actions, and About metadata show assigned icons
- **WHEN** the user navigates between the editor, **Batch DOCX**, **Settings**, and **About** views
- **THEN** the status bar navigation buttons display `file-type-docx`, `settings`, and `info-circle`, and the **Back** buttons display `chevron-left` in both themes
- **AND** the **Batch DOCX** actions display `file` for **Add DOCX files…**, `folder` for **Add folder…**, `arrows-left-right` for **Convert**, `folder-open` for **Open output folder**
- **AND** the **About** metadata rows display `user` for **Author**, `license` for **License**, and `brand-github` for **GitHub**

#### Scenario: Batch DOCX empty queue shows controls without a drop zone
- **WHEN** the user opens **Batch DOCX** with no files queued
- **THEN** the view displays its Input and Options & Actions controls without an empty drop-zone frame or a `file-upload` icon
- **AND** dropping supported files continues to queue them for conversion
