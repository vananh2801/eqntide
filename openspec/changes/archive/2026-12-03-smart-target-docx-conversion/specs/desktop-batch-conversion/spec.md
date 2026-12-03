# Spec Delta

## ADDED Requirements

### Requirement: Smart two-target conversion selector
The desktop **Batch DOCX** target selector SHALL present exactly two smart target options — **`To OMML`** (`"omml"`) and **`To Modern MathType`** (`"mathtype"`) — without separate legacy-upgrade entries, and SHALL clamp any out-of-range persisted `batch_target` index safely back to the default target (`0`).

#### Scenario: Batch target dropdown displays only the two smart targets
- **WHEN** the user opens the target selector in the **Batch DOCX** tab
- **THEN** the dropdown lists **`To OMML`** and **`To Modern MathType`** as its only options

#### Scenario: Selecting a smart target converts mixed documents and uses canonical output naming
- **WHEN** the user selects **`To Modern MathType`** or **`To OMML`** and converts queued files or folders with overwrite disabled
- **THEN** all convertible source equation forms in each document (OMML, legacy Equation Editor / WMF, and existing MathType as applicable to the target) are converted in one run, and output folders/files use the canonical `mathtype` or `omml` target suffix

### Requirement: Independent Batch DOCX font size control with Auto default
The desktop **Batch DOCX** tab SHALL decouple batch conversion sizing from the Equation Editor's `font_pt` setting by providing a dedicated, persisted batch font size control defaulting to **`Auto`** (contextual per-equation sizing from each `.docx` document) with an optional **`Fixed`** point size override active for both **To OMML** and **To Modern MathType** runs.

#### Scenario: Changing Equation Editor font size does not affect Batch DOCX Auto sizing
- **WHEN** the user sets the Equation Editor footer font size to `72 pt` and runs Batch DOCX with **To Modern MathType** or **To OMML** while batch font size is **`Auto`**
- **THEN** the batch runner passes `font_pt: None` (Auto) rather than `72 pt`, so equations match each document's contextual font size

#### Scenario: User chooses a fixed Batch DOCX font size override
- **WHEN** the user switches Batch DOCX font size to **`Fixed`** (`14 pt`) and runs **To Modern MathType** or **To OMML**
- **THEN** the batch runner passes `font_pt: Some(14.0)`, persists the preference across restarts, and leaves the Equation Editor's `font_pt` unchanged
