# Spec Delta

## ADDED Requirements

### Requirement: Office and WPS add-ins delegate LaTeX analysis and chunked batch toggling to the Rust bridge
The Word VBA, PowerPoint VBA, WPS Writer JS, and WPS Slides JS add-ins SHALL delegate LaTeX delimiter scanning and bare-formula detection to `POST /analyze/latex`, SHALL dispatch multi-equation Toggle LaTeX conversions through size-bounded chunks to `POST /convert/snippets` carrying a shared `action_id` and `source_app`, and SHALL keep host code focused on selection inspection, range replacement, Undo records, font continuation, and shape placement.

#### Scenario: Multi-formula Toggle LaTeX in Word or WPS uses chunked batch conversion with one action ID
- **WHEN** a user selects a range containing many delimited LaTeX formulas or equations in Word, PowerPoint, WPS Writer, or WPS Slides and invokes Toggle LaTeX
- **THEN** the add-in obtains formula spans via `POST /analyze/latex` (when scanning text), sends conversion payloads in size-bounded chunks to `POST /convert/snippets` with a single `action_id` for the click, and applies returned results in reverse document order while preserving UI responsiveness

#### Scenario: Host-side add-in errors are forwarded to the centralized bridge diagnostic endpoint
- **WHEN** an Office or WPS add-in encounters a host COM/DOM insertion or macro/script error during Toggle LaTeX, Insert, or Edit while the bridge is reachable
- **THEN** the add-in posts a structured error event to `POST /diagnostics/client-error` carrying the active `action_id` or `session_id`, `source_app`, and `operation` before presenting the user alert
