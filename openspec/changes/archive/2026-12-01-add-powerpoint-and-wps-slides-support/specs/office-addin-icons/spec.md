# Spec Delta

## ADDED Requirements

### Requirement: Distinct per-action Ribbon icons in Microsoft PowerPoint add-in
The generated Microsoft PowerPoint add-in (`powerpoint-template/EqnTide.ppam`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` for each Ribbon command button (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) under `customUI/images/`.

#### Scenario: PowerPoint customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `powerpoint-template/build_ppam.py` generates `EqnTide.ppam`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

### Requirement: Distinct per-action Ribbon icons in WPS Presentation add-in
The WPS Presentation JS add-in (`wps-slides-addin/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all Ribbon buttons and fall back to `assets/icon-32.png` for unrecognized IDs.

#### Scenario: WPS Slides Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS Presentation invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs
