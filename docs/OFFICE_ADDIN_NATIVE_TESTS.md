# Office add-in native acceptance

Run this checklist once after the implementation and automated checks are ready
for handoff. Use copies of the fixtures and the rebuilt add-ins from that
handoff. Node mocks and Python package checks do not execute native Office/WPS
APIs. Native results are recorded honestly per host below.

Restart each host after updating its add-in. For WPS, load all scripts from the
same checkout and reload the add-in so cached scripts cannot mix with the new
entry order. Record the Word/PPT artifact hashes from the implementation handoff.

## Run record

| Host | OS | Application build | Add-in revision | Result | Evidence |
| --- | --- | --- | --- | --- | --- |
| Microsoft Word | Windows 10 22H2 (VM `win10`) | Microsoft® Word LTSC MSO (Version 2408 Build 16.0.17932.21140) 64-bit | `EqnTide.dotm` (49,820 B, SHA-256 `e6519b9da5f1143173b3444636314f94055737a71c4df88e167ebcc573ec0c43`, Issues #9–#11 fixed) | Passed | All native Word acceptance cases (`B1`–`B5`, `D1`–`D4`, `F1`–`F2`/`F5`–`F9`, `R1`–`R4`) verified live: real `_WwG` B2/B3 inputs, B4 window switch/close/`SaveAs2`, D1 stories (Footnote/Endnote/Textbox cleanly declined by Word), D2/D3/R2 72/24/12pt `Position=0`, D4 OMML Toggle+Edit, F6 UTF-8 Flat OPC recovery export (`365,988 B`), F8 fault `HttpListener`, and R3 12-step Undo/Redo trace preserving `USER_EDIT `. |
| Microsoft PowerPoint | Windows 10 22H2 (VM `win10`) | Microsoft® PowerPoint LTSC MSO (Version 2408 Build 16.0.17932.21140) 64-bit | `EqnTide.ppam` (51,203 B, SHA-256 `de1040034df1a8d173658ffd40c907cc469416684fbd693f58e8de6e3f637413`, Issues #12–#15 fixed) | Passed | All native PowerPoint acceptance cases (`B1`–`B5`, `S1`–`S4`, `F1`–`F9`, `R1`/`R3`/`R4`, `R2` N/A) verified live: S1 30°/double-flip/Z-order, S2 Group (whole & child)/Hyperlink/Animation/Trigger/LinkedPicture/Font2 Shadow/Bullets declines + normal equation after Group (Issue #15), S3 clipboard preserved, S4 OMML decline, B4 Win32 deck switch/close/`SaveAs`, F1 cold-start & token rotation, F2–F4 recovery/PNG fallback, F6 UTF-8 JSON recovery export (`1,587 B`), F7 34.5s snapshot probe (Issue #14), F8 fault `HttpListener`, SE08 re-entry, and R3 1-step Undo/Redo preserving `USER_EDIT`. |
| WPS Writer | Windows 10 22H2 (VM `win10`) | WPS Writer `12.1.0.29681` | `addins/wps-docs/` (Issues #3–#8, #16 fixed) | Passed | All native WPS Writer acceptance cases (`B1`–`B6` incl. real 315s `B6` with `wait: 2, snapshot: 1`, `D1`–`D4`, `F1`–`F2`/`F5`–`F9`, `R1`–`R4`) verified live; rotated `bridge.token` reloaded automatically on HTTP 401 without restarting WPS (Issue #16); Footnote/Endnote/Textbox `InsertXML` OLE drops caught and rolled back cleanly; R3 Undo 2 steps preserving `USER_EDIT `. |
| WPS Writer | Linux | Fedora Linux, WPS `12.1.2.29182` | `addins/wps-docs/` (Issues #3–#8, #16 fixed) | Passed | All native WPS Writer acceptance cases (`B1`–`B6`, `D1`–`D4`, `F1`–`F2`/`F5`–`F9`, `R1`–`R4`) verified live; Footnote/Endnote/Textbox `InsertXML` drops OLE and rolls back cleanly; reopened bare-end equation inherits carrier font size (`72/24/12pt`) and stored depth (`-5/-3pt`) per `BL01`/`BL05`. |
| WPS Presentation | Windows 10 22H2 (VM `win10`) | WPS Presentation `12.1.0.29681` | `addins/wps-slides/` (Issues #1–#2, #16 fixed) | Passed | All native WPS Presentation acceptance cases (`B1`–`B6` incl. real 315s `B6` with `wait: 2, snapshot: 1`, `S1`–`S4`, `F1`–`F9`, `R1`/`R3`/`R4`, `R2` N/A) verified live: S1 30°/double-flip/Z-order, S2 declines, S3 clipboard preserved, S4 OMML decline, F1 token rotation without restart (Issue #16), F2–F9 recovery/PNG fallback/15-min snapshot, and R3 Undo/Redo preserving `USER_EDIT`. |
| WPS Presentation | Linux | Fedora Linux, WPS `12.1.2.29182` | `addins/wps-slides/` (Issues #1–#2, #16 fixed) | Passed | All native WPS Presentation acceptance cases (`B1`–`B6`, `S1`–`S4`, `F1`–`F9`, `R1`/`R3`/`R4`, `R2` N/A) verified live including 375s `B6` wait, `S1` transforms/ZOrder, `S2` declines, `S3` clipboard preserved, `F1`–`F9` recovery/PNG fallback, and `R3` Undo/Redo. |

Record the case ID, fixture copy, single/batch path, direction, expected result,
actual result and evidence. Mark unavailable hosts untested. Keep the original
fixtures unchanged and compare saved output copies after reopening them.

## Writer and Word fixture

Create a DOCX copy containing body sentinels, two section headers with different
content at matching offsets, a footer, footnote, endnote, two text frames and a
table. Include ordinary text, `$x$`, `$y$`, a MathType/OLE equation and native
OMML. Give individual source characters different sizes, bold/italic and colors.
Include adjacent formulas, Unicode outside the target, paragraph breaks and a
formula at the end of a table cell.

1. **ST01-ST04:** Run Insert, Edit and both Toggle directions in each story,
   including two headers of the same type. Check body sentinels and the other
   story instances after every action. An unsupported story must be declined
   before deletion with no body fallback.
2. **ST05:** Convert fields and formulas at paragraph/cell boundaries. Preserve
   complete EMBED spans, adjacent U+200C, paragraph marks and cell markers.
3. **BL01/BL02/BL04:** Add ordinary text at +3pt/-3pt, subscript/superscript and
   raised/lowered suffixes after equations. Move the caret and selection, change
   paragraphs and type. Existing text and paragraph formatting must remain
   unchanged by navigation alone.
4. **BL03/BL05:** Start with 72pt prose, edit the equation to 24pt and type after
   it. Check the equation size and the 72pt normal-baseline continuation. Repeat
   at 12pt/24pt/72pt, navigate away and back, save, close and reopen the copy.
   Check editability, persisted carrier fonts and equation depth.
5. **BL06:** Cancel an edit and exercise failed insertion and document switching.
   No old continuation cleanup may affect another selection or document.
6. **RB01-RB03:** In a disposable debug build, inject a failure before mutation,
   after Delete, after partial import, and a no-op import. The original rich
   text/OMML/OLE must be preserved or restored in its source story. Do not infer
   these results from an offline bridge error, which occurs before host import.
7. **RB06/RB07:** Inject one recoverable failure between two successful items;
   expect two converted and one failed. Inject restoration failure separately;
   expect an explicit target location and no subsequent mutation.
8. **RB08/RB09:** Fail optional selection/refresh after commit, then check native
   Undo/Redo with an independent user edit made before the action. The committed
   replacement stays successful and recovery must preserve earlier user edits.
   Record the actual Undo grouping rather than assuming one Undo per batch.

### WPS Writer keyboard re-entry after Insert

On Fedora with WPS Writer 12.1.2.29182, the add-in's JavaScript insertion
entry point and selection handlers ran against a temporary native document
through a WPS RPC adapter. X11 key events targeted the Writer window. The
input was the bridge's MathType Flat OPC for an 18pt fraction. The inserted
EMBED field occupied offsets 5–31 and its result retained a −14pt baseline.

| Writer add-in | Immediately type a | Left then Right | Position of a after typing |
| --- | --- | --- | --- |
| Installed release scripts matching tag v1.6.2 | 0pt | 5 then 31 | 0pt |
| v1.6.3 | 0pt | 5 then 31 | −14pt |
| Field terminator correction | 0pt | 5 then 31 | 0pt |

The corrected result also held before an existing +3pt suffix. Saving and
reopening after typing preserved the letter at 0pt, the suffix at +3pt and
the object at −14pt. In a separate run saved **before typing**, reopening
the bare equation reconstructed the EMBED terminator with the object's
−14pt position. Crossing it then typing still reproduced the drop.
A trial with a trailing U+200C placed the returning caret before the anchor
and reproduced the same −14pt drop.

## PowerPoint and WPS Presentation fixture

Create a PPTX copy with ordinary pictures, several tagged equation pictures and
textboxes containing one and multiple formulas. Add rotated/scaled/flipped
equations, overlapping foreground/background shapes, a group, hyperlink/action
targets and animated shapes. Keep a second slide with identical formulas and
place recognizable content on the clipboard.

1. **RB01/RB04:** Exercise Insert/Edit/Toggle with valid EMF, PNG fallback and both
   formats unavailable. A failed preparation preserves the original source and
   removes its staged artifacts.
2. **RB03/RB05:** Inject AddPicture/AddTextbox and source Delete failures before
   and after mutation, plus no-op calls. Check actual source/stage counts. A
   fully completed Delete followed by an exception may commit only when the
   final replacement is verified; a no-op Delete must preserve the original.
3. **RB02/RB06/RB07:** Fail text-span deletion/import and restoration separately.
   Check rich text, font/color data, summaries and stopping behavior. Recoverable
   failures allow other targets to complete; uncertain recovery stops the action.
4. **RB08/RB09:** Fail optional Select/refresh and check Undo/Redo after an earlier
   user edit. Record the native Undo scope and confirm no duplicate equation.
5. **CO01-CO03:** Check ordinary pictures and unsupported native OMML stay intact,
   rotation/flips/stacking remain correct, clipboard content is preserved and no
   temporary slide is added. Grouped/linked, interactive or animated targets are
   declined before destructive replacement when their behavior cannot be kept.
   WPS hosts lacking verifiable action/animation APIs must also decline safely.
6. **CO02/RB01:** Add gradient text, outline, glow, reflection, shadow, soft edges,
   custom underline styles, 3D text and multiline bullets. Unsupported effects or
   unavailable Font2 APIs must produce a safe decline before text deletion.
7. **RB06:** Verify the native recovery file contains the available source data
   and uses UTF-8. For WPS, inspect the detached recovery record and verify expiry
   after 15 minutes. Recovery files remain user-owned until manually removed.

## Session and source checks

Run SE01-SE08 and SV01-SV06 from the change matrix: overlapping opens, duplicate callbacks, Save after
five minutes, cancellation/backoff, transport errors, expired sessions, owner
switch/close/reopen, re-entry, source edits, repeated formulas and invalid result
IDs. Include same-length changes, insertions before targets and switching slides
within one deck. Delete the original formula while an identical formula remains
elsewhere. Change only equation metadata during Edit. Use a disposable bridge
response fixture for reordered/missing/duplicate `/convert/snippets` IDs in VBA;
no response may be applied by array position when its ID is missing or wrong.
Keep unavailable cells untested. Compile both packaged VBA modules in the VBE
before running the functional cases, and record the first compiler/runtime error
verbatim with the target host/build and case ID.

## Follow-up probes

- **FU01:** Record case-sensitive Tags and AlternativeText round trips within
  each presentation host and between PPT/WPS. Compare original MathML/LaTeX
  exactly; this change does not claim metadata interoperability is fixed.
- **FU02:** Record one oversized item and Unicode payloads near the request cap,
  including actual UTF-8 bytes and responses. Track any mismatch in a separate
  byte-budget follow-up, not an expected-failure acceptance test.

Mock probe results and follow-up acceptance criteria are in
[OFFICE_ADDIN_FOLLOWUPS.md](OFFICE_ADDIN_FOLLOWUPS.md).

The detailed matrix and expected outcomes are in
`openspec/changes/archive/2026-12-07-harden-office-addin-mutations/design.md`. Native failure
injection uses disposable debug copies; do not replace normal packages or
source fixtures with modified test builds.

## API references

PowerPoint's [TextRange.ActionSettings](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.textrange.actionsettings)
and [ParagraphFormat](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.paragraphformat)
describe the native interaction and paragraph surfaces. Their availability and
behavior in WPS require native verification; compatible mocks are not proof.


The [Font2 members](https://learn.microsoft.com/en-us/office/vba/api/overview/library-reference/font2-members-office)
document the additional text-effect surface. The current preflight declines
unsupported effects rather than treating the legacy Font object as a complete
snapshot. Verify WPS API availability separately on each build.
