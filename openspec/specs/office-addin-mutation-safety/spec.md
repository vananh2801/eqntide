# office-addin-mutation-safety Specification

## Purpose

Protect document content during equation insertion, editing and toggling in Word, PowerPoint, WPS Writer and WPS Presentation by retaining target identity, recovering failed replacements and rejecting stale asynchronous results.

## Requirements

### Requirement: Mutations retain the originating document and story
Word and WPS Writer SHALL preserve the originating document and specific story instance from discovery through mutation, formatting, verification and recovery. Equal numeric offsets or equal story types SHALL NOT authorize access to a different story instance. An unresolvable target SHALL remain unchanged.

#### Scenario: Header and body share the same offsets
- **WHEN** an equation in a header is edited or toggled and body text occupies the same numeric offsets
- **THEN** only the verified header target is eligible for replacement
- **AND** the body remains unchanged even if the host cannot resolve the header target

#### Scenario: Distinct sections expose headers of the same story type
- **WHEN** two section headers or two text frames contain targets with matching offsets and story types
- **THEN** conversion and recovery use the original story instance and do not substitute the other instance

#### Scenario: Story wrappers are missing or stale
- **WHEN** a host cannot retain or re-establish the originating story safely
- **THEN** the affected target is skipped with an actionable explanation before any mutation
- **AND** the add-in does not fall back to the main document story

### Requirement: Replacements preserve recoverable source content
Each replacement SHALL preserve the original text, equation content and supported formatting until its result is verified. A failed replacement SHALL remove artifacts it created and restore its own source changes. Recovery SHALL affect only the transaction's verified target and SHALL NOT undo unrelated user edits or earlier successful batch items.

#### Scenario: Import fails after source deletion
- **WHEN** source deletion succeeds but equation import or LaTeX insertion fails
- **THEN** the original source and supported formatting are restored in the original story or slide
- **AND** the target is counted as failed rather than converted

#### Scenario: Picture preparation or source removal fails
- **WHEN** a replacement picture cannot be prepared, or removing its source fails
- **THEN** the original source remains or is restored and the transaction removes its new picture
- **AND** no duplicate equation is reported as a successful replacement

#### Scenario: A mutation changes content and then throws
- **WHEN** a host mutation reports an error after partially changing the target
- **THEN** recovery examines the actual target state and restores only the verified transaction changes
- **AND** the add-in does not assume that an exception means no mutation occurred

### Requirement: Uncertain recovery stops further mutation
If the host prevents verified recovery, the add-in SHALL stop further mutations in that action, identify the affected target and report the recovery failure. It SHALL retain available recovery information and SHALL NOT count the failed target as converted or retry a destructive step against an uncertain target.

#### Scenario: Recovery import also fails
- **WHEN** both the replacement and restoration of the captured source fail
- **THEN** the action stops before modifying another target
- **AND** the user is told which target requires inspection and which earlier targets completed

### Requirement: Source content is revalidated before replacement
Before mutation, all four add-ins SHALL verify the originating document or presentation, story or slide, target identity and expected source content. A source changed by the user, deleted or ambiguously relocated SHALL remain untouched by the pending result. Equivalent host serialization changes SHALL NOT alone invalidate unchanged equation content.

#### Scenario: Text changes without changing length
- **WHEN** a pending conversion of `$x$ tail` finds `abc tail` at the original target
- **THEN** the add-in preserves `abc tail`, inserts no equation for that target and reports a source conflict

#### Scenario: Identical formulas exist elsewhere
- **WHEN** the original formula has moved or disappeared and another identical formula exists elsewhere
- **THEN** the add-in does not substitute the other formula using a text-only search

#### Scenario: Host rewrites relationship identifiers
- **WHEN** neighboring successful replacements change serialized relationship or part identifiers but the target equation content and owner remain equivalent
- **THEN** the unchanged target remains eligible for conversion

### Requirement: Session results belong to the current action
Each host SHALL apply session results only to their originating current action and captured target. Superseded, cancelled, closed or already applied actions SHALL reject late callbacks. Opening a later WPS editing session SHALL invalidate earlier pending session opens before their responses arrive.

