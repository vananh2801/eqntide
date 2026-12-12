# Spec Delta

## ADDED Requirements

### Requirement: Bridge releases completed Ready session payloads promptly
The local HTTP bridge SHALL release or evict heavy equation payloads (`flat_opc`, `omml`, `mathml`, and artifact paths) stored in `SessionState::Ready` entries promptly after delivery acknowledgment or a short post-ready grace period, rather than retaining completed session payloads for the full active waiting-session TTL.

#### Scenario: Acknowledged or completed editing session frees its payload immediately
- **WHEN** an add-in finishes applying a `Ready` editing session and acknowledges or closes the session (or the short post-delivery grace period expires)
- **THEN** the bridge removes the completed session or clears its heavy `flat_opc` and `omml` payloads from memory
- **AND** active `Waiting` sessions remain retained up to the waiting-session TTL so slow user edits are never dropped prematurely

#### Scenario: Transient disconnect during wait delivery remains recoverable within grace window
- **WHEN** `/session/:id/wait` returns a `Ready` payload and the client has not yet acknowledged receipt
- **THEN** the `Ready` session remains available for a brief post-delivery grace window before automatic eviction
