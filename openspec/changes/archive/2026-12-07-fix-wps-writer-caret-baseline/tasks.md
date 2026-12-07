## 1. Reproduce and identify the boundary

- [x] 1.1 On the same WPS Writer build and disposable document, compare released v1.6.2 and v1.6.3 with a fraction at paragraph end. Record the insertion mode, host build and add-in version. Compare immediate typing with Insert, Left, Right, type a. Record the selection offsets and font positions from the design and the actual letter's position. Confirm the failing insertion path before changing it.

## 2. Fix the continuation

- [x] 2.1 Use the failing document's run structure to select and verify a WPS-local continuation representation. Preserve equation depth, prose font, suffix formatting and story boundaries. Keep any generated range within the insertion transaction and include it in rollback.
- [x] 2.2 Extend the WPS caret and ownership tests for the identified representation, including raised/lowered suffixes, paragraph marks and adjacent objects. Exercise Edit, Toggle and deletion if the representation uses an anchor.

## 3. Verify acceptance

- [x] 3.1 Run the WPS JavaScript suite and required repository precommit checks.
- [x] 3.2 Replay the exact native key sequence at paragraph end and before existing text. Inspect the first typed letter for Position=0 and compare equation depth and neighboring formatting with values before navigation. Verify immediate typing, normal arrow traversal, and save/reopen. Record the host/build and measured results in native acceptance evidence.

Native measurements and the remaining bare-equation reopen limitation are recorded in `docs/OFFICE_ADDIN_NATIVE_TESTS.md`.
