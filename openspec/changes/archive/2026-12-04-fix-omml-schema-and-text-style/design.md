# Design

## Context

See `proposal.md` for motivation and the two delta specs for behavior. The shared OMML encoder feeds direct snippets, Flat OPC, PPTX, and MathML-to-OMML DOCX conversions. Fixes belong at that shared boundary rather than in individual Office adapters.

`encode_mover` and `encode_munder` currently return bare limit elements for childless nodes. `encode_mtable` normalizes minimum dimensions and pads ragged rows but has no maximum-dimension guard. `encode_run` calculates math variants but suppresses them for `mtext` after commit `6adbaa3`; the decoder's normal-text branch reads math styling and does not recover WordprocessingML bold or italic properties.

Design is included because this fix spans encoding, decoding, font augmentation, and shared conversion callers, and needs an explicit policy for oversized matrices.

## Goals / Non-Goals

**Goals:** Keep the existing shared conversion architecture, preserve text and supported styles, and return either structurally valid output for the identified cases or an existing conversion error.

**Non-Goals:** No general MathML validator, new public error variant, new service status-code policy, matrix truncation, or changes to the semantics of ordinary math-mode tokens. Script-family styling for normal text remains outside the guaranteed four text variants; it must still obey the normal-text property choice.

## Decisions

### 1. Emit required empty arguments for childless limits

Build `m:limUpp` and `m:limLow` with `m:e` followed by `m:lim` when their MathML input has no children. Empty arguments are valid and preserve the encoder's existing tolerance for missing slots. Keep the populated and one-child paths intact.

Rejecting all incomplete MathML would broaden parser policy. Dropping the object would erase its structural intent. Returning a bare limit element is invalid according to the required particle sequence in the [Open XML SDK math schema](https://raw.githubusercontent.com/dotnet/Open-XML-SDK/main/data/schemas/schemas_openxmlformats_org_officeDocument_2006_math.json).

### 2. Guard matrix dimensions before building cell output

Count supported `mtr` rows and the maximum number of `mtd` cells in any row, using the same filtering already used for emission. Reject more than 256 rows or 64 columns through the existing `Result` error path, using `Error::Xml` with a message naming the exceeded dimension and limit. Check before allocating per-column properties, encoding cells, or padding rows. Recursive encoding naturally applies the same rule to nested matrices.

The limits follow `CT_M` and `CT_MR` in the schema linked above. Retain the current one-row/one-cell minimum normalization and padding for supported ragged matrices. Silent truncation loses mathematical content; splitting into multiple matrices changes meaning. No new dependency or public signature is needed.

Existing callers propagate encoding errors. Preserve their current classification and equation isolation rather than changing HTTP error codes or preflight policies in this patch. Test that a failing encode never returns invalid XML as a successful result.

### 3. Separate normal-text semantics from text formatting

Continue emitting only `m:nor` in the math run property choice for `mtext`. For explicit `normal`, `bold`, `italic`, and `bold-italic`, encode text styling in a single `w:rPr` between `m:rPr` and `m:t`. Express both enabled and disabled style axes explicitly so parent formatting cannot turn an explicit normal or italic-only span into bold text. Apply equivalent complex-script properties where needed so Latin and complex-script text use the same intended style.

Extend the normal-text decoding branch to read WordprocessingML on/off properties, including empty elements and explicit false values, and recover the corresponding MathML variant. Preserve the existing fallback handling for legacy math-style normal-text input when no explicit WordprocessingML style axis is supplied; explicit WordprocessingML values take precedence. Leave math-mode token decoding unchanged.

Removing `m:nor` would change text spacing and token semantics. Reintroducing `m:sty` beside it recreates the invalid schema choice. WordprocessingML properties are supported by [math run properties](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.math.run.runproperties?view=openxml-3.0.1).

### 4. Preserve font augmentation and test the shared boundaries

Keep one `w:rPr` per run when applying math font or size after text styling. Font and size helpers must merge properties without deleting bold/italic metadata or placing `w:rPr` after `m:t`.

Add assertions for required child order, dimension boundaries and rejection, and text-style roundtrips. Include styled Vietnamese text, boundary spaces, and whitespace-only text. Exercise a direct conversion service path and packaged OMML output through existing test helpers, with an oversized matrix rejected at the shared encoder. Retain the recent empty-matrix and shape-ID regression tests.

## Risks / Trade-offs

- Previously successful oversized-matrix conversion becomes an error -> Include exact boundary cases and confirm callers propagate failure without returning a partial successful result.
- Decoder precedence can change legacy formatting -> Preserve legacy fallback behavior and test explicit false WordprocessingML style values alongside absent properties.
- Font/size augmentation can overwrite new styling -> Test styles before and after applying both helpers, including repeated application.
- XML-level checks cannot establish Word rendering behavior -> Treat schema and Rust tests as the automated evidence; record a Windows Word smoke check separately if that environment is available, without claiming it happened otherwise.

## Migration Plan

No stored-data migration or release packaging is needed. Implement and verify through the existing shared codecs and callers. Rollback is a normal code revert; no generated documents are rewritten automatically.
