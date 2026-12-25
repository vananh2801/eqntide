# Tasks

## 1. Literal MTEF text

- [x] 1.1 Derive reproducible cases from the 14 + 14 + 4 local DOCX examples. Document expected body and source differences and verify tests can run without local documents.
- [x] 1.2 Preserve literal mtext codes and text typefaces in the encoder. Test body-only roundtrips for every mixed run in the text spec and adjacent real math.

## 2. Source validation and storage

- [x] 2.1 Read bounded v5 TeX Input Language comments independently of body decoding. Test MathType samples, legacy v3/v5, unknown comments, duplicate sources, invalid lengths and truncated strings.
- [x] 2.2 Validate parsed source against normalized equation content. Test verified explicit styles, changed numbers, operators, scripts, stale comments and parse limits.
- [x] 2.3 Implement shared source selection and record 102 writing. Verify framing for short and extended lengths against independent byte checks. Document Unicode interoperability tests and verify lossless handling or safe omission.
- [x] 2.4 Reuse MTEF across OLE and previews. Verify byte equality, conflicting OLE/preview recovery and existing legacy repair behavior.

## 3. Editing and conversion

- [x] 3.1 Preserve verified original source and explicit scopes through parser, editor and serializer. Test adjacent and nested groups, partial edits, undo and invalid drafts.
- [x] 3.2 Carry committed source through desktop and bridge for Insert Equation, Edit Equation and Toggle LaTeX. Test source, canvas and palette input, reopening and resaving a previously comment-free object.
- [x] 3.3 Route generated exports and batch output through the shared builder. Check desktop and CLI conversion fixtures for equivalent LaTeX in each object and preview. Document fallback behavior in the testing guide.

## 4. Integration checks

- [x] 4.1 Exercise insert, edit, external MathType edit and reopen using the documented matrix. Record observed source, body and preview results separately, including Vietnamese text.
- [x] 4.2 Run the repository precommit workflow and confirm formatting, lint, workspace tests and documentation pass without warnings.
