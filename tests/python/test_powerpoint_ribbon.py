"""Validate packaged PowerPoint PPAM PresentationML, Ribbon UI, icons, and VBA streams.

Run: python3 -m unittest tests/python/test_powerpoint_ribbon.py
This verifies the PPAM's XML, Ribbon relationships, and VBA streams, not PowerPoint runtime behavior.
"""

from io import BytesIO
from pathlib import Path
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
        self.assertNotIn(b"Module=EqnTide\r\n", self.project)

        macros_idx = self.directory.index(b"EqnTideMacros")
        macros_record = self.directory[macros_idx:]
        # Standard module type record (0x0021) + reserved 4 bytes
        self.assertIn(b"\x21\x00\x00\x00\x00\x00", macros_record)

        vp = VBA_Parser(str(self.ppam_path))
        try:
            extracted = [(name, code) for (_, _, name, code) in vp.extract_macros()]
        finally:
            vp.close()
        self.assertEqual(len(extracted), 1)
        self.assertEqual(extracted[0][0], "EqnTideMacros.bas")

    def test_packaged_sources_match_repository_sources_without_duplication(self):
        source = (ROOT / "addins/powerpoint/EqnTide.bas").read_text(encoding="ascii")
        self.assertEqual(self.vba_module.replace("\r\n", "\n"), source)
        self.assertEqual(self.vba_module.count("Attribute VB_Name ="), 1)
        self.assertIn('Attribute VB_Name = "EqnTideMacros"', self.vba_module)
        self.assertIn("Option Explicit", self.vba_module)
        self.assertIn("Public Sub Auto_Open()", self.vba_module)

    def test_ribbon_buttons_map_to_packaged_vba_callbacks_and_distinct_icons(self):
        ns = {"r": "http://schemas.microsoft.com/office/2009/07/customui"}
        tab = self.ribbon.find(".//r:tab", ns)
        self.assertIsNotNone(tab)
        self.assertEqual(tab.attrib["id"], "EqnTideTab")

        expected_buttons = {
            "btnInsertEquation": ("RibbonInsertEquation", "images/pencil-plus.png", "pencil-plus-32.png"),
            "btnEditEquation": ("RibbonEditEquation", "images/edit.png", "edit-32.png"),
            "btnToggleLatex": ("RibbonToggleLatex", "images/tex.png", "tex-32.png"),
            "btnBatchConverter": ("RibbonBatchConverter", "images/file-type-docx.png", "file-type-docx-32.png"),
        }
        buttons = self.ribbon.findall(".//r:button", ns)
        self.assertEqual({btn.attrib["id"] for btn in buttons}, set(expected_buttons.keys()))
        self.assertEqual(self.ribbon.findall(".//r:toggleButton", ns), [])

        rel_map = {rel.attrib["Id"]: rel.attrib["Target"] for rel in self.customui_rels}
        seen_targets = set()
        for button in buttons:
            btn_id = button.attrib["id"]
            expected_cb, expected_target, src_png = expected_buttons[btn_id]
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

        self.assertEqual(len(seen_targets), 4)

    def test_powerpoint_sessions_disable_native_omml_and_keep_picture_output(self):
        source = self.vba_module
        self.assertIn('Private Const SOURCE_APP As String = "powerpoint"', source)
        self.assertIn('""source_app"":" & JsonEscape(SOURCE_APP)', source)
        self.assertIn('initialMode = "mathtype"', source)
        self.assertIn("OMML insertion is not supported in PowerPoint.", source)
        self.assertIn("Editing native OMML equations is not supported in PowerPoint.", source)
        for removed in (
            "ReadPresentationMathZone", "ExtractSlideMath", "ReadMathZoneData",
            "PasteMathML", "InsertOmmlInNewTextbox", "OpenClipboard", "LongPtr",
        ):
            self.assertNotIn(removed, source)
        result_handler = source.split("Private Sub ApplySessionReadyResult(", 1)[1].split("End Sub", 1)[0]
        self.assertIn('If outMode = "mathtype" Then', result_handler)
        self.assertIn("InsertPictureEquation", result_handler)
        self.assertIn("OMML insertion is not supported", result_handler)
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
        self.assertLess(toggle_shapes.index("Dim targetMode As String"), toggle_shapes.index("TryReadEqnTidePictureMetadata("))

        queue_fn = source.split("Private Function QueueDelimitedLatexInTextRange(", 1)[1].split("End Function", 1)[0]
        self.assertIn("matchFonts(idx) = ResolveTextRangeFontSize(subTr, parentShape)", queue_fn)
        self.assertIn("If Len(targetMode) = 0 Then targetMode = QueryBridgeTargetMode()", queue_fn)
        self.assertIn("For idx = startIdx To endIdx Step -1", queue_fn)
        self.assertNotIn("fullTr.Characters(matchStarts(idx)", queue_fn)
        self.assertNotIn("matchValues(", queue_fn)

        flush_fn = source.split("Private Sub FlushPptLatexBatch(", 1)[1].split("End Sub", 1)[0]
        self.assertIn("chunkFullTrs(idx).Characters(chunkStarts(idx), chunkLens(idx))", flush_fn)
        self.assertIn("ResolveTextRangeCoords subTr, chunkShapes(idx)", flush_fn)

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


if __name__ == "__main__":
    unittest.main()
