# error-report-export Specification Delta

## MODIFIED Requirements

### Requirement: Error reports redact personal information and write atomically
Error report Markdown files and payloads SHALL exclude personal filesystem paths containing user directories (recording only document basenames), usernames, hostnames, bridge authentication tokens, and desktop single-instance IPC secrets, and report writes SHALL use atomic sibling temporary files inside the bundle directory so concurrent or interrupted writes never corrupt reports.

#### Scenario: Document paths and secrets are redacted from exported Markdown
- **WHEN** an error occurs while converting `/home/alice/private/exam.docx` or handling an authenticated bridge request
- **THEN** the exported `.md` file records only `exam.docx` (never `/home/alice/...`) and contains no `X-EqnTide-Token` value or OS username

#### Scenario: Desktop IPC secret is redacted from exported Markdown
- **WHEN** `eqntide-desktop` records an editor or URI diagnostic error while holding an active `ipc.secret` value
- **THEN** the exported `.md` file and inline text payloads MUST scrub any occurrence of the `ipc.secret` token to `<REDACTED>`
