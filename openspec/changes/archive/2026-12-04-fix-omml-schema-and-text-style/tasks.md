# Tasks

## 1. Required arguments for empty limits

- [x] 1.1 Add focused regressions and fix childless `mover`/`munder` encoding to emit `m:e` then `m:lim`; verify top-level and nested fraction/matrix cases, plus populated and one-child limit behavior, with targeted OMML encoder tests.

## 2. Matrix dimension guards

- [x] 2.1 Check supported row count and widest supported cell count before encoding or padding matrices, returning descriptive existing conversion errors above 256 rows or 64 columns; verify success at 256x1 and 1x64, failure at 257x1 and 1x65, and rejection of nested oversized matrices in encoder tests.
- [x] 2.2 Preserve empty and ragged matrix normalization and cover a widest row that is not the first row; verify exact cell contents, padded dimensions, and column-alignment properties with targeted encoder tests.

## 3. Normal-text style preservation

- [x] 3.1 Encode explicit normal, bold, italic, and bold-italic `mtext` styles in one WordprocessingML run-property element while retaining only `m:nor` in the math style choice; verify enabled/disabled style axes, property placement, exact text, and boundary-space preservation in encoder tests.
- [x] 3.2 Decode normal-text WordprocessingML bold/italic on/off properties into the matching MathML variants, preserving legacy fallback only for unspecified axes; verify all four variants, empty on/off elements, explicit false values, and ordinary math-mode token behavior in decoder and roundtrip tests.
- [x] 3.3 Verify font and size augmentation merges into styled run properties without losing style or creating duplicates; add focused roundtrip tests for Vietnamese text, boundary spaces, and whitespace-only text, including repeated helper application, and adjust helpers only if those tests expose a defect.

## 4. Shared conversion integration and verification

- [x] 4.1 Add shared conversion-path regressions through existing service and Flat OPC test helpers: verify required arguments for empty limits, style-preserving packaged OMML, and a failing result without invalid successful output for an oversized matrix; run the affected service, Flat OPC, and DOCX test suites, retaining the recent empty-matrix and shape-ID regressions.
- [x] 4.2 Review the final implementation using `.agents/skills/eqntide-precommit/SKILL.md` and pass all required workspace checks with zero warnings: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
- [x] 4.3 Run `openspec validate fix-omml-schema-and-text-style --strict` after implementation and record the automated validation results plus whether a Windows Word smoke check was available; claim Word compatibility testing only when representative generated output was actually opened there.


## Validation results (2026-12-03)

- Added 17 focused regression tests for limit arguments, matrix boundaries and padding, normal-text styles, font/size merging, and shared service/Flat OPC error isolation.
- Targeted service suite: 40 passed. Targeted DOCX suite (including Flat OPC and retained shape-ID regressions): 69 passed, 3 existing performance benchmarks ignored. OMML regressions, including empty-matrix cases, also passed.
- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed with zero warnings.
- `cargo test --workspace --all-targets --locked`: passed (630 passed, 4 existing tests/benchmarks ignored, zero failures).
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`: passed with zero warnings.
- `openspec validate fix-omml-schema-and-text-style --strict`: passed.
- Windows Word smoke check: unavailable in this Linux workspace. Generated output was not opened in Windows Word; automated XML structure and roundtrip checks are the compatibility evidence recorded here.


## Windows Word follow-up (2026-12-04)

- The user subsequently rebuilt the application and confirmed that newly converted documents open normally in Windows Word. This verifies opening of fresh conversion output from the rebuilt application; no ZIP-writer change was made.

- The user confirmed normal opening in Windows Word for `01-omml-repacked.docx` and `04-mathtype-fixed-identifiers.docx`, followed by both controlled variants `06-omml-normalized-zip-headers.docx` and `07-omml-recompressed-document.docx`.
- The user also confirmed normal opening of `08-omml-identical-copy.docx`. Its full archive bytes match the originally rejected OMML file (SHA-256: `b192b3e3d3ac96e5f3839e57b10dcae140885b187c8d348dd2689df33677d974`). This does not support attributing the opening failure to ZIP serialization, so the ZIP writer was left unchanged. The original file's opening failure has not been conclusively explained.
- The MathType follow-up fixed independently verified invalid OLE `ObjectID` values and duplicate VML shape-type identifiers. Its regenerated sample had zero Open XML SDK validation errors; the user confirmed that sample opens in Word.
- These manual results establish successful opening of the named samples, not complete visual parity or coverage of every new empty-limit, matrix-boundary, or explicit normal-text style regression.
