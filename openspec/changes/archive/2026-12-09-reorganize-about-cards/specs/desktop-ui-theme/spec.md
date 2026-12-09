# Spec Delta

## MODIFIED Requirements

### Requirement: Full-width secondary tab layouts
The desktop application SHALL render the **Batch DOCX**, **Settings**, and **About** views at the full available central-panel width, framing their primary sections in full-width card surfaces without horizontal auto-shrinking or left-clustering.

#### Scenario: Settings cards and scrollbars span the full window width
- **WHEN** the user opens the **Settings** tab at the supported minimum window size or wider
- **THEN** all setting section cards (`Appearance`, `App background`, `Startup focus`, and palette shortcuts) and the vertical scroll area expand to match the full available central-panel width

#### Scenario: About metadata renders inside a full-width card
- **WHEN** the user opens the **About** tab at the supported minimum window size or wider
- **THEN** the application logo, version, description, and metadata render inside the first full-width card aligned with the central-panel width
- **AND** author, license, and the repository hyperlink form the third row below the description in the text column to the right of the logo, wrapping when needed and preserving their assigned theme-aware icons

#### Scenario: Batch DOCX controls and empty state fill the central panel width
- **WHEN** the user opens the **Batch DOCX** tab with no files queued or with files queued
- **THEN** the batch control bar sits inside a full-width card surface, and the drop-zone empty state or scrollable file list spans the matching full central-panel width

#### Scenario: About uses three cohesive cards matching Settings
- **WHEN** the user views **About** in Light or Dark mode with a Solid or Image background
- **THEN** exactly three full-width cards appear vertically in this order: application information, **Updates**, and **Support & error reports**
- **AND** card fills, corner radii, padding, and vertical gaps match Settings cards, without an enclosing card or separator lines between cards
- **AND** each section heading appears once, with update controls and any check results contained in **Updates**
- **AND** one repository hyperlink remains in application information and one **Report an Issue on GitHub** action remains in **Support & error reports**, serving their distinct destinations

#### Scenario: Support groups issue reporting with the report folder
- **WHEN** the user views the **Support & error reports** card
- **THEN** the resolved folder path appears directly below the card heading without an additional **Error report folder** subheading, followed by **Open folder**, **Choose folder…**, and **Reset default** actions in that order, with **Report an Issue on GitHub** below the folder controls
- **AND** the path indicates when the default directory is active, wraps within the card for long paths, and the action row wraps when needed without horizontal overflow
- **AND** folder controls appear only in this card, without a separate duplicate **Support** or **Error Reports** section

#### Scenario: About cards remain accessible when content grows
- **WHEN** long metadata, a long report path, or inline update feedback makes **About** exceed the available height
- **THEN** all three cards remain aligned to the available content width and accessible through the page's vertical scrolling without overlapping each other or the navigation controls
- **AND** when the content fits, the page uses the full viewport width and shows no vertical scrollbar, including immediately after returning from Settings
