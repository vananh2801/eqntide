# Spec Delta

## ADDED Requirements

### Requirement: Stable folder tree and guarded tooltips while scrolling
The **Batch DOCX** folder tree SHALL reuse its flattened row hierarchy and tree connector guides across frames while queued items and collapsed directory keys are unchanged, including during vertical scrolling, checkbox selection changes, and conversion outcome updates. Row, footer, and details tooltips SHALL avoid scheduling hover work or formatting deferred tooltip strings for off-pointer widgets while preserving pointer hover and AccessKit descriptions.

#### Scenario: Scrolling and updating selection or outcomes reuses the folder tree
- **WHEN** the user scrolls a populated **Batch DOCX** folder tree or updates file selection or conversion outcomes without changing queued items or collapsed directories
- **THEN** newly visible rows render with accurate labels, tree guides, selection states, and outcomes without rebuilding the folder tree

#### Scenario: Queue or collapse changes immediately rebuild the folder tree
- **WHEN** the user adds or clears files, updates a folder root, or expands or collapses a directory in the **Batch DOCX** tree
- **THEN** the displayed folder tree and connector guides immediately reflect the updated hierarchy

#### Scenario: Off-pointer batch rows skip tooltip work while preserving hover and accessibility
- **WHEN** visible **Batch DOCX** rows are not under the pointer and AccessKit is inactive
- **THEN** those rows avoid constructing deferred tooltip text or scheduling hover tooltips, while pointing at a row or enabling AccessKit still reveals full paths, control labels, and error tooltips
