# Spec Delta

## ADDED Requirements

### Requirement: Host-scoped add-in dialog localization and consistent locale code validation
Add-in localization generation SHALL emit only dialog messages applicable to each host (omitting slide-only messages such as `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides` from Word and WPS Writer, and omitting document-only messages such as `dialog.no_active_document` from PowerPoint and WPS Presentation), and CI SHALL explicitly run add-in locale and shared-source drift checks.

#### Scenario: Writer and Word add-ins exclude slide-only dialog entries
- **WHEN** `sync_addin_locales.py` generates localization tables for `word`, `wps-docs`, `powerpoint`, and `wps-slides`
- **THEN** `word` and `wps-docs` exclude `dialog.no_active_slide` and `dialog.omml_unsupported_in_slides`, while `powerpoint` and `wps-slides` exclude `dialog.no_active_document`

#### Scenario: Shared WPS and VBA add-in sources stay synchronized under CI drift checks
- **WHEN** shared WPS JavaScript modules, shared Ribbon icons, or shared VBA helpers under `addins/shared/` diverge from the checked-in add-in files
- **THEN** the automated drift verification script fails and identifies the out-of-sync add-in target
