# Spec Delta

## MODIFIED Requirements

### Requirement: Category icon tooltips and accessibility labels
Each category button in the sidebar SHALL render its first assigned Tabler category icon and expose the category name as its accessible name in both sidebar modes. Category-name hover tooltips SHALL appear only when the sidebar is collapsed and labels are hidden; expanded sidebar category buttons SHALL NOT show hover tooltips.

#### Scenario: Hovering over a category icon reveals its category name
- **WHEN** the sidebar is collapsed and the user hovers the pointer over any category button
- **THEN** a tooltip displays the same human-readable category name used by the expanded button label

#### Scenario: Hovering over an expanded category button does not show a tooltip
- **WHEN** the sidebar is expanded and the user hovers the pointer over any category button, including its icon or label
- **THEN** no hover tooltip is displayed for that button
- **AND** its category name remains visible beside the icon

#### Scenario: Category accessible names remain available in both modes
- **WHEN** the sidebar is rendered in expanded or collapsed mode
- **THEN** every category button exposes its human-readable category name to assistive technology

#### Scenario: Tooltip behavior follows sidebar mode changes
- **WHEN** the user changes the sidebar between expanded and collapsed mode and then hovers a category button
- **THEN** the button shows a category-name tooltip only in collapsed mode, without requiring an application restart
