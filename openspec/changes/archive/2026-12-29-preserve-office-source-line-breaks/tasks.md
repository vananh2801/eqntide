## 1. Preserve source
- [x] 1.1 Normalize TikZ compilation and comment scanning. Test original UTF-16 spans, mixed endings and comments.
- [x] 1.2 Normalize Desktop TikZ, equation and paste input. Test legacy images and literal row separators.

## 2. Verify
- [x] 2.1 Exercise separate raw text and normalized code in WPS Writer and Slides tests.
- [x] 2.2 Run formatting, Clippy, workspace tests and rustdoc without warnings.

## 3. Windows verification
- [x] 3.1 Verify Word replaces multiline TikZ without extra paragraphs.
- [x] 3.2 Verify a third Toggle LaTeX converts the returned multiline slide text.
- [x] 3.3 Check display delimiter lines across all four hosts and rerun workspace checks.
- [x] 3.4 Compare TikZ source after Insert and Edit on all four hosts.
