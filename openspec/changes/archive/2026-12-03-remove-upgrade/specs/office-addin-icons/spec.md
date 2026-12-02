## ADDED Requirements

### Requirement: Distinct per-action Ribbon icons in WPS Writer add-in
The WPS Writer JS add-in (`wps-addin/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all four Ribbon buttons (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) without bundling obsolete upgrade taskpane files.

#### Scenario: WPS Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs

## MODIFIED Requirements

### Requirement: Distinct per-action Ribbon icons in Microsoft Word template
The generated Microsoft Word global template (`word-template/EqnTide.dotm`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` (derived from `assets/icons/sources/tabler/`) for each Ribbon command button rather than reading from `wps-addin/` or reusing a single shared logo image.

#### Scenario: Word customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `word-template/build_dotm.py` generates `EqnTide.dotm`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

## REMOVED Requirements

### Requirement: Distinct per-action Ribbon and taskpane icons in WPS Office add-in
**Reason**: The WPS upgrade HTML taskpane (`wps-addin/taskpane.html`, `taskpane.css`, `taskpane.js`), `btnUpgradeLegacy`, and `arrow-big-up-lines` Ribbon icon are removed.
**Migration**: Covered by `Distinct per-action Ribbon icons in WPS Writer add-in`, which maps all four WPS Writer Ribbon control IDs (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) to distinct `32x32` PNG icons.
