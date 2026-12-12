# Spec Delta

## ADDED Requirements

### Requirement: Bulk Flat OPC extraction matches host AlternateContent visibility
When extracting equations in bulk from Flat OPC `<pkg:package>` payloads (`OMaths` or `InlineShapes`), the converter SHALL honor `mc:AlternateContent` fallback semantics for custom unrecognized `Requires` tokens such as `Requires="mtype"` so the extracted container list matches the equations rendered by Word and WPS Writer.

#### Scenario: Dual MathType and OMML AlternateContent extracts as rendered OMML when Choice requires mtype
- **WHEN** a Flat OPC range contains an `<mc:AlternateContent>` element whose `<mc:Choice>` specifies `Requires="mtype"` (embedding an `<o:OLEObject>`) and whose `<mc:Fallback>` contains an `<m:oMath>`
- **THEN** `FlatOpcTargetKind::OMaths` extracts the `<m:oMath>` from `<mc:Fallback>` while `FlatOpcTargetKind::InlineShapes` does not falsely count the hidden `Requires="mtype"` choice branch
- **AND** standard recognized `<mc:Choice Requires="w14">` elements continue to prefer `<mc:Choice>`
