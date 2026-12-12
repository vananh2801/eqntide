# Spec Delta

## MODIFIED Requirements

### Requirement: Mixed OMML and MathType Toggle LaTeX in Word and WPS Writer
When a user highlights a range containing OMML equations, MathType equations, or both in Microsoft Word or WPS Writer and invokes Toggle LaTeX, the add-in SHALL convert every valid equation of both types to delimited LaTeX in a single action without leaving behind unwrapped OMML text, duplicated original equations, or invalidating remaining equations in the selection.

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

#### Scenario: Dual or overlapping equation representations convert once
- **WHEN** a single selected equation is exposed through overlapping host ranges, both `InlineShapes` and `Fields`, or a dual MathType/OMML container
- **THEN** the add-in deduplicates the representations using full source bounds before queueing batches
- **AND** the equation converts into exactly one delimited LaTeX formula instead of two

## ADDED Requirements

### Requirement: Table-cell and boundary OMML Toggle LaTeX replacement avoids duplicating the source line
WPS Writer OMML paragraph replacement SHALL exclude structural end-of-cell markers and final document paragraph breaks before calling `InsertXML`, and SHALL verify surrounding boundaries, break integrity, and OMML removal before committing.

#### Scenario: Multiple OMML lines inside a WPS Writer table cell toggle cleanly including the final cell line
- **WHEN** a user selects two or more OMML equation lines inside a WPS Writer table cell (whether `\r\u0007` is exposed as separate units or a single atomic range unit) and invokes Toggle LaTeX
- **THEN** every line, including the final line before `\r\u0007`, is replaced in place with its delimited LaTeX text while boundary suffixes up to `Math.min(curEnd, newTargetEnd + 32)` remain intact
- **AND** the final original OMML line is not left behind underneath a newly inserted LaTeX line

#### Scenario: Mixed MathType/OMML Phase 2 re-scan and paragraph XML indexing preserve exact equation boundaries
- **WHEN** WPS Writer transitions from Phase 1 MathType replacement to Phase 2 OMML replacement or rewrites paragraph XML containing nested `<m:oMath>` or `<mc:AlternateContent>` nodes
- **THEN** Phase 1 replacements use the full `sourceEnd` bound and keep Phase 2 selection bounds aligned without dropping trailing OMMLs or crossing outside the original selection
- **AND** paragraph XML replacement indexes only active top-level `<m:oMath>` nodes corresponding to host `OMaths`
