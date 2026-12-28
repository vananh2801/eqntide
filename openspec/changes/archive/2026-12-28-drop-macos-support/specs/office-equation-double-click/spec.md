## MODIFIED Requirements

### Requirement: Authenticated bridge host-capability endpoint reports MathType OLE availability
The local bridge (`eqntide-bridge`) SHALL expose an authenticated `GET /host/capabilities` endpoint returning JSON containing `mathtype_ole_installed` (`boolean`). On non-Windows platforms it SHALL return `false`; on Windows it SHALL probe read-only COM class registration for `Equation.DSMT4` and verify the registered server executable exists on disk, caching the result for a bounded interval so WPS Writer on Windows can synchronize MathType priority before double-click events occur.

#### Scenario: Authenticated capability check reports MathType availability
- **WHEN** an authenticated client sends `GET /host/capabilities` with a valid `X-EqnTide-Token`
- **THEN** the bridge responds with HTTP `200` and JSON `{"mathtype_ole_installed": <bool>}`
- **AND** on Linux the reported value is `false`
