## Context
Office exposes paragraph and soft breaks while egui splits on LF.

## Goals / Non-Goals
Preserve logical lines on Insert, Toggle and Edit. Retain delimiter-adjacent breaks in verified multiline bodies. Keep generated math serialization unchanged where original formatting is unavailable.

## Decisions
Scan original text for stable offsets. Normalize the extracted compiler input and text entering Desktop, including clipboard and existing metadata. Keep low-level PNG and tag codecs lossless. Normalize CRLF first to avoid doubled blank lines.

## Risks / Trade-offs
Mixed input can change byte length. Keep raw spans separate and test Unicode prefixes and comments. Existing documents require no migration.

## Host behavior verified on Windows 10
Word can leave an extra paragraph when Range.Delete removes a multiline block after a staged picture. Clearing the exact range through its Text property preserves the final paragraph mark. Slide hosts must use display delimiters for multiline equations because the inline scanner stops at paragraph boundaries.

The scanner keeps the full multiline body, including breaks beside display delimiters. The conversion service verifies that body against the parsed equation before embedding it. Single-line padding still uses the existing trimming rules.
