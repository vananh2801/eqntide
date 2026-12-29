"""Validate packaged PowerPoint PPAM PresentationML, Ribbon UI, icons, and VBA streams.

Run: python3 -m unittest tests/python/test_powerpoint_ribbon.py
This verifies the PPAM's XML, Ribbon relationships, and VBA streams, not PowerPoint runtime behavior.
"""

from io import BytesIO
from pathlib import Path
import re
import sys
import unittest
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/assets"))

try:
    import olefile
    from oletools.olevba import VBA_Parser, decompress_stream
except ImportError:
    for site_dir in sorted(Path.home().glob(".local/lib/python*/site-packages"), reverse=True):
        if (site_dir / "oletools").is_dir() and str(site_dir) not in sys.path:
            sys.path.insert(0, str(site_dir))
    import olefile
    from oletools.olevba import VBA_Parser, decompress_stream

import render_icons  # noqa: E402


class PowerPointRibbonTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ppam_path = ROOT / "addins/powerpoint/EqnTide.ppam"
        with zipfile.ZipFile(cls.ppam_path) as package:
            cls.namelist = set(package.namelist())
            cls.parts = {name: package.read(name) for name in cls.namelist}
        cls.ribbon = ET.fromstring(cls.parts["customUI/customUI14.xml"])
        cls.customui_rels = ET.fromstring(cls.parts["customUI/_rels/customUI14.xml.rels"])
        with olefile.OleFileIO(BytesIO(cls.parts["ppt/vbaProject.bin"])) as ole:
            cls.project = ole.openstream("PROJECT").read()
            cls.directory = decompress_stream(ole.openstream("VBA/dir").read())
            cls.vba_module = decompress_stream(
                ole.openstream("VBA/EqnTideMacros").read()
            ).decode("ascii")
            cls.events_module = decompress_stream(
                ole.openstream("VBA/EqnTideEvents").read()
            ).decode("ascii")

    def test_pending_results_validate_captured_native_sources(self):
        source = self.vba_module
        editor = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(editor.index('Set editorSource = CapturePptSource(targetShape)'), editor.index('"/session/open"'))
        self.assertLess(editor.rindex('ValidatePptSource editorSource, slide'), editor.index('ApplySessionReadyResult slide, response'))
        self.assertIn('If Not (slide.Parent Is m_ActionOwner) Then', source)
        self.assertIn('ValidatePptSource sources(idx), slide', source)
        insertion = source.split('Private Function InsertPictureEquation(', 1)[1].split('End Function', 1)[0]
        self.assertLess(insertion.index('ValidatePptSource mutationSource, slide'), insertion.index('DeletePptText snapshot'))
        self.assertIn('If hasTextSnapshot And sourceMutationStarted Then recovered = RestorePptText(snapshot)', insertion)

    def test_batch_ids_and_recovery_export_are_packaged(self):
        source = self.vba_module
        request = source.split('Private Function CallBridgeSnippets(', 1)[1].split('End Function', 1)[0]
        self.assertIn('OrderBatchResults(sendItems, chunkCount, results, resultCount)', request)
        ordering = source.split('Private Function OrderBatchResults(', 1)[1].split('End Function', 1)[0]
        self.assertIn('If resultCount <> count Then Exit Function', ordering)
        self.assertIn('Not expected.Exists(identifier) Or seen.Exists(identifier)', ordering)
        self.assertIn('CreateObject("ADODB.Stream")', source)
        self.assertIn('stream.Charset = "utf-8"', source)
        self.assertIn('stream.SaveToFile recoveryPath, 1', source)

    def test_native_actions_guard_reentry_and_release_owned_state(self):
        source = self.vba_module
        for signature in ('Public Sub ToggleLatexMacro()', 'Private Sub EditInNativeDesktop(ByVal editExisting As Boolean)'):
            body = source.split(signature, 1)[1].split('End Sub', 1)[0]
            self.assertIn('If Not BeginNativeAction() Then Exit Sub', body)
            self.assertIn('EndNativeAction', body)
        guard = source.split('Private Function BeginNativeAction()', 1)[1].split('End Function', 1)[0]
        self.assertLess(guard.index('If m_ActionBusy Then'), guard.index('m_ActionBusy = True'))
        self.assertIn('ValidateNativeActionOwner', source)
        self.assertIn('NATIVE_SOURCE_CONFLICT', source)

    def test_presentationml_parts_and_content_types_are_valid(self):
        required_parts = {
            "[Content_Types].xml",
            "_rels/.rels",
            "ppt/_rels/presentation.xml.rels",
            "ppt/presentation.xml",
            "ppt/slides/_rels/slide1.xml.rels",
            "ppt/slides/slide1.xml",
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            "ppt/slideLayouts/slideLayout1.xml",
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            "ppt/slideMasters/slideMaster1.xml",
            "ppt/theme/theme1.xml",
            "ppt/presProps.xml",
            "ppt/viewProps.xml",
            "ppt/tableStyles.xml",
            "ppt/vbaProject.bin",
            "customUI/_rels/customUI14.xml.rels",
            "customUI/customUI14.xml",
        }
        self.assertTrue(required_parts.issubset(self.namelist))

        for name in self.namelist:
            if name.endswith(".xml") or name.endswith(".rels"):
                ET.fromstring(self.parts[name])

        content_types = ET.fromstring(self.parts["[Content_Types].xml"])
        ct_ns = {"ct": "http://schemas.openxmlformats.org/package/2006/content-types"}
        overrides = {
            el.attrib["PartName"]: el.attrib["ContentType"]
            for el in content_types.findall("ct:Override", ct_ns)
        }
        self.assertEqual(
            overrides.get("/ppt/presentation.xml"),
            "application/vnd.ms-powerpoint.addin.macroEnabled.main+xml",
        )
        defaults = {
            el.attrib["Extension"]: el.attrib["ContentType"]
            for el in content_types.findall("ct:Default", ct_ns)
        }
        self.assertEqual(defaults.get("bin"), "application/vnd.ms-office.vbaProject")

        pres_rels = ET.fromstring(self.parts["ppt/_rels/presentation.xml.rels"])
        targets = {rel.attrib["Target"]: rel.attrib["Type"] for rel in pres_rels}
        self.assertEqual(
            targets.get("vbaProject.bin"),
            "http://schemas.microsoft.com/office/2006/relationships/vbaProject",
        )

    def test_vba_project_modules_and_names_avoid_vbe_collision(self):
        self.assertIn(b'Name="EqnTide"\r\n', self.project)
        self.assertIn(b"Module=EqnTideMacros\r\n", self.project)
        self.assertIn(b"Class=EqnTideEvents\r\n", self.project)
        self.assertNotIn(b"Module=EqnTide\r\n", self.project)

        macros_idx = self.directory.index(b"EqnTideMacros")
        events_idx = self.directory.index(b"EqnTideEvents")
        macros_record = self.directory[macros_idx:events_idx]
        events_record = self.directory[events_idx:]
        # Standard module type record (0x0021) + class module type record (0x0022)
        self.assertIn(b"\x21\x00\x00\x00\x00\x00", macros_record)
        self.assertIn(b"\x22\x00\x00\x00\x00\x00", events_record)

        vp = VBA_Parser(str(self.ppam_path))
        try:
            extracted = [(name, code) for (_, _, name, code) in vp.extract_macros()]
        finally:
            vp.close()
        self.assertEqual(len(extracted), 2)
        self.assertEqual([name for name, _ in extracted], ["EqnTideMacros.bas", "EqnTideEvents.cls"])

    def test_packaged_sources_match_repository_sources_without_duplication(self):
        source = (ROOT / "addins/powerpoint/EqnTide.bas").read_text(encoding="ascii")
        self.assertEqual(self.vba_module.replace("\r\n", "\n"), source)
        self.assertEqual(self.vba_module.count("Attribute VB_Name ="), 1)
        self.assertIn('Attribute VB_Name = "EqnTideMacros"', self.vba_module)
        self.assertIn("Option Explicit", self.vba_module)
        self.assertIn("Public Sub Auto_Open()", self.vba_module)
        events_source = (ROOT / "addins/powerpoint/EqnTideEvents.cls").read_text(encoding="ascii")
        self.assertEqual(self.events_module.replace("\r\n", "\n"), events_source)
        self.assertIn('Attribute VB_Base = "0{FCFB3D2A-A0FA-1068-A738-08002B3371B5}"', self.events_module)
        self.assertIn("Attribute App.VB_VarHelpID = -1", self.events_module)
        self.assertIn("Public WithEvents App As Application", self.events_module)
        self.assertIn("App_WindowBeforeDoubleClick", self.events_module)

    def test_ribbon_buttons_map_to_packaged_vba_callbacks_and_distinct_icons(self):
        self.assertEqual(self.ribbon.attrib.get("onLoad"), "RibbonOnLoad")
        self.assertIn("Public Sub RibbonOnLoad(ribbon As IRibbonUI)", self.vba_module)
        ns = {"r": "http://schemas.microsoft.com/office/2009/07/customui"}
        tab = self.ribbon.find(".//r:tab", ns)
        self.assertIsNotNone(tab)
        self.assertEqual(tab.attrib["id"], "EqnTideTab")
        self.assertEqual(tab.attrib["label"], "EqnTide")
        self.assertNotIn("getLabel", tab.attrib)

        groups = self.ribbon.findall(".//r:group", ns)
        self.assertEqual(
            [group.attrib["id"] for group in groups],
            ["EqnTideEqGroup", "EqnTideTikzGroup", "EqnTideToolsGroup"],
        )
        self.assertEqual([button.attrib["id"] for button in groups[1]],
                         ["btnInsertTikz", "btnEditTikz", "btnToggleTikz"])
        for group in groups:
            self.assertEqual(group.attrib["getLabel"], "RibbonGetLabel")
            self.assertNotIn("label", group.attrib)

        expected_buttons = {
            "btnInsertEquation": ("RibbonInsertEquation", "images/pencil-plus.png", "pencil-plus-32.png"),
            "btnEditEquation": ("RibbonEditEquation", "images/edit.png", "edit-32.png"),
            "btnToggleLatex": ("RibbonToggleLatex", "images/tex.png", "tex-32.png"),
            "btnInsertTikz": ("RibbonInsertTikz", "images/photo-plus.png", "photo-plus-32.png"),
            "btnEditTikz": ("RibbonEditTikz", "images/photo-edit.png", "photo-edit-32.png"),
            "btnToggleTikz": ("RibbonToggleTikz", "images/photo-code.png", "photo-code-32.png"),
            "btnBatchConverter": ("RibbonBatchConverter", "images/file-type-docx.png", "file-type-docx-32.png"),
        }
        buttons = self.ribbon.findall(".//r:button", ns)
        self.assertEqual({btn.attrib["id"] for btn in buttons}, set(expected_buttons.keys()))
        self.assertEqual(self.ribbon.findall(".//r:toggleButton", ns), [])

        rel_map = {rel.attrib["Id"]: rel.attrib["Target"] for rel in self.customui_rels}
        seen_targets = set()
        for button in buttons:
            for attribute in ("Label", "Screentip", "Supertip"):
                self.assertEqual(button.attrib["get" + attribute], "RibbonGet" + attribute)
                self.assertNotIn(attribute.lower(), button.attrib)
            btn_id = button.attrib["id"]
            expected_cb, expected_target, src_png = expected_buttons[btn_id]
            self.assertEqual(button.attrib["size"], "large")
            self.assertEqual(button.attrib["onAction"], expected_cb)
            self.assertIn(
                f"Public Sub {expected_cb}(control As IRibbonControl)",
                self.vba_module,
            )
            rel_id = button.attrib["image"]
            self.assertEqual(rel_map.get(rel_id), expected_target)
            seen_targets.add(expected_target)
            part_name = f"customUI/{expected_target}"
            self.assertIn(part_name, self.namelist)
            src_path = ROOT / "assets/icons/generated/office-ribbon" / src_png
            self.assertEqual(self.parts[part_name], src_path.read_bytes())
            w, h, color_type = render_icons.png_dimensions_rgba(src_path)
            self.assertEqual((w, h, color_type), (32, 32, 6))

        self.assertEqual(len(seen_targets), 7)

    def test_tikz_edit_uses_deferred_shape_and_preserves_picture_position(self):
        source = self.vba_module
        callback = source.split('Public Sub RibbonEditTikz(', 1)[1].split('End Sub', 1)[0]
        self.assertRegex(callback, r'EnsureAppEvents\s+EditTikzMacro')
        macro = source.split('Public Sub EditTikzMacro()', 1)[1].split('End Sub', 1)[0]
        for fragment in ('If Not BeginNativeAction() Then Exit Sub', 'ActiveWindow.Selection',
                         'If sel.Type = ppSelectionShapes Then', 'If sel.ShapeRange.Count = 1 Then',
                         'If IsEqnTideTikzShape(shp) Then', 'RunPptTikzEditor GetActiveSlide(), shp',
                         'NotifyEqnTide "edit_select_single_tikz", "info"'):
            self.assertIn(fragment, macro)
        event = source.split('Public Sub HandleWindowBeforeDoubleClick(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If IsEqnTideTikzShape(targetShape) Then', event)
        self.assertIn('ScheduleDeferredEditEquation True', event)
        timer = source.split('Public Sub DeferredDoubleClickEditTimer(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(timer.index('KillWinTimer'), timer.index('EditTikzMacro'))
        self.assertIn('On Error GoTo Cleanup', timer)
        editor = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('RunPptTikzEditor slide, targetShape', editor)
        session = source.split('Private Sub RunPptTikzEditor(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('inputFormat = "tikz"', session)
        self.assertIn('inputFormat = "tikz_tag"', session)
        self.assertLess(session.index('ValidatePptSource editorSource'), session.index('InsertPptTikzPicture'))
        self.assertLess(session.index('InsertPptTikzPicture'), session.index('AcknowledgeBridgeSession'))
        insertion = source.split('Private Function InsertPptTikzPicture(', 1)[1].split('End Function', 1)[0]
        self.assertIn('leftPt = sourceShape.Left', insertion)
        self.assertIn('topPt = sourceShape.Top', insertion)
        self.assertIn('TryAddPptPicture(slide, diagram.PngPath, leftPt, topPt, diagram.WidthPt, diagram.HeightPt)', insertion)
        for property_name, expected in (('Width', 'diagram.WidthPt'), ('Height', 'diagram.HeightPt'),
                                        ('Left', 'leftPt'), ('Top', 'topPt')):
            self.assertIn(f'Abs(picture.{property_name} - {expected}) > 1#', insertion)
        self.assertLess(insertion.index('TagPptTikzPicture'), insertion.index('CommitPptSourceRemoval'))
        metadata = source.split('Private Sub TagPptTikzPicture(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('shp.Tags.Add "EQNTIDE_TIKZ_FLAG", "1"', metadata)
        self.assertIn('shp.Tags.Add "EQNTIDE_TIKZ_TAG", tikzTag', metadata)
        self.assertIn('shp.AlternativeText = tikzTag', metadata)
        classify = source.split('Private Function IsEqnTideTikzShape(', 1)[1].split('End Function', 1)[0]
        self.assertIn('shp.Tags("EQNTIDE_TIKZ_FLAG") = "1"', classify)
        self.assertIn('Left$(shp.AlternativeText, 12) = "EqnTideTikZ:"', classify)
        read_tag = source.split('Private Function ReadPptTikzTag(', 1)[1].split('End Function', 1)[0]
        self.assertIn('tagged = shp.Tags("EQNTIDE_TIKZ_TAG")', read_tag)
        self.assertIn('alternative = shp.AlternativeText', read_tag)

    def test_tikz_bridge_contract_and_toggle_isolation(self):
        source = self.vba_module
        opening = source.split('Private Function OpenTikzSession(', 1)[1].split('End Function', 1)[0]
        for fragment in ('"/session/open"', '""source_app""', '""action_id""', '""operation""',
                         '""kind"":""tikz""', '""data""', '""format""', '""target_mode"":""tikz""'):
            self.assertIn(fragment, opening)
        self.assertIn('""width_pt"":" & FormatSingleInvariant(widthPt)', opening)
        session = source.split('Private Sub RunPptTikzEditor(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('widthPt = shp.Width', session)
        self.assertIn('widthPt = ActivePresentation.PageSetup.SlideWidth / 3', session)
        wait = source.split('Private Function WaitForTikzResult(', 1)[1].split('End Function', 1)[0]
        self.assertIn('"/wait?timeout=1"', wait)
        self.assertIn('ReadTikzRenderResult response, "tikz_code", "tikz_tag", diagram', wait)
        for endpoint in ('/analyze/tikz', '/tikz/compile', '/tikz/extract'):
            self.assertIn(f'PostTikzJson("{endpoint}"', source)
        compile_tikz = source.split('Private Function CompileTikz(', 1)[1].split('End Function', 1)[0]
        self.assertIn('""operation"":""toggle_tikz""', compile_tikz)
        self.assertRegex(compile_tikz, r'If statusCode = 422 Then[\s\S]+?"error"[\s\S]+?"log"[\s\S]+?Exit Function')
        toggle_text = source.split('Private Sub TogglePptTikzText(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('For idx = last To first Step -1', toggle_text)
        self.assertIn('FindMathZoneAtTextRange(shp, target)', toggle_text)
        self.assertRegex(toggle_text, r'If CompileTikz\([^\n]+\) Then[\s\S]+?InsertPptTikzPicture[\s\S]+?End If')
        pic_to_text = source.split('Private Function TogglePptTikzPicture(', 1)[1].split('End Function', 1)[0]
        self.assertIn('ExtractTikzCode(data, "tikz_tag")', pic_to_text)
        self.assertIn('ReplacePptPictureWithTextbox slide, shp, code, 18', pic_to_text)
        latex_metadata = source.split('Private Function TryReadEqnTidePictureMetadata(', 1)[1].split('End Function', 1)[0]
        self.assertIn('If IsEqnTideTikzShape(shp) Then Exit Function', latex_metadata)
        ribbon_toggle = source.split('Public Sub RibbonToggleTikz(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('ToggleTikzMacro', ribbon_toggle)
        self.assertNotIn('ToggleLatexMacro', ribbon_toggle)

    def test_powerpoint_sessions_disable_native_omml_and_keep_picture_output(self):
        source = self.vba_module
        self.assertIn('Private Const SOURCE_APP As String = "powerpoint"', source)
        self.assertIn('""source_app"":" & JsonEscape(SOURCE_APP)', source)
        self.assertIn('initialMode = "mathtype"', source)
        self.assertIn("Native OMML equations are not supported in PowerPoint.", source)
        for removed in (
            "ReadPresentationMathZone", "ExtractSlideMath", "ReadMathZoneData",
            "PasteMathML", "InsertOmmlInNewTextbox", "OpenClipboard",
        ):
            self.assertNotIn(removed, source)
        result_handler = source.split("Private Sub ApplySessionReadyResult(", 1)[1].split("End Sub", 1)[0]
        self.assertIn('If outMode = "mathtype" Then', result_handler)
        self.assertIn("InsertPictureEquation", result_handler)
        self.assertIn("Native OMML equations are not supported in PowerPoint.", result_handler)
        self.assertIn('Declare PtrSafe Sub SleepMs', source)

    def test_vba_picture_bridge_contracts_and_guards(self):
        source = self.vba_module
        self.assertIn("X-EqnTide-Token", source)
        self.assertIn('"/target"', source)
        self.assertIn('"/analyze/latex"', source)
        self.assertIn('"/convert/snippets"', source)
        self.assertIn('"/diagnostics/client-error"', source)
        self.assertIn('"picture"', source)
        self.assertIn("Shapes.AddPicture", source)
        self.assertIn("Shapes.AddTextbox", source)
        self.assertIn("TextFrame2.TextRange.MathZones", source)
        self.assertIn('""max_match_len"":2000', source)
        self.assertNotIn("VBScript.RegExp", source)
        self.assertIn("eqntide://open?tab=batch", source)
        self.assertIn("DeleteTempFileQuietly", source)

        self.assertNotIn("ByVal json As String", source)
        self.assertNotIn("ByVal payload As String", source)
        self.assertIn("ByRef payload As String", source)
        self.assertIn("Private Const MAX_SNIPPET_CHUNK_ITEMS As Long = 64", source)
        self.assertIn("Private Const MAX_SNIPPET_CHUNK_BYTES As Long = 4194304", source)
        self.assertIn("Private Function HasDelimitedLatexCue(ByRef text As String) As Boolean", source)
        cue_fn = source.split("Private Function HasDelimitedLatexCue(", 1)[1].split("End Function", 1)[0]
        self.assertIn('InStr(pos + 1, text, "$", vbBinaryCompare)', cue_fn)
        self.assertIn('"\\["', cue_fn)
        self.assertIn('"\\("', cue_fn)
        for name in ("ParseAnalyzeLatexResponse", "ParseBatchConvertResponse"):
            parser = source.split(f"Private Function {name}(", 1)[1].split("End Function", 1)[0]
            self.assertNotIn("JsonSkipValue", parser)

        escape_fn = source.split("Private Function JsonEscape(", 1)[1].split("End Function", 1)[0]
        parse_str_fn = source.split("Private Function JsonParseString(", 1)[1].split("End Function", 1)[0]
        self.assertIn("Replace$(", escape_fn)
        self.assertIn('Join(chunks, "")', parse_str_fn)

    def test_toggle_latex_batches_textboxes_and_reads_picture_metadata_once(self):
        source = self.vba_module
        toggle_shapes = source.split("Private Sub ToggleSelectedShapes(", 1)[1].split("End Sub", 1)[0]
        self.assertIn("TryReadEqnTidePictureMetadata(", toggle_shapes)
        self.assertIn("TryReadEqnTidePictureMetadata(", source.split("Private Sub EditInNativeDesktop(", 1)[1].split("End Sub", 1)[0])
        self.assertNotIn("IsEqnTidePictureShape", source)
        self.assertNotIn("ReadShapeMetadata", source)
        meta_fn = source.split("Private Function TryReadEqnTidePictureMetadata(", 1)[1].split("End Function", 1)[0]
        self.assertIn("shp.Tags.Count", meta_fn)

        queue_idx = toggle_shapes.index("QueueDelimitedLatexInTextRange(")
        flush_idx = toggle_shapes.index("FlushPptLatexBatch slide, actionId, ltxChunkShapes")
        delete_idx = toggle_shapes.index("DeleteShapeIfEmptyText shapes(idx)")
        self.assertLess(queue_idx, flush_idx)
        self.assertLess(flush_idx, delete_idx)
        self.assertNotIn("targetMode", toggle_shapes)

        queue_fn = source.split("Private Function QueueDelimitedLatexInTextRange(", 1)[1].split("End Function", 1)[0]
        self.assertIn("matchFonts(idx) = ResolveTextRangeFontSize(subTr, parentShape)", queue_fn)
        self.assertNotIn("QueryBridgeTargetMode", source)
        self.assertNotIn("WaitForBridgeTargetMode", source)
        self.assertIn("Private Function WaitForBridgeReady(", source)
        self.assertIn("For idx = startIdx To endIdx Step -1", queue_fn)
        self.assertNotIn("fullTr.Characters(matchStarts(idx)", queue_fn)
        self.assertNotIn("matchValues(", queue_fn)

        flush_fn = source.split("Private Sub FlushPptLatexBatch(", 1)[1].split("End Sub", 1)[0]
        self.assertIn("chunkShapes(idx).TextFrame.TextRange.Characters(chunkStarts(idx), chunkLens(idx))", flush_fn)
        self.assertIn("ResolveTextRangeCoords subTr, chunkShapes(idx)", flush_fn)

    def test_replacements_prepare_and_verify_before_source_removal(self):
        source = self.vba_module
        insertion = source.split('Private Function InsertPictureEquation(', 1)[1].split('End Function', 1)[0]
        self.assertIn(') As Object', insertion)
        self.assertLess(insertion.index('TagShapeMetadata picShape'), insertion.index('DeletePptText snapshot'))
        self.assertLess(insertion.index('PreparePptLayer slide, picShape'), insertion.index('CommitPptSourceRemoval'))
        placement = source.split('Private Sub PreparePptLayer(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('PptAngleDelta(stage.Rotation, source.Rotation) > 0.02', placement)
        self.assertLess(placement.index('stage.Flip 0'), placement.index('stage.Rotation = source.Rotation'))
        self.assertIn('stage.HorizontalFlip <> source.HorizontalFlip', placement)
        self.assertIn('stage.VerticalFlip <> source.VerticalFlip', placement)
        self.assertIn('RestorePptText(snapshot)', insertion)
        self.assertIn('RemovePptStage(slide, picShape)', insertion)
        result_handler = source.split('Private Sub ApplySessionReadyResult(', 1)[1].split('End Sub', 1)[0]
        self.assertNotIn('targetShape.Delete', result_handler)
        self.assertNotIn('targetSubRange.Delete', result_handler)
        replacement = source.split('Private Sub ReplacePptPictureWithTextbox(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(replacement.index('Shapes.AddTextbox'), replacement.index('CommitPptSourceRemoval'))
        self.assertIn('RequireReplaceablePptShape slide, shp', replacement)
        self.assertIn('PPT_RECOVERY_REQUIRED', source)
        self.assertIn('Then delimiter = "$$"', source)
        self.assertIn('delimiter & latexText & delimiter', source)
        self.assertNotRegex(source, r'\.Undo(?:\s|\()')

    def test_toggle_latex_skips_native_omml_without_aborting_mixed_selections(self):
        source = self.vba_module
        self.assertNotIn("ConvertMathZoneToLatex", source)
        toggle_shapes = source.split("Private Sub ToggleSelectedShapes(", 1)[1].split("End Sub", 1)[0]
        toggle_text = source.split("Private Sub ToggleSelectionText(", 1)[1].split("End Sub", 1)[0]

        self.assertIn("skippedOmml = skippedOmml + 1", toggle_shapes)
        self.assertNotIn("bridgeAborted = True", toggle_shapes)
        self.assertNotIn("ReportClientError", toggle_shapes)
        self.assertIn("If Not anyHandled Then", toggle_shapes)
        self.assertIn("If skippedOmml > 0 Then", toggle_shapes)
        self.assertIn("Native OMML equations are not supported in PowerPoint.", toggle_shapes)
        self.assertLess(
            toggle_shapes.index("FlushPptPictureBatch slide, actionId, picChunkShapes"),
            toggle_shapes.index("If Not anyHandled Then"),
        )
        self.assertLess(
            toggle_shapes.index("FlushPptLatexBatch slide, actionId, ltxChunkShapes"),
            toggle_shapes.index("If Not anyHandled Then"),
        )

        self.assertIn("If hasOverlappingMathZone Then", toggle_text)
        self.assertIn("Native OMML equations are not supported in PowerPoint.", toggle_text)
        omml_branch = toggle_text.split("If hasOverlappingMathZone Then", 1)[1].split("End If", 1)[0]
        self.assertNotIn("bridgeAborted = True", omml_branch)
        self.assertNotIn("ReportClientError", omml_branch)

    def test_hardened_vba_session_color_and_cleanup_contracts(self):
        source = self.vba_module
        toggle_macro = source.split("Public Sub ToggleLatexMacro()", 1)[1].split("End Sub", 1)[0]
        edit_macro = source.split("Private Sub EditInNativeDesktop(", 1)[1].split("End Sub", 1)[0]
        save_recovery = source.split("Private Function SaveRecoveryPayload(", 1)[1].split("End Function", 1)[0]
        flush_latex = source.split("Private Sub FlushPptLatexBatch(", 1)[1].split("End Sub", 1)[0]
        restore_text = source.split("Private Function RestorePptText(", 1)[1].split("End Function", 1)[0]
        try_add = source.split("Private Function TryAddPptPicture(", 1)[1].split("End Function", 1)[0]
        require_shape = source.split("Private Sub RequireReplaceablePptShape(", 1)[1].split("End Sub", 1)[0]
        require_anim = source.split("Private Sub RequireNoPptAnimation(", 1)[1].split("End Sub", 1)[0]
        send_post = source.split("Private Function SendBridgePostJson(", 1)[1].split("End Function", 1)[0]
        call_batch = source.split("Private Function CallBridgeSnippets(", 1)[1].split("End Function", 1)[0]

        self.assertIn("On Error GoTo -1", toggle_macro)
        self.assertIn("Toggle LaTeX completed with skipped items or errors.", toggle_macro)
        self.assertIn("On Error GoTo -1", edit_macro)
        self.assertIn("Set cancelHttp = CreateObject(", edit_macro)
        self.assertIn('probeHttp.Open "GET", BRIDGE_ROOT & "/session/" & sessionId, False', edit_macro)
        self.assertIn("RequireReplaceablePptShape slide, targetShape", edit_macro)
        self.assertIn("Multiple objects are selected. Select a single EqnTide equation picture to edit.", edit_macro)
        self.assertIn("Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX.", edit_macro)
        self.assertNotIn("FindDelimitedLatexAtCaret", source)
        self.assertNotIn("StripDelimiters", source)
        self.assertNotIn('editKind = "shape_text"', edit_macro)
        self.assertNotIn('editKind = "text_range"', edit_macro)
        self.assertIn("On Error GoTo -1", save_recovery)
        self.assertIn("If stream.State <> 0 Then stream.Close", save_recovery)
        self.assertIn("sourceText.Text <> chunkRawTexts(sourceIndex)", flush_latex)
        self.assertIn("CleanupBatchResultFiles results, idx, resultCount", flush_latex)
        self.assertIn("On Error GoTo -1\r\n    On Error GoTo 0", flush_latex)
        commit_rm = source.split("Private Sub CommitPptSourceRemoval(", 1)[1].split("End Sub", 1)[0]
        self.assertIn("On Error GoTo -1\r\n    On Error GoTo 0", commit_rm)
        delete_text = source.split("Private Sub DeletePptText(", 1)[1].split("End Sub", 1)[0]
        self.assertIn('.Text = ""', delete_text)
        self.assertNotIn('.Delete', delete_text)
        self.assertIn('ExtractJsonField(probeHttp.responseText, "state")', edit_macro)
        self.assertIn("PptColorMatches(character.Font.Color,", restore_text)
        self.assertIn("picture.LockAspectRatio = msoFalse", try_add)
        self.assertIn("Abs(picture.Width - widthPt) > 0.5", try_add)
        self.assertIn("isChild = shape.Child", require_shape)
        self.assertIn("FindPptShapeIndex(slide, shape.Id)", require_shape)
        self.assertNotIn("slide.Shapes(shape.ZOrderPosition)", source)
        self.assertIn("FindPptShapeIndex(slide, sourceId)", commit_rm)
        validate_source = source.split("Private Sub ValidatePptSource(", 1)[1].split("End Sub", 1)[0]
        self.assertIn('FindPptShapeIndex(slide, source("Id"))', validate_source)
        self.assertIn("effect.Timing.TriggerShape", require_anim)
        self.assertIn('m_CachedBridgeToken = ""', send_post)
        self.assertIn('WaitForBridgeReady(25)', send_post)
        self.assertIn('eqntide://open', send_post)
        self.assertIn("CleanupBatchResultFiles results, 0, resultCount", call_batch)
        self.assertNotIn('Toggle LaTeX Succeeded!', toggle_macro)
        toggle_shapes = source.split('Private Sub ToggleSelectedShapes(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If LCase$(eqMode) = "omml" Then', toggle_shapes)
        self.assertIn('No LaTeX source stored for an equation shape.', toggle_shapes)
        get_slide = source.split('Private Function GetActiveSlide(', 1)[1].split('End Function', 1)[0]
        self.assertIn('win.Selection.SlideRange(1)', get_slide)
        self.assertIn('Open a presentation slide before editing equations.', source)
        self.assertIn('Failed to edit equation.', edit_macro)
        self.assertIn('Failed to insert equation.', edit_macro)
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        edit_btn = self.ribbon.find('.//r:button[@id="btnEditEquation"]', ns)
        self.assertEqual(edit_btn.attrib['getSupertip'], 'RibbonGetSupertip')
        self.assertNotIn('supertip', edit_btn.attrib)

    def test_notifications_use_short_authenticated_requests_and_local_fallback(self):
        source = self.vba_module
        helper = source.split("Private Sub NotifyEqnTide(", 1)[1].split("End Sub", 1)[0]
        signature = (
            'ByVal code As String, ByVal level As String, ByVal message As String, '
            'Optional ByVal detail As String = "", Optional ByVal foundCount As Long = -1, '
            'Optional ByVal convertedCount As Long = -1, Optional ByVal skippedCount As Long = -1, '
            'Optional ByVal operation As String = "", Optional ByVal actionId As String = "", '
            'Optional ByVal allowBridge As Boolean = True)'
        )
        self.assertTrue(helper.startswith(signature))
        for expected in (
            'On Error GoTo Fallback', 'If allowBridge Then',
            'token = ReadBridgeToken()', 'If Len(token) > 0 Then',
            'Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")',
            'http.setTimeouts 250, 250, 400, 600',
            'http.Open "POST", BRIDGE_ROOT & "/dialog/notify", False',
            'http.setRequestHeader "Content-Type", "application/json"',
            'http.setRequestHeader "X-EqnTide-Token", token', 'http.send payload',
            'If http.Status = 202 Or http.Status = 200 Then Exit Sub',
            'If foundCount >= 0 Then',
            'Case "warning": icon = vbExclamation',
            'Case "error": icon = vbCritical', 'Case Else: icon = vbInformation',
            'lang = ActiveRibbonLanguage()',
            'localizedMsg = LookupAddinText(lang, "dialog." & code)',
            'If Len(localizedMsg) = 0 Then localizedMsg = message',
            'fallbackText = localizedMsg',
            'fallbackText & vbCrLf & vbCrLf & foundLabel & ": " & foundCount & vbCrLf',
            'convertedLabel & ": " & convertedCount & vbCrLf & skippedLabel & ": " & skippedCount',
            'If Len(detail) > 0 Then fallbackText = fallbackText & vbCrLf & vbCrLf & detail',
            'ShowUnicodeMsgBox fallbackText, icon, "EqnTide"',
        ):
            self.assertIn(expected, helper)
        for field, variable in (
            ('source_app', 'SOURCE_APP'), ('code', 'code'), ('level', 'level'),
            ('message', 'message'), ('action_id', 'actionId'),
            ('operation', 'operation'), ('detail', 'detail'),
        ):
            self.assertIn(f'""{field}"":" & JsonEscape({variable})', helper)
        for variable in ('actionId', 'operation', 'detail'):
            self.assertIn(f'If Len({variable}) > 0 Then payload = payload &', helper)
        self.assertIn('""stats"":{""found"":" & CStr(foundCount)', helper)
        self.assertIn('""converted"":" & CStr(convertedCount)', helper)
        self.assertIn('""skipped"":" & CStr(skippedCount)', helper)
        self.assertLess(helper.index('If allowBridge Then'), helper.index('ReadBridgeToken()'))
        self.assertLess(helper.index('If Len(token) > 0 Then'), helper.index('CreateObject('))
        self.assertLess(helper.index('Then Exit Sub'), helper.index('Fallback:'))
        self.assertGreater(helper.index('lang = ActiveRibbonLanguage()'), helper.index('Fallback:'))
        for label, key, english in (
            ('foundLabel', 'found', 'Found'),
            ('convertedLabel', 'converted', 'Converted'),
            ('skippedLabel', 'skipped', 'Skipped / Errors'),
        ):
            self.assertIn(f'{label} = LookupAddinText(lang, "dialog.{key}")', helper)
            self.assertIn(f'If Len({label}) = 0 Then {label} = "{english}"', helper)
        for forbidden in ('eqntide://open', 'SendBridgePostJson', 'WaitForBridgeReady', 'm_SnippetHttp'):
            self.assertNotIn(forbidden, helper)
        unicode_helper = source.split('Private Sub ShowUnicodeMsgBox(', 1)[1].split('End Sub', 1)[0]
        outside_helper = source.replace('Private Sub ShowUnicodeMsgBox(' + unicode_helper + 'End Sub', '')
        self.assertNotRegex(outside_helper, r'(?i)\bMsgBox\b')
        self.assertEqual(len(re.findall(r'(?im)^\s*MsgBox\s', source)), 1)
        for obsolete in ('Toggle LaTeX Succeeded!', 'start-server.bat', 'EqnTide Bridge'):
            self.assertNotIn(obsolete, source)
        self.assertTrue((ROOT / 'addins/powerpoint/EqnTide.bas').read_bytes().isascii())

    def test_ribbon_language_callbacks_initialize_on_load_without_mid_session_invalidation(self):
        source = self.vba_module.replace('\r\n', '\n')
        self.assertIn('Private m_RibbonLang As String', source)
        on_load = source.split('Public Sub RibbonOnLoad(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('Set m_Ribbon = ribbon', on_load)
        self.assertIn('m_RibbonLang = ReadUiLanguage()', on_load)
        self.assertIn('EnsureAppEvents', on_load)
        active = source.split('Private Function ActiveRibbonLanguage()', 1)[1].split('End Function', 1)[0]
        self.assertIn('If Len(m_RibbonLang) = 0 Then m_RibbonLang = ReadUiLanguage()', active)
        self.assertIn('ActiveRibbonLanguage = m_RibbonLang', active)
        self.assertNotIn('RefreshRibbonLanguage', source)
        self.assertNotIn('m_Ribbon.Invalidate', source)
        for suffix in ('Label', 'Screentip', 'Supertip'):
            callback = source.split(
                f'Public Sub RibbonGet{suffix}(control As IRibbonControl, ByRef returnedVal)', 1
            )[1].split('End Sub', 1)[0]
            self.assertIn(
                f'returnedVal = LookupAddinText(ActiveRibbonLanguage(), "ribbon." & control.ID & ".{suffix.lower()}")',
                callback,
            )
        self.assertNotIn('App_WindowActivate', self.events_module)

    def test_ui_language_reads_disk_fresh_and_defaults_to_english(self):
        reader = self.vba_module.split('Private Function ReadUiLanguage()', 1)[1].split('End Function', 1)[0]
        for expected in (
            'ReadUiLanguage = "en"', 'On Error GoTo LanguageError',
            'CreateObject("WScript.Shell")', 'CreateObject("Scripting.FileSystemObject")',
            'shell.ExpandEnvironmentStrings("%LOCALAPPDATA%")',
            r'\eqntide\EqnTide\data\ui.language',
            'fso.FileExists(languagePath)', 'fso.OpenTextFile(languagePath, 1, False)',
            'LCase$(Trim$(Replace$(Replace$(stream.ReadAll, vbCr, ""), vbLf, "")))',
            'Case "en", "vi", "ru": ReadUiLanguage = lang', 'stream.Close',
            'LanguageError:',
        ):
            self.assertIn(expected, reader)
        self.assertNotIn('m_RibbonLang', reader)
        self.assertIn('ReadUiLanguage = "en"', reader.split('LanguageError:', 1)[1])

    def test_unicode_message_box_supports_both_pointer_widths_and_fallback(self):
        source = self.vba_module
        declarations = source.split('#If VBA7 Then', 1)[1].split('#End If', 1)[0]
        modern, legacy = declarations.split('#Else', 1)
        for branch, modifier, pointer in ((modern, 'PtrSafe ', 'LongPtr'), (legacy, '', 'Long')):
            self.assertIn(
                f'Private Declare {modifier}Function MessageBoxW Lib "user32" (ByVal hWnd As {pointer}, '
                f'ByVal lpText As {pointer}, ByVal lpCaption As {pointer}, ByVal uType As Long) As Long',
                branch,
            )
            self.assertIn(f'Private Declare {modifier}Function GetActiveWindow Lib "user32" () As {pointer}', branch)
        helper = source.split(
            'Private Sub ShowUnicodeMsgBox(ByVal text As String, ByVal style As Long, ByVal caption As String)', 1
        )[1].split('End Sub', 1)[0]
        self.assertIn('On Error GoTo FallbackMsgBox', helper)
        self.assertIn('MessageBoxW GetActiveWindow(), StrPtr(text), StrPtr(caption), style', helper)
        self.assertLess(helper.index('Exit Sub'), helper.index('FallbackMsgBox:'))
        self.assertIn('MsgBox text, style, caption', helper.split('FallbackMsgBox:', 1)[1])

    def test_generated_i18n_section_covers_ribbon_and_dialog_keys_and_is_ascii(self):
        source = self.vba_module
        begin = "' BEGIN GENERATED ADDIN I18N"
        end = "' END GENERATED ADDIN I18N"
        self.assertEqual(source.count(begin), 1)
        self.assertEqual(source.count(end), 1)
        self.assertTrue(source.rstrip().endswith(end))
        generated = source.split(begin, 1)[1].split(end, 1)[0]
        self.assertIn('Private Function LookupAddinText(ByVal lang As String, ByVal key As String) As String', generated)
        namespace = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        for tag in ('group', 'button'):
            for control in self.ribbon.findall(f'.//r:{tag}', namespace):
                control_id = control.attrib['id']
                for attribute in ('Label', 'Screentip', 'Supertip'):
                    if 'get' + attribute in control.attrib:
                        self.assertIn(f'"ribbon.{control_id}.{attribute.lower()}"', generated)
        codes = set(re.findall(r'NotifyEqnTide "([a-z_]+)"', source))
        for key in {code for code in codes if not code.startswith('tikz_')} | {'found', 'converted', 'skipped'}:
            self.assertIn(f'"dialog.{key}"', generated)
        for filename in ('EqnTide.bas', 'EqnTideEvents.cls'):
            self.assertTrue((ROOT / 'addins/powerpoint' / filename).read_bytes().isascii())
        self.assertTrue(source.isascii())
        self.assertTrue(self.events_module.isascii())

    def test_notification_codes_use_standard_english_messages(self):
        source = self.vba_module.replace(' _\r\n', '').replace(' _\n', '')
        expected = {
            'action_busy': ('info', 'An equation conversion is already running. Wait for it to finish.'),
            'no_active_slide': ('info', 'Open a presentation slide before editing equations.'),
            'toggle_nothing_found': ('info', 'Place the cursor inside a delimited LaTeX formula or select an EqnTide equation.'),
            'toggle_partial': ('warning', 'Toggle LaTeX completed with skipped items or errors.'),
            'toggle_failed': ('error', 'Toggle LaTeX could not convert any formulas.'),
            'toggle_recovery_stopped': ('error', 'Toggle LaTeX stopped because the slide changed or host recovery was required.'),
            'toggle_unsupported_formula': ('warning', 'Skipped an unsupported formula or equation.'),
            'edit_multiple_selected': ('info', 'Multiple objects are selected. Select a single EqnTide equation picture to edit.'),
            'edit_select_single_equation': ('info', 'Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX.'),
            'edit_select_single_tikz': ('info', 'Select a single TikZ image to edit. To convert TikZ source text, use Toggle TikZ.'),
            'edit_invalid_picture_metadata': ('info', 'The selected picture does not contain EqnTide equation metadata.'),
            'omml_unsupported_in_slides': ('info', 'Native OMML equations are not supported in PowerPoint.'),
            'insert_failed': ('error', 'Failed to insert equation.'),
            'edit_failed': ('error', 'Failed to edit equation.'),
            'toggle_error': ('error', 'Toggle LaTeX failed.'),
            'bridge_request_failed': ('error', 'EqnTide bridge request failed.'),
            'bridge_unavailable': ('error', 'EqnTide desktop is not running or could not be reached. Launch EqnTide and try again.'),
            'uri_handler_missing': ('error', 'Please install EqnTide desktop and register its URI handler.'),
            'tikz_insert_failed': ('error', 'TikZ insertion failed.'),
            'tikz_edit_failed': ('error', 'The TikZ editor action failed.'),
            'tikz_toggle_failed': ('error', 'Toggle TikZ failed.'),
            'tikz_toggle_partial': ('warning', 'Some TikZ items could not be converted.'),
            'tikz_nothing_found': ('info', 'Select a TikZ picture or TikZ source, or place the cursor inside a TikZ block.'),
        }
        calls = re.findall(r'NotifyEqnTide "([a-z_]+)", "([a-z]+)",\s*"([^"]*)"([^\r\n]*)', source)
        self.assertEqual({code for code, *_ in calls}, set(expected))
        for code, level, message, arguments in calls:
            with self.subTest(code=code):
                self.assertEqual((level, message), expected[code])
                if code in ('bridge_unavailable', 'uri_handler_missing'):
                    self.assertIn('allowBridge:=False', arguments)
                if code in ('toggle_failed', 'toggle_partial', 'toggle_recovery_stopped', 'toggle_error'):
                    self.assertIn('batchFound, batchConverted, batchFound - batchConverted', arguments)

    def test_toggle_success_is_silent_and_failures_include_details(self):
        toggle = self.vba_module.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        summary = toggle.split('If Not bridgeAborted Then', 1)[1].split('GoTo ToggleActionCleanup', 1)[0]
        self.assertIn('If batchFound > 1 And batchConverted < batchFound Then', summary)
        self.assertIn('If batchConverted = 0 Then', summary)
        failed, partial = summary.split('            Else', 1)
        self.assertIn('NotifyEqnTide "toggle_failed", "error"', failed)
        self.assertIn('NotifyEqnTide "toggle_partial", "warning"', partial)
        self.assertEqual(summary.count('lastHttpErr, batchFound, batchConverted, batchFound - batchConverted'), 3)
        single = summary.split('ElseIf batchFound = 1 And batchConverted = 0 And Len(lastHttpErr) > 0 Then', 1)[1]
        self.assertIn('NotifyEqnTide "toggle_failed", "error"', single)
        self.assertIn('lastHttpErr, batchFound, batchConverted, batchFound - batchConverted', single)
        self.assertEqual(summary.count('NotifyEqnTide '), 3)
        self.assertNotIn('Else\r\n', single)
        self.assertNotIn('Else\n', single)
        self.assertIn('If errNum = PPT_RECOVERY_REQUIRED Or errNum = NATIVE_SOURCE_CONFLICT Then', toggle)

    def test_powerpoint_memory_and_run_snapshot_contracts(self):
        source = self.vba_module
        capture_text = source.split('Private Sub CapturePptText(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('CollectPptRunCuts shape, snapshot, rawLen, cuts, cutCount', capture_text)
        self.assertIn('CapturePptRunWithBisection shape, snapshot, cuts(idx), spanLen', capture_text)
        self.assertNotIn('RequireNoPptActions character', capture_text)

        restore_text = source.split('Private Function RestorePptText(', 1)[1].split('End Function', 1)[0]
        self.assertIn('fontEntry("Offset")', restore_text)
        self.assertIn('fontEntry("Length")', restore_text)

        end_action = source.split('Private Sub EndNativeAction()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('Set m_Fso = Nothing', end_action)
        self.assertIn('GetPptFso()', source.split('Private Function InsertPictureEquation(', 1)[1].split('End Function', 1)[0])
        self.assertIn('GetPptFso()', source.split('Private Sub DeleteTempFileQuietly(', 1)[1].split('End Sub', 1)[0])

        for flush_name in ('FlushPptLatexBatch', 'FlushPptPictureBatch'):
            flush_sub = source.split(f'Private Sub {flush_name}(', 1)[1].split('End Sub', 1)[0]
            self.assertIn('Erase sources', flush_sub)
            self.assertTrue('ReleasePptLatexSlots' in flush_sub or 'ReleasePptPictureSlots' in flush_sub)

        edit_macro = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('AcknowledgeBridgeSession sessionId', edit_macro)
        ack_sub = source.split('Private Sub AcknowledgeBridgeSession(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('"/session/" & sessionId & "/ack"', ack_sub)

        collect_cuts = source.split('Private Sub CollectPptRunCuts(', 1)[1].split('End Sub', 1)[0]
        self.assertNotIn('uniqueCount = 0 Or cuts(', collect_cuts)
        self.assertIn('If uniqueCount = 0 Then', collect_cuts)
        self.assertIn('ElseIf cuts(leftIdx) <> cuts(uniqueCount - 1) Then', collect_cuts)
        self.assertIn('InStr(snapshot.SourceText, vbCr) > 0 Or InStr(snapshot.SourceText, vbLf) > 0', capture_text)
        self.assertIn('Multiline bulleted text cannot be recovered safely.', capture_text)

    def test_powerpoint_double_click_interception_targets_eqntide_pictures_only(self):
        source = self.vba_module
        handler = source.split('Public Sub HandleWindowBeforeDoubleClick(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If m_ActionBusy Then Exit Sub', handler)
        self.assertIn('If Sel.Type <> ppSelectionShapes Then Exit Sub', handler)
        self.assertIn('If Sel.ShapeRange.Count <> 1 Then Exit Sub', handler)
        self.assertIn('If targetShape.Type <> msoPicture Then Exit Sub', handler)
        self.assertIn('If isChild = msoTrue Then Exit Sub', handler)
        self.assertIn('TryReadEqnTidePictureMetadata(targetShape', handler)
        self.assertIn('If LCase$(picMode) = "omml" Then Exit Sub', handler)
        self.assertIn('Cancel = True', handler)
        self.assertIn('ScheduleDeferredEditEquation', handler)

        scheduler = source.split('Private Sub ScheduleDeferredEditEquation(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('SetWinTimer(0, 0, 10, AddressOf DeferredDoubleClickEditTimer)', scheduler)
        timer_cb = source.split('Public Sub DeferredDoubleClickEditTimer(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(timer_cb.index('KillWinTimer'), timer_cb.index('EditEquationMacro'))
        self.assertIn('On Error GoTo Cleanup', timer_cb)
        self.assertNotIn('On Error GoTo 0', timer_cb)
        self.assertIn('EnsureAppEvents', source.split('Public Sub Auto_Open()', 1)[1].split('End Sub', 1)[0])
        self.assertIn('EnsureAppEvents', source.split('Public Sub RibbonOnLoad(', 1)[1].split('End Sub', 1)[0])

        auto_close = source.split('Public Sub Auto_Close()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('KillWinTimer 0, m_DeferredEditTimerId', auto_close)
        self.assertIn('m_DeferredEditTimerId = 0', auto_close)
        self.assertIn('Set m_AppEvents = Nothing', auto_close)

    def test_toggle_latex_forwards_textframe_window_only_when_tikzpicture_is_present(self):
        source = self.vba_module
        self.assertIn('Private Const MAX_TIKZ_STORY_CONTEXT_CHARS As Long = 4194304', source)
        ctx_fn = source.split('Private Sub ResolvePptLatexContext(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If scopeTr.Start <= fullTr.Start And scopeTr.Length >= fullTr.Length Then Exit Sub', ctx_fn)
        self.assertIn(r'InStr(1, fullText, "\begin{tikzpicture}", vbBinaryCompare) = 0', ctx_fn)
        self.assertIn('fullTr.Characters(1, winStart).Text', ctx_fn)
        self.assertIn('winStart = Len(prefixText)', ctx_fn)
        self.assertIn('StrComp(Mid$(fullText, winStart + 1, Len(scopeText)), scopeText, vbBinaryCompare) <> 0', ctx_fn)

        analyze_fn = source.split('Private Function CallAnalyzeLatex(', 1)[1].split('End Function', 1)[0]
        self.assertIn('Optional ByVal selectionStartUtf16 As Long = -1', analyze_fn)
        self.assertIn('Optional ByVal selectionEndUtf16 As Long = -1', analyze_fn)
        self.assertIn('""selection_start_utf16"":', analyze_fn)
        self.assertIn('""selection_end_utf16"":', analyze_fn)

        toggle_sel = source.split('Private Sub ToggleSelectionText(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('ResolvePptLatexContext fullTr, selTr, selText, bareAnalyzeText, bareWinStart, bareWinEnd', toggle_sel)
        self.assertIn('CallAnalyzeLatex(bareAnalyzeText, "bare_check", -1, bareMatches, bareMatchCount, bareEnclosing, isBareLatex, errKind, lastHttpErr, True, bareWinStart, bareWinEnd)', toggle_sel)

        queue_fn = source.split('Private Function QueueDelimitedLatexInTextRange(', 1)[1].split('End Function', 1)[0]
        self.assertIn('ResolvePptLatexContext fullTr, scopeTr, scopeText, analyzeText, winStartUtf16, winEndUtf16', queue_fn)
        self.assertIn('CallAnalyzeLatex(analyzeText, analyzeMode, caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr, True, winStartUtf16, winEndUtf16)', queue_fn)


if __name__ == "__main__":
    unittest.main()
