# Spec Delta

## ADDED Requirements

### Requirement: Unchanged idle preferences remain untouched
The desktop application SHALL leave the preferences file unchanged when no persisted preference value has changed and no previous preference save remains pending. Idle rendering, caret blinking, focus transitions, and passive hover SHALL NOT create recurring preference writes.

#### Scenario: Idle canvas preserves the preferences file
- **WHEN** the editor remains idle after pending preference saves and startup work finish
- **THEN** caret updates and unchanged UI passes do not rewrite or replace the preferences file

#### Scenario: Hover and focus transitions preserve preferences
- **WHEN** the user hovers over sidebar or palette controls, moves the pointer outside the window, or changes window focus without editing a persisted preference
- **THEN** the preferences file is neither rewritten nor replaced

#### Scenario: Re-selecting an unchanged preference does not save again
- **WHEN** the user selects an already active category or output target with no pending preference changes
- **THEN** the application preserves the preferences file while retaining the expected selection and editor focus behavior

#### Scenario: Actual preference changes still save immediately
- **WHEN** the user selects a different palette category or commits another persisted preference change
- **THEN** the application retains immediate atomic persistence, including existing pointer-release coalescing for drag edits, and performs no recurring saves after the change settles
