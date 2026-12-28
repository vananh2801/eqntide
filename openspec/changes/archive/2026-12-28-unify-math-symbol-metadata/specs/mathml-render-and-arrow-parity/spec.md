# Spec Delta

## ADDED Requirements

### Requirement: Unified extensible arrow classification across OMML, MTEF, rendering, and editor navigation
All supported extensible and labeled arrows (including `↤`, `⟼`, and `⟻` alongside standard single, double, harpoon, and opposing arrows) SHALL share one canonical arrow classification across OMML encoding/decoding, MTEF encoding, layout rendering, and editor caret-stop navigation.

#### Scenario: Maps-to and long arrows preserve extensible labeled arrow semantics in OMML and MTEF
- **WHEN** a labeled arrow equation using `↤`, `⟼`, or `⟻` with overscript or underscript labels is converted to OMML or MTEF and roundtripped
- **THEN** OMML encoding/decoding, MTEF encoding, and layout rendering all classify it as an extensible labeled arrow rather than falling back to an unstretched base operator

#### Scenario: Editor caret stops match renderer arrow and accent classifications
- **WHEN** the user navigates through a labeled arrow, decorative under/over accent, evaluation bar, or big operator in the visual equation editor
- **THEN** caret-stop placement and deletion behavior follow the same structural classification used by the layout engine without diverging for newly added symbols