#### Scenario: Session opens finish out of order
- **WHEN** session A is requested before B but A's open response arrives after B's
- **THEN** B remains the current session and A cannot replace or cancel B's wait
- **AND** the abandoned session is cancelled when its identifier becomes available

#### Scenario: A duplicate ready callback arrives
- **WHEN** a ready result is delivered more than once for the same action
- **THEN** at most one replacement is committed and later deliveries do not mutate the target

#### Scenario: Document or presentation changes during editing
- **WHEN** the originating owner closes or another document or presentation becomes active before a result is applied
- **THEN** the pending result does not modify the newly active owner
- **AND** returning later does not automatically revive an invalidated action

#### Scenario: Equivalent WPS document wrappers are returned
- **WHEN** WPS returns fresh wrappers for the same still-open document and the captured owner and target remain verifiable
- **THEN** the valid action remains usable without relying solely on JavaScript wrapper equality

### Requirement: Long-poll timeout does not finish a valid session
WPS Writer and WPS Presentation SHALL continue waiting after a normal bridge wait timeout while the originating session remains current. At most one wait request SHALL be active per session. Transport retries SHALL be bounded, and terminal failures SHALL clear local session state and surface an error without modifying the source.

#### Scenario: The user saves after more than five minutes
- **WHEN** one or more wait requests time out before the user saves a still-valid editing session
- **THEN** a subsequent wait receives the ready result and the equation is applied once

#### Scenario: Cancellation occurs during a timeout or retry
- **WHEN** the action is cancelled or superseded while another wait is being scheduled
- **THEN** no additional wait is started for that action and no late result changes the document

#### Scenario: Transport failures exhaust the retry allowance
- **WHEN** consecutive connection failures exhaust the configured retry allowance
- **THEN** the add-in ends the local wait with an explicit error and preserves the source

### Requirement: Mutation and event re-entry are serialized
Each host SHALL prevent overlapping mutation phases from interleaving against the same action context. VBA re-entry during an active macro SHALL leave its active context intact. WPS event handlers triggered by owned mutations SHALL NOT start recursive cleanup or invalidate the same transaction as an external edit.

#### Scenario: A VBA command is invoked during DoEvents
- **WHEN** another EqnTide mutation command is invoked while a Word or PowerPoint macro is active
- **THEN** the second invocation does not start a nested mutation or overwrite the first macro's target and request state

#### Scenario: WPS emits a change event during rollback
- **WHEN** an owned replacement or recovery emits host change events
- **THEN** the add-in completes that transaction without recursively correcting unrelated content

### Requirement: Batch results distinguish conversion from committed replacement
Batch summaries SHALL count each eligible target once and report conversion success only after its host replacement commits. Recoverable failures SHALL leave other verified targets eligible. Source conflicts or uncertain recovery SHALL stop the affected action with accurate converted and remaining counts.

#### Scenario: One host insertion fails in a mixed batch
- **WHEN** several formulas convert successfully but one host insertion fails and is restored
- **THEN** the restored target counts as failed and other verified targets can complete
- **AND** supported formulas, ordinary images and native OMML restrictions retain their existing behavior

#### Scenario: A later target becomes unsafe
- **WHEN** a source conflict is detected after earlier batch items committed
- **THEN** earlier completed items remain committed, later items are not mutated and the summary identifies the partial completion

### Requirement: Failed presentation edits retain original shape properties
If editing or toggling a presentation equation fails, the original shape SHALL retain its content, placement, dimensions, rotation, stacking order and any existing hyperlink, animation or group membership. A target whose recovery cannot be guaranteed SHALL be declined before destructive replacement.

#### Scenario: A transformed linked or animated equation cannot be replaced
- **WHEN** picture insertion or source deletion fails while editing a scaled, rotated, linked, animated or grouped equation
- **THEN** the original shape and its attached behavior remain unchanged and no replacement artifact is left behind
