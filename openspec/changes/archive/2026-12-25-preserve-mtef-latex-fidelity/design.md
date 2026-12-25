# Design

## Context

Desktop canvas edits call to_latex(), but session updates currently send MathML alone. Style inference can merge adjacent commands and omit explicit italics. The v5 decoder skips record 102. All 14 Toggle TeX samples in text1_mathtype.docx carry source in both OLE and WMF. The edited sample in text2_mathtype.docx dropped that record. These observations describe the samples only.

## Goals / Non-Goals

Retain explicit groups through save, reopen and partial editing. Keep the equation usable without comments. Exclude byte-for-byte whitespace reproduction, reconstruction of lost accents, changes to OMML storage and fixes to third-party rendering.

## Decisions

1. Separate literal mtext encoding from math symbol mapping. Emit TF_TEXT for ordinary literal characters with their original codes, including ASCII hyphens, digits, delimiters and Vietnamese. Preserve existing space conventions and specialized handling of genuine math symbols. Guessing groups from adjacent punctuation would change real mixed math.
2. Carry optional committed source alongside MathML through desktop and bridge. Bind it to the current editor revision. Retain explicit command and group boundaries for unchanged subtrees across canvas changes, including nested styles and undo. Regenerate changed parts using the existing serializer. Always regenerating the entire expression would lose explicit mathit and adjacent groups. Exclude pending drafts.
3. Use one core MTEF builder for interactive and generated output. Write record 102 after the v5 header with an MTEF unsigned length covering two NUL-terminated strings, TeX Input Language and source. Verify ASCII framing against samples. Require a lossless roundtrip for non-ASCII data and test actual MathType compatibility before selecting a Unicode representation. Omit unrepresentable comments rather than substitute characters. Reuse the same bytes for OLE and embedded previews. An OLE-only stream would miss preview readers.
4. Decode the body independently. Treat comments as untrusted bounded data. Parse candidates using existing limits and compare normalized structure, text, operators, scripts and effective styles against the body. Allow documented encoding differences such as TF_TEXT for MathType roman spans and default italic variables. Reject ambiguous mismatches. Compare against the live editor tree on write too. Retain existing preview-first precedence (with legacy headerless preview repair against paired OLE, and OLE fallback when the preview is missing or unreadable) so broken OLE links cannot substitute an unrelated equation for the visible preview; validate any candidate source comment against the decoded body of the chosen stream and reject stale or mismatched comments. Restore verified source to the desktop buffer even when MathML is supplied.

## Risks / Trade-offs

- Source parsing adds batch cost. Validate once per equation and reuse the result.
- External applications may remove comments. Keep body-only decoding independent and never infer lost command boundaries.
- A malformed length can obscure the body. Follow bounded parser errors if framing cannot be recovered safely.

## Migration Plan

Ship tolerant reads first, then enable writes across producers. Existing files need no rewrite. Roll back by disabling comment emission and retaining ordinary body decoding.
