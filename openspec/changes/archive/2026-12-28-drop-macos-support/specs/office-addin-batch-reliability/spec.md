## REMOVED Requirements

### Requirement: macOS bridge token discovery and cold-start parity in WPS add-in
**Reason**: macOS support is removed completely from EqnTide because no macOS hardware is available for real-device testing.
**Migration**: WPS JavaScript add-ins discover the per-user bridge authentication token and cold-start `eqntide://` only on Linux and Windows.
