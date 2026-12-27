# Spec Delta

## ADDED Requirements

### Requirement: Stable shortcut results while scrolling
The Keyboard Shortcuts view SHALL reuse unchanged search and category results during scrolling. A committed change affecting the results SHALL take effect in the next displayed view, including while the user is scrolling.

#### Scenario: Browsing an open category menu
- **WHEN** All categories is active and the user scrolls the open filter menu without selecting a new category
- **THEN** the table behind the menu retains its results, selection and scroll position
- **AND** browsing the menu causes no repeated full catalog filtering

#### Scenario: Scrolling the shortcut table
- **WHEN** the user scrolls a filtered list without changing its query, category, language or shortcuts
- **THEN** newly visible rows display the correct previews, bindings and actions without repeating a full search

#### Scenario: Updating a filter or binding while scrolled
- **WHEN** a search, committed category choice, language switch, assignment, clear, conflict resolution or reset changes the matching rows
- **THEN** the table immediately shows the current matches in catalog display order and keeps the scroll position within the new bounds
- **AND** an empty result set shows the localized empty state with no stale rows or row actions
