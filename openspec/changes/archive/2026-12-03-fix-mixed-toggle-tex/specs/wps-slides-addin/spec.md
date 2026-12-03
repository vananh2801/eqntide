# Spec Delta

## ADDED Requirements

### Requirement: WPS Slides Toggle LaTeX safely skips native OMML in mixed selections
When a user invokes Toggle LaTeX in WPS Presentation on a selection containing unsupported native OMML equations alongside EqnTide picture equations or delimited LaTeX, the add-in SHALL leave native OMML equations untouched without error and without invoking unstable native OMML host APIs, while converting all supported MathType pictures and delimited LaTeX.

#### Scenario: Mixed selection of EqnTide pictures and native OMML converts all supported pictures
- **WHEN** a user selects both EqnTide MathType picture shapes and native OMML textboxes (or delimited LaTeX shapes) in WPS Presentation and invokes Toggle LaTeX
- **THEN** all supported EqnTide picture shapes and delimited LaTeX formulas convert cleanly
- **AND** unsupported native OMML shapes remain intact without causing script errors or reporting client errors

#### Scenario: Selection containing only unsupported native OMML leaves the slide unchanged
- **WHEN** a user selects only native OMML shapes without supported EqnTide pictures or delimited LaTeX in WPS Presentation and invokes Toggle LaTeX
- **THEN** the slide remains unchanged and the add-in presents a non-error informational notice without crashing or invoking native OMML APIs
