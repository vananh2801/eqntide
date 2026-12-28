# Spec Delta

## ADDED Requirements

### Requirement: Atomic single-snapshot session status reads and typed PPTX packaging errors
Bridge `GET /session/:id` responses SHALL read all session fields from one consistent snapshot under a single lock acquisition, and PPTX packaging ZIP write failures in the engine SHALL propagate as structured ZIP errors rather than XML parse errors.

#### Scenario: Session status endpoint reads a consistent snapshot
- **WHEN** a client requests `GET /session/:id` while another thread updates or completes that session
- **THEN** the response reflects one coherent session snapshot (state, metadata, source app, operation, and action ID) from a single lock acquisition while preserving the existing HTTP JSON contract

#### Scenario: PPTX archive write failure reports a ZIP error category
- **WHEN** generating an OMML PPTX snippet encounters an archive write failure
- **THEN** the engine returns a ZIP error variant rather than wrapping it as an XML error
