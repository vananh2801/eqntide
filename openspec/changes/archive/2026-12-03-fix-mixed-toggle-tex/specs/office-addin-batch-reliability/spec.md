# Spec Delta

## ADDED Requirements

### Requirement: Mixed OMML and MathType Toggle LaTeX in Word and WPS Writer
When a user highlights a range containing OMML equations, MathType equations, or both in Microsoft Word or WPS Writer and invokes Toggle LaTeX, the add-in SHALL convert every valid equation of both types to delimited LaTeX in a single action without leaving behind unwrapped OMML text or invalidating remaining equations in the selection.

#### Scenario: Mixed MathType and OMML in the same WPS Writer paragraph convert cleanly
- **WHEN** a user selects a WPS Writer paragraph containing a MathType OLE equation followed by a native OMML equation (or interleaved MathType and OMML equations) and invokes Toggle LaTeX
- **THEN** the add-in converts all MathType equations and all OMML equations to delimited LaTeX without raising a document-changed or signature-mismatch error
- **AND** surrounding prose and punctuation remain intact with accurate aggregate Found, Converted, and Skipped/Errors counts

#### Scenario: Mixed MathType and OMML in Microsoft Word replace OMML without leftover text
- **WHEN** a user selects a Microsoft Word range containing both MathType inline shapes and native OMML equations (including equations at the start or end boundaries of the selection) and invokes Toggle LaTeX
- **THEN** every MathType inline shape and every OMML equation is replaced cleanly by its delimited LaTeX text
- **AND** no unwrapped plain-text remainder of any OMML equation remains in the document after replacement

#### Scenario: Single-type selection continues to convert reliably
- **WHEN** a user selects a range containing only OMML equations or only MathType equations in Word or WPS Writer and invokes Toggle LaTeX
- **THEN** all valid equations in the selection convert to delimited LaTeX cleanly with no leftover equation text or errors
