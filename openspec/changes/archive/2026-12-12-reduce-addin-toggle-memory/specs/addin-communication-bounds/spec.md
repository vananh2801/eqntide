# Spec Delta

## ADDED Requirements

### Requirement: Add-ins compact Flat OPC XML before host parsing, signature hashing, and recovery retention
Office macros and WPS Writer add-ins SHALL strip bloated non-equation Flat OPC parts (such as styles, font tables, themes, numbering, settings, document properties, and custom XML) before parsing XML into a DOM tree, computing mutation or source signatures, inspecting selection pictures, or retaining failure recovery snapshots, and SHALL use bounded hashed signatures rather than embedding full base64 binary payloads inside recursive string concatenation.

#### Scenario: Mutation capture and shape inspection strip boilerplate Flat OPC parts before processing
- **WHEN** Word VBA or WPS Writer captures a mutation snapshot, classifies an ambiguous inline shape, or checks a selected picture on selection change
- **THEN** the add-in strips non-equation Flat OPC boilerplate parts before parsing XML or computing signatures
- **AND** equation core parts, relationships, OLE embeddings, and equation preview media remain intact for equivalence verification

#### Scenario: Word equation signature avoids full-base64 inlining and quadratic concatenation
- **WHEN** Word VBA computes a source signature for a MathType OLE or EMF equation
- **THEN** it hashes referenced binary streams into fixed-size digests instead of embedding raw base64 payloads into recursive string concatenation

### Requirement: Presentation text replacements capture uniform formatting runs
PowerPoint VBA and WPS Presentation JS add-ins SHALL capture and restore text formatting across delimited LaTeX spans by grouping contiguous characters with identical formatting into uniform runs rather than allocating per-character COM snapshots and property dictionaries.

#### Scenario: Long delimited LaTeX formula in PowerPoint or WPS Slides snapshots by run
- **WHEN** PowerPoint or WPS Presentation toggles a delimited LaTeX formula containing many identically formatted characters
- **THEN** the add-in captures formatting per uniform run rather than instantiating COM font/color/action snapshots for every individual character
- **AND** mixed-formatting spans within the formula still record and restore each distinct run boundary accurately on recovery

### Requirement: Add-ins release idle UI timers, transient DOM elements, and single-item request contexts
Add-ins SHALL stop polling timers and release idle task pane resources when batch actions finish or fail, SHALL remove dynamic token-loader `<script>` tags after load/error, SHALL reuse shared helper instances within an action, and SHALL bound every single-item conversion request with an explicit timeout.

#### Scenario: Token refresh and single-item Toggle TeX clean up after completion or timeout
- **WHEN** a WPS add-in refreshes `bridge-token.js` or runs a single-item `/convert/snippet` Toggle LaTeX request
- **THEN** the token loader removes its transient `<script>` node after `onload` or `onerror`
- **AND** the `/convert/snippet` request uses an explicit timeout so a stalled bridge cannot pin `g_currentAction` and host range wrappers indefinitely
