# Spec Delta

## ADDED Requirements

### Requirement: Centralized add-in compute and diagnostic routes enforce bridge auth and batch bounds
The `/analyze/latex`, `/convert/snippets`, and `/diagnostics/client-error` bridge endpoints SHALL enforce the same loopback `Host`, `Origin`, per-user `X-EqnTide-Token` authentication, and `MAX_BODY_BYTES` request-size limits as existing API routes, and `/convert/snippets` SHALL enforce a bounded maximum item count per request.

#### Scenario: Unauthenticated compute or diagnostic request is rejected
- **WHEN** a client calls `POST /analyze/latex`, `POST /convert/snippets`, or `POST /diagnostics/client-error` without a valid per-user bridge token
- **THEN** the bridge MUST reject the request with HTTP 401

#### Scenario: Oversized snippet batch count is rejected before parallel execution
- **WHEN** an authenticated client submits a `/convert/snippets` payload whose item count exceeds the configured per-request batch limit
- **THEN** the bridge MUST reject the request with HTTP 400 without spawning batch work or writing temporary preview files
