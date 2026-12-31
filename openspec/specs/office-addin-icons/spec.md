# office-addin-icons Specification

## Purpose

Defines distinct Tabler-derived icons across the Microsoft Word `.dotm` template and WPS Office JS add-in (Ribbon and taskpane), together with third-party Tabler Icons attribution and distribution packaging compliance.

## Requirements

### Requirement: Distinct per-action Ribbon icons in Microsoft Word template
The generated Microsoft Word global template (`addins/word/EqnTide.dotm`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` (derived from `assets/icons/sources/tabler/`) for each Ribbon command button rather than reading from `addins/wps-docs/` or reusing a single shared logo image.

#### Scenario: Word customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `addins/word/build_dotm.py` generates `EqnTide.dotm`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

### Requirement: Distinct per-action Ribbon icons in WPS Writer add-in
The WPS Writer JS add-in (`addins/wps-docs/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all four equation Ribbon buttons (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) without bundling obsolete upgrade taskpane files.

#### Scenario: WPS Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs

### Requirement: Third-party Tabler Icons attribution and packaging
The repository SHALL document the Tabler Icons MIT license (`Copyright (c) 2020-2026 Paweł Kuna`, `assets/icons/sources/tabler/LICENSE.txt`) in `NOTICE` and `README.md`, and native distribution packages SHALL retain only runtime brand icons and the Tabler license notice in `icons/` without bundling build-time-only icon sources or desktop/palette pre-rendered assets.

#### Scenario: Attribution files and native packages include Tabler Icons license notice
- **WHEN** `NOTICE`, `README.md`, and native release staging (`scripts/packaging/package_native.py`) are inspected
- **THEN** `NOTICE` and `README.md` identify Tabler Icons, its copyright holder, MIT License, and `assets/icons/sources/tabler/LICENSE.txt`, and staged `icons/` contains `icon.png`, `icon.ico`, and `tabler-LICENSE.txt` while excluding `sources/`, desktop PNGs, and palette sprite atlases

### Requirement: Distinct per-action Ribbon icons in Microsoft PowerPoint add-in
The generated Microsoft PowerPoint add-in (`addins/powerpoint/EqnTide.ppam`) SHALL embed distinct `32x32` `#1D78B8` PNG icons from `assets/icons/generated/office-ribbon/` for each equation Ribbon command button (`btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, `btnBatchConverter`) under `customUI/images/`.

#### Scenario: PowerPoint customUI14 maps each Ribbon button to its assigned image relationship
- **WHEN** `addins/powerpoint/build_ppam.py` generates `EqnTide.ppam`
- **THEN** `customUI/customUI14.xml` and `customUI/_rels/customUI14.xml.rels` bind `btnInsertEquation` to `pencil-plus`, `btnEditEquation` to `edit`, `btnToggleLatex` to `tex`, and `btnBatchConverter` to `file-type-docx` as `32x32` PNG images under `customUI/images/`

### Requirement: Distinct per-action Ribbon icons in WPS Presentation add-in
The WPS Presentation JS add-in (`addins/wps-slides/`) SHALL return distinct `32x32` `#1D78B8` PNG icons per control ID from `GetImage(control)` for all Ribbon buttons and fall back to `assets/icon-32.png` for unrecognized IDs.

#### Scenario: WPS Slides Ribbon GetImage resolves distinct PNG assets by control ID
- **WHEN** WPS Presentation invokes `GetImage(control)` for `btnInsertEquation`, `btnEditEquation`, `btnToggleLatex`, or `btnBatchConverter`
- **THEN** it returns the control's dedicated PNG path (`pencil-plus`, `edit`, `tex`, or `file-type-docx` respectively), falling back to `assets/icon-32.png` only for unrecognized IDs
