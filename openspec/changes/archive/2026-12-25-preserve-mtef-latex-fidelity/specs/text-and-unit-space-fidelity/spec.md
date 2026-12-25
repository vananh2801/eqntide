# Spec Delta

## ADDED Requirements

### Requirement: Literal text in the MTEF body
EqnTide SHALL preserve ordinary literal text in MTEF independently of source comments, including Vietnamese letters, digits, punctuation, delimiters, spaces and ASCII operators. Adjacent mathematical content SHALL retain its own semantics.

#### Scenario: Mixed literal runs
- **WHEN** a single text run containing "(c.g.c)", "a, b!", "2026", "a+b=c", "50%", "10 cm" or "2025-2026" is encoded and decoded without source comments
- **THEN** the entire run remains text with the same literal characters, including the ASCII hyphen and percent sign

#### Scenario: Vietnamese text after math
- **WHEN** an equation ending in \text{ (điều kiện 1)} or \text{ Bước 1} is saved to MTEF and reopened in EqnTide without source comments
- **THEN** the leading space, accents, inner spaces, digits and punctuation survive inside a single text group
- **AND** the preceding math remains outside the text group
