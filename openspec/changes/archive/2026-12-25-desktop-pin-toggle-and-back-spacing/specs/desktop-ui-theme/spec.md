## ADDED Requirements

### Requirement: Uniform secondary-view Back spacing and outer margins
Secondary desktop views (**Batch DOCX**, **Settings**, and **About**) SHALL use uniform `12px` outer margins on all four sides (top, bottom, left, and right) and a uniform `12px` vertical gap between the shared **Back** button and the first content surface below it, while keeping the **Editor** tab's existing `8px` vertical panel padding unchanged.

#### Scenario: Back button and top content align across all secondary tabs
- **WHEN** the user switches between **Batch DOCX**, **Settings**, and **About** at the supported minimum window size or larger
- **THEN** the **Back** button shares identical top and left offsets (`12px` from the content area edges) across all three tabs
- **AND** the first card or workspace surface below **Back** starts at the same vertical offset (`12px` below **Back**) across all three tabs without doubled parent/child spacing

#### Scenario: Secondary-view bottom margins match horizontal margins without affecting Editor
- **WHEN** **Batch DOCX**, **Settings**, **About**, and **Editor** render in Light or Dark mode
- **THEN** **Settings** and **About** reserve `12px` below their scrollable content area above the status bar, matching **Batch DOCX**'s `12px` margin above the batch footer and all three tabs' `12px` left/right margins
- **AND** the **Editor** tab retains its `8px` vertical padding between the palette ribbon, Equation canvas, and footer
