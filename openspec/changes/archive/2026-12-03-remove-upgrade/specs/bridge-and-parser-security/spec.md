## ADDED Requirements

### Requirement: Bridge removes HTTP document-mutation endpoint
The local HTTP bridge SHALL NOT expose `POST /convert/document` for mutating `.docx` files on disk over HTTP, while preserving in-process `.docx` validation and conversion services for `eqntide-cli` and `eqntide-desktop`.

#### Scenario: Removed document conversion route returns not found
- **WHEN** a client sends an authenticated request to `POST /convert/document`
- **THEN** the bridge MUST return HTTP 404 without reading or modifying any `.docx` file on disk

## MODIFIED Requirements

### Requirement: Local HTTP bridge requires host, origin, and token validation
The local HTTP bridge SHALL require every incoming request to include a `Host` header resolving to a local loopback address (`127.0.0.1`, `localhost`, or `::1`), SHALL reject untrusted or `null` `Origin` headers, SHALL require `https://` for non-loopback allowed origins, and SHALL require a valid per-user authentication token on all state-changing, session-reading, logging, and conversion endpoints (except `GET /health` and CORS `OPTIONS` preflight).

#### Scenario: Missing Host header or DNS rebinding Host is rejected
- **WHEN** a client sends an HTTP/1.0 request with no `Host` header or a request with `Host: attacker.example:17890`
- **THEN** the bridge MUST reject the request with HTTP 403

#### Scenario: Untrusted or null Origin is rejected
- **WHEN** a browser page or sandboxed iframe sends a request with `Origin: null` or `Origin: https://evil.example` or `Origin: http://office.com`
- **THEN** the bridge MUST reject the request with HTTP 403 and MUST NOT emit wildcard `Access-Control-Allow-Origin: *`

#### Scenario: Unauthenticated API request is rejected while synchronized clients succeed
- **WHEN** a client calls `/session/open`, `/session/:id`, `/session/:id/update`, `/convert/snippet`, `/convert/flat-opc-batch`, or `/window/show` without a valid per-user token
- **THEN** the bridge MUST return HTTP 401
- **AND WHEN** the Desktop app, Word VBA template, or WPS JS Add-in supplies the current user's token
- **THEN** the bridge MUST accept the request and return normal conversion/session responses

## REMOVED Requirements

### Requirement: Document conversion endpoint restricts output targets
**Reason**: The HTTP `POST /convert/document` bridge route is removed alongside the Word/WPS add-in Upgrade commands.
**Migration**: Offline `.docx` file conversion and `.docx` extension validation remain enforced in `eqntide::service::convert_document_with_cancel_and_diagnostics` for `eqntide-desktop` Batch Converter and `eqntide-cli`.
