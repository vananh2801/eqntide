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
| Microsoft Word | Windows 10 22H2 (VM `win10`, 10.0.19045) | Microsoft® Word LTSC MSO (Version 2408 Build 16.0.17932.21216) 64-bit | v1.9.0 (`fix-v190-native-addin-bugs`), `EqnTide.dotm` (54,052 B, SHA-256 `25f2b270f2ff7290376e2281ef4ddd6e59f34d8147b5f681470a9aa8abda1ef3`), `eqntide-cli.exe` (7,333,888 B, SHA-256 `a7f3719e57b8ec34190ed5dc93f409260b7929e359728e78be43c90bcaf03c8d`) | Passed (24 PASS, 0 FAIL) | **PASS:** `VBE_Compile`, `B1`–`B5`, `ST01`–`ST02`, `ST03_Footer`, `ST05`, `D1` (Footnote `$n_1$`, Endnote `$e_1$`, Textbox `$x_b$` cleanly declined before deletion with source intact and `tb2Intact=True`), `D2`/`BL01`–`BL02`/`BL04`, `D3`/`BL03`/`BL05`, `D4` (`EditEquationMacro` on native OMML succeeded cleanly, `omCount=2`, 0 errors), `BL06`/`SE08`, `BL07` (real Win32 Left/Right/Space/type at 72/24/12pt, Insert/Edit/Toggle L2E & E2L, Reopen 72pt all `Position=0`), `F1`, `F6` (verified UTF-8 Flat OPC recovery export `10,492 B`), `F8`/`SV06`/`RB01` (TcpListener mismatched `/convert/snippets` IDs `999` rejected cleanly), `R3`/`RB09` (5-step Undo preserving `USER_EDIT`), `MX1`–`MX5`. |
| Microsoft PowerPoint | Windows 10 22H2 (VM `win10`, 10.0.19045) | Microsoft® PowerPoint LTSC MSO (Version 2408 Build 16.0.17932.21216) 64-bit | v1.9.0 (`fix-v190-native-addin-bugs`), `EqnTide.ppam` (54,064 B, SHA-256 `e8f9bcbfc4efb8004b71b434657ba7fc259427d00fd816e890aaf3395280049b`), `eqntide-cli.exe` (`a7f3719e...`) | Passed (14 PASS, 0 FAIL, 1 UNTESTED) | **PASS:** `VBE_Compile`, `B1`, `B2` (`y^{2}+3`), `B3` (Picture→`$y^{2}+3$`→Picture), `B5` (`Found: 3, Converted: 2, Errors: 1`, `OrdinaryPicture` intact), `S1` (30°/double-flip/Z-order), `S2`/`CO02` (all 7 cases: Group, Hyperlink, Animated, LinkedPicture, Font2Shadow, MultilineBullets cleanly declined; `S2_NormalAfterGroup` converted `7->8`), `S3` clipboard preserved, `S4` OMML decline, `R3`/`RB09` (Undo preserving `USER_EDIT`), `F1` token rotation, `F8`/`SV06`/`RB01` offline/fault source preservation, `FU01` case-sensitive Tags (`\frac{a}{B}`), `FU02` CJK 605-byte UTF-8 probe. **UNTESTED:** `F7` 34.5s snapshot probe. |
| WPS Writer | Windows 10 22H2 (VM `win10`, 10.0.19045) | WPS Writer `12.1.0.29681` | v1.9.0 (`fix-v190-native-addin-bugs`), `addins/wps-docs/` | Passed (16 PASS, 0 FAIL, 1 UNTESTED) | **PASS:** `MX1`–`MX3`, `B1`–`B3`, `B5`/`CO04`, `ST01`–`ST02` (Header 1 L2E→E2L via `SeekView=9` at global offsets `119..139` with Header 2 & body intact), `ST03_Footer` (Footer 1 L2E→E2L via `SeekView=10` at global offsets `143..163` with body intact), `ST05`, `D1` (Footnote/Endnote/Textbox roll back cleanly preserving `$n_1$`/`$e_1$`/`$x_b$`), `D2`/`BL01`–`BL02`/`BL04`, `BL06`/`SE08`, `BL07` (real Win32 Left/Right/Space/type: `TogL2E_24pt` `pos=0 sz=24`, `TogE2L_24pt` `pos=0 sz=24`, and bare `Reopen_72pt` `pos=0 sz=72 eqPos=-54`), `R3`/`RB09` (2-step Undo preserving `USER_EDIT`), `F1` (rotated `bridge.token` reloaded on HTTP 401 without restarting WPS Writer, `eq=1 tokReloaded=True`). **UNTESTED:** `B6` 315s wait. |
| WPS Writer | Linux | Fedora Linux (Wayland), WPS `12.1.2.29182` | v1.9.0 (`fix-v190-native-addin-bugs`), `addins/wps-docs/`, `eqntide-cli` (6,682,512 B, SHA-256 `f0ec8110f6316da1e99fd2948d012d4b77014aee3fc57b751e60f43291f9c299`) | Passed (17 PASS, 0 FAIL, 1 UNTESTED) | **PASS:** `MX1`–`MX3`, `B1`–`B3`, `B5`, `ST01`–`ST02` (Header 1 L2E→E2L via `SeekView=9` with Header 2 & body intact), `ST03_Footer` (Footer 1 L2E→E2L via `SeekView=10` with body intact), `ST05`, `D1` (Footnote/Endnote/Textbox roll back cleanly), `D2`/`BL01`–`BL02`/`BL04`, `D3`/`BL03`/`BL05` (72/24/12pt persisted across reopen), `BL06`/`SE08`, `BL07` via `ydotool` (`TogL2E_24pt` `pos=0 sz=24 eqPos=-18`, `TogE2L_24pt` `pos=0 sz=24`, bare `Reopen_72pt` `pos=0 sz=72 eqPos=-54`), `R3`/`RB09` (2-step Undo preserving `USER_EDIT`), `F1` token rotation without restart (`eq=1 tokReloaded=True`). **UNTESTED:** `B6` 315s wait. |
| WPS Presentation | Windows 10 22H2 (VM `win10`, 10.0.19045) | WPS Presentation `12.1.0.29681` | v1.9.0 (`fix-v190-native-addin-bugs`), `addins/wps-slides/` | Passed with 1 host API limit (12 PASS, 0 add-in FAIL, 1 UNTESTED) | **PASS:** `B1`–`B3`, `B5`/`CO01`, `S1` (30°/double-flip/Z-order), `S2`/`CO02` (Group, Hyperlink, Animated, Font2Shadow, and MultilineBullets `cnt=7->7` declined safely; `AfterGroup` converted `7->8`; see host limit below for `S2_LinkedPic`), `S3` clipboard preserved, `S4` OMML decline, `R3`/`RB09` Undo preserving `USER_EDIT`, `F1` token rotation without restart, `FU01` (`\frac{a}{B}` exact case), `FU02` CJK probe. **Host API limit:** WPS Presentation `12.1.0.29681` exposes external linked pictures with `Type=13`, `LinkFormat.SourceFullName=""`, and `AutoUpdate=null` (even for shapes created via WPS's own `AddPicture(path, -1, 0)`), indistinguishable from embedded pictures in the host JS/COM API. **UNTESTED:** `B6` 315s wait and 15-min recovery expiry. |
| WPS Presentation | Linux | Fedora Linux (Wayland), WPS `12.1.2.29182` | v1.9.0 (`fix-v190-native-addin-bugs`), `addins/wps-slides/`, `eqntide-cli` (`f0ec8110...`) | Passed with 1 host API limit (12 PASS, 0 add-in FAIL, 1 UNTESTED) | **PASS:** `B1`–`B3`, `B5`, `S1` (30°/double-flip/Z-order), `S2`/`CO02` (Group, Hyperlink, Animated, Font2Shadow, and MultilineBullets `cnt=7->7` declined safely; `AfterGroup` converted `7->8`; same WPS 12.1 linked-picture host API limit as Windows), `S3`, `S4` OMML decline, `R3`/`RB09` Undo preserving `USER_EDIT`, `F1` token rotation without restart, `FU01` (`\frac{a}{B}` exact case), `FU02` CJK probe. **UNTESTED:** `B6` 375s wait and 15-min recovery expiry. |

### Double-click & Ribbon focus acceptance (`office-equation-double-click-and-ribbon-focus`)

| Host | OS | Application build | Add-in revision | Result | Evidence |
| --- | --- | --- | --- | --- | --- |
| WPS Writer | Linux | Fedora Linux (Wayland), WPS `12.1.2.29182` | `office-equation-double-click-and-ribbon-focus`, `addins/wps-docs/` | Passed (4 PASS, 0 FAIL) | **PASS:** Single-clicking MathType OLE `\frac{x+1}{2}` leaves Ribbon on `Picture Tools` (never switches to `EqnTide`); double-clicking MathType OLE cancels WPS default error (`ApiEvent.Cancel = true`), resolves EMBED field `[16..42]`, and opens EqnTide Desktop with `\frac{x+1}{2}` loaded; double-clicking native OMML `y^2+3` opens WPS native `Equation Tools` without launching EqnTide; double-clicking plain text selects the word without launching EqnTide. |
| WPS Presentation | Linux | Fedora Linux (Wayland), WPS `12.1.2.29182` | `office-equation-double-click-and-ribbon-focus`, `addins/wps-slides/` | Passed with host API limit | **PASS:** Single-clicking EqnTide picture `\frac{a+b}{c}` leaves Ribbon on `Picture Tools` after >1.5 s (never switches to `EqnTide`). **Confirmed host API limit:** Live `AddApiEventListener("WindowBeforeDoubleClick", ...)` probe threw `Error: WindowBeforeDoubleClick is not a valid event name.` |
| Microsoft Word | Windows 10 22H2 (VM `win10`, 10.0.19045) | Microsoft® Word LTSC MSO (Version 2408 Build 16.0.17932.21216) 64-bit | `office-equation-double-click-and-ribbon-focus`, `EqnTide.dotm` (57,651 B, SHA-256 `44d43042d0a5fe71b99d318011fa7c26aa51f04933310fcd40afdfc674fe75bb`), `eqntide-cli.exe` (7,391,232 B, SHA-256 `65884823b1ba1781c31b6a46e3fb692e7743a44377305108a1a5b351b0f0a293`) | Passed (10 PASS, 0 FAIL) | **PASS:** VBE `Debug -> Compile EqnTide` succeeds with zero errors (`ThisDocument`, `EqnTideMacros`, `EqnTideEvents` Class Module, `Compile` `Enabled: True -> False`, 0 dialogs). With MathType 7.0 installed (`HKCR\Equation.DSMT4`): real mouse double-click on MathType OLE `\frac{x+1}{2}` yields to MathType (`MathType.exe` launches, no EqnTide session); double-click on standalone EMF `\frac{a+b}{c}` cancels default and opens EqnTide Desktop; double-click on native OMML `y^2+3`, plain word `Hello`, and ordinary PNG leaves EqnTide idle. With MathType absent (`HKCU\Software\Classes\Equation.DSMT4` non-existent server override): double-click on MathType OLE `\frac{x+1}{2}` sets `Cancel = True` with zero COM error dialogs and opens EqnTide Desktop with `\frac{x+1}{2}` loaded; standalone EMF opens EqnTide; OMML and plain text stay native. |
| Microsoft PowerPoint | Windows 10 22H2 (VM `win10`, 10.0.19045) | Microsoft® PowerPoint LTSC MSO (Version 2408 Build 16.0.17932.21216) 64-bit | `office-equation-double-click-and-ribbon-focus`, `EqnTide.ppam` (55,544 B, SHA-256 `0426635107d64d928dbe3ad51c5308823e91e452608d368906f254244223d959`), `eqntide-cli.exe` (`65884823...`) | Passed with host API limit (7 PASS, 0 add-in FAIL) | **PASS:** VBE `Debug -> Compile EqnTide` succeeds with zero errors (`EqnTideMacros`, `EqnTideEvents` Class Module, 0 dialogs). Live `WithEvents App` binding confirmed (`WindowSelectionChange` fires on Normal View shapes; `WindowBeforeDoubleClick` fires in Slide Sorter `ViewType=7`). Direct invocation of `HandleWindowBeforeDoubleClick` + Win32 `SetTimer`/`KillTimer` deferred dispatch on `EqnTide_FU01` (`\frac{a}{B}`) returns `Cancel=True`, opens EqnTide Desktop cleanly with `\frac{a}{B}` without stalling PowerPoint, and returns `Cancel=False` on `OrdinaryPicture`, `B5_Textbox`, `S2_Group`, `S4_NativeOMML`, and embedded OLE (`Word.Document.12`). **Confirmed host API limit:** PowerPoint LTSC 2408 (`16.0.17932.21216`) does not emit COM `Application.WindowBeforeDoubleClick` for shapes/pictures in Normal View (`ViewType=9`) or Slide View (`ViewType=1`), both with and without the MathType PowerPoint add-in loaded. |
| WPS Writer | Windows 10 22H2 (VM `win10`, 10.0.19045) | WPS Writer `12.1.0.29681` | `office-equation-double-click-and-ribbon-focus`, `addins/wps-docs/`, `eqntide-cli.exe` (`65884823...`) | Passed (8 PASS, 0 FAIL) | **PASS:** `GET /host/capabilities` returns HTTP `401` unauthenticated and HTTP `200` `{"mathtype_ole_installed":true}` / `false` authenticated. Single-clicking `Equation.DSMT4` leaves Ribbon on `Picture Tools` (`ActivateTab` never called). With MathType installed (`g_mathTypeOleInstalled=true`): real mouse double-click on OLE `\frac{a}{b}` sets `Cancel=false` and yields to `MathType.exe`; double-click on standalone EMF `\frac{a+b}{c}` sets `Cancel=true` and opens an EqnTide edit session; double-click on plain text leaves `Cancel=false`. With MathType absent (`g_mathTypeOleInstalled=false`): real mouse double-click on OLE `\frac{a}{b}` and standalone EMF `\frac{a+b}{c}` both set `Cancel=true` with zero error dialogs and open EqnTide sessions (`\frac{a}{b}`, `\frac{a+b}{c}`); plain text stays native. |
| WPS Presentation | Windows 10 22H2 (VM `win10`, 10.0.19045) | WPS Presentation `12.1.0.29681` | `office-equation-double-click-and-ribbon-focus`, `addins/wps-slides/` | Passed with host API limit | **PASS:** Selecting `EqnTide_FU01` (`\frac{a}{B}`) preserves the active Ribbon tab after >1.6 s (`ActivateTab` never called). **Confirmed host API limit:** Live `AddApiEventListener("WindowBeforeDoubleClick", ...)` probe threw `Error: WindowBeforeDoubleClick is not a valid event name.` |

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
6. **BL07:** After each of Insert, Edit and both Toggle directions (LaTeX to
   equation and equation to LaTeX), leave the caret immediately to the right
   of the resulting formula (EMF picture). Press Left, then Right so the caret
   returns flush against the right edge of the formula. Press Space, then type
   text (e.g. `abc`). The typed text must sit on the correct baseline: same
   position as surrounding prose (0pt, not lowered by the equation's negative
   baseline offset), with the equation's own position unchanged. Repeat at
   12pt/24pt/72pt, with and without existing text after the formula, and
   after save, close and reopen.
7. **RB01-RB03:** In a disposable debug build, inject a failure before mutation,
   after Delete, after partial import, and a no-op import. The original rich
   text/OMML/OLE must be preserved or restored in its source story. Do not infer
   these results from an offline bridge error, which occurs before host import.
8. **RB06/RB07:** Inject one recoverable failure between two successful items;
   expect two converted and one failed. Inject restoration failure separately;
   expect an explicit target location and no subsequent mutation.
9. **RB08/RB09:** Fail optional selection/refresh after commit, then check native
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

The detailed matrix and expected outcomes are in the historical
`2026-12-07-harden-office-addin-mutations` design artifact (preserved in Git
history at tag `v1.18.0`). Native failure
injection uses disposable debug copies; do not replace normal packages or
source fixtures with modified test builds.

## Mixed OMML / MathType Toggle LaTeX (`fix-mixed-omml-table-toggle`)

Use copies of the fixtures. Each equation must convert exactly once, with no
leftover OMML and no duplicated source line. Record host, build, case, result
and evidence per the run record above; mark unavailable hosts untested.

| ID | Host | Procedure | Expected result | v1.9.0 (`6c4cc3a`) native result |
| --- | --- | --- | --- | --- |
| MX1 | WPS Writer (Linux, Windows), Word | Select a table cell with 3 OMML lines (final line before `\r\u0007`) and Toggle LaTeX. | Every line, including the last, becomes delimited LaTeX in place; no original OMML line remains below; cell and following text are intact. | **PASS** on Word Win10, WPS Writer Win10, and WPS Writer Linux (`om=3->0`, cell 2 and following body intact). |
| MX2 | WPS Writer, Word | Select a single-paragraph document containing only OMML and Toggle LaTeX. | One LaTeX line; no duplicate OMML paragraph and no stray paragraph break. | **PASS** on Word Win10, WPS Writer Win10, and WPS Writer Linux (`om=1->0`, `paras=1`). |
| MX3 | WPS Writer, Word | Select a paragraph with interleaved MathType OLE and OMML equations, then one with nested `<m:oMath>` and a multi-equation `<m:oMathPara>`. | All equations convert once in a single action; trailing OMML is not dropped and the result does not leave the selection. | **PASS** on Word Win10, WPS Writer Win10, and WPS Writer Linux (`om=0`, `fields=0`, all formulas converted once). |
| MX4 | Word | Use a document with `<mc:AlternateContent>` where `Requires="mtype"` wraps an OLE object and `<mc:Fallback>` holds `<m:oMath>`. | The dual equation converts once (no double LaTeX). | **PASS** on Word Win10 (`DualAC: $d+4$`, single span). |
| MX5 | Word | Round-trip `docs_d4.docx` and `docs_mathtype_ole.docx` (two-way Toggle), including multi-`oMath` and `eqArr` equations. | Both directions succeed with equivalent equations after the round trip. | **PASS** on Word Win10 (`docs_d4.docx` 4→0→4, `docs_mathtype_ole.docx` 2→0→2, 0 errors). |

Failures here are WPS/Word host edge cases (for example atomic `\r\u0007`
cell-end ranges, or `Math.min(curEnd, newTargetEnd + 32)` boundary checks).
Feed them back into `addins/wps-docs/scripts/replacement.js` and its unit tests.
Automated coverage is listed in [TESTING.md](TESTING.md#mixed-omml--mathtype-toggle-latex-coverage).

## API references

PowerPoint's [TextRange.ActionSettings](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.textrange.actionsettings)
and [ParagraphFormat](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.paragraphformat)
describe the native interaction and paragraph surfaces. Their availability and
behavior in WPS require native verification; compatible mocks are not proof.


The [Font2 members](https://learn.microsoft.com/en-us/office/vba/api/overview/library-reference/font2-members-office)
document the additional text-effect surface. The current preflight declines
unsupported effects rather than treating the legacy Font object as a complete
snapshot. Verify WPS API availability separately on each build.
