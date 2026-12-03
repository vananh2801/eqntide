"""Validate packaged VBA event classes with the dependencies in word-template/test-requirements.txt.

Run: python -m unittest discover -s tests/python -p test_word_ribbon.py
This verifies the DOTM's XML and VBA streams, not Word runtime behavior.
"""
from pathlib import Path
from io import BytesIO
import unittest
import zipfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
import olefile
from oletools.olevba import decompress_stream


class WordRibbon(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with zipfile.ZipFile(ROOT / 'word-template/EqnTide.dotm') as package:
            cls.ribbon = ET.fromstring(package.read('customUI/customUI14.xml'))
            binary = package.read('word/vbaProject.bin')
        with olefile.OleFileIO(BytesIO(binary)) as ole:
            cls.project = ole.openstream('PROJECT').read()
            cls.directory = decompress_stream(ole.openstream('VBA/dir').read())
            cls.modules = {
                name: decompress_stream(ole.openstream('VBA/' + name).read()).decode('cp1252')
                for name in ('EqnTideMacros', 'ThisDocument')
            }

    def test_vba_project_modules_and_names_avoid_vbe_collision(self):
        self.assertIn(b'Name="EqnTide"\r\n', self.project)
        self.assertIn(b'Document=ThisDocument/&H00000000\r\n', self.project)
        self.assertIn(b'Module=EqnTideMacros\r\n', self.project)
        # MODULETYPE 0x0022 is required for ThisDocument, 0x0021 for standard EqnTideMacros.
        macros_idx = self.directory.index(b'EqnTideMacros')
        doc_record = self.directory[self.directory.index(b'ThisDocument'):macros_idx]
        macros_record = self.directory[macros_idx:]
        self.assertIn(b'\x22\x00\x00\x00\x00\x00', doc_record)
        self.assertIn(b'\x21\x00\x00\x00\x00\x00', macros_record)

    def test_packaged_sources_match_repository_sources_without_duplication(self):
        source = (ROOT / 'word-template/EqnTide.bas').read_text()
        self.assertEqual(self.modules['EqnTideMacros'].replace('\r\n', '\n'), source)
        self.assertEqual(self.modules['EqnTideMacros'].count('Attribute VB_Name ='), 1)
        self.assertIn('Attribute VB_Name = "ThisDocument"', self.modules['ThisDocument'])

    def test_ribbon_buttons_map_to_packaged_vba_callbacks(self):
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        tab = self.ribbon.find('.//r:tab', ns)
        self.assertIsNotNone(tab)
        self.assertEqual(tab.attrib['id'], 'EqnTideTab')
        buttons = self.ribbon.findall('.//r:button', ns)
        self.assertEqual(len(buttons), 4)
        for button in buttons:
            callback = button.attrib['onAction']
            self.assertIn(f'Public Sub {callback}(control As IRibbonControl)', self.modules['EqnTideMacros'])
        self.assertEqual(self.ribbon.findall('.//r:toggleButton', ns), [])

    def test_packaged_word_output_policy_uses_dual_mathtype_package(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('BuildBatchItemJson(CStr(i), matches(i).LatexText, "latex", "flat_opc_mathtype", matchFonts(i))', source)
        self.assertIn('CallBridgeEx(cleanLatex, "latex", "flat_opc_mathtype", False, errKind, lastHttpErr, EquationFontSize(sel.Range), actionId, "toggle_tex")', source)
        self.assertNotIn('"latex", "flat_opc_omml"', source)
        self.assertIn('""target_mode"":""mathtype""', source)
        self.assertIn('BuildBatchItemJson(CStr(i), CompactFlatOpc(shapeXml), "flat_opc_mathtype", "latex"', source)
        self.assertIn('BuildBatchItemJson(CStr(i), CompactFlatOpc(mathRange.WordOpenXML), "flat_opc_omml", "latex"', source)
        self.assertIn('"/analyze/latex"', source)
        self.assertIn('"/convert/snippets"', source)
        self.assertIn('"/convert/flat-opc-batch"', source)
        self.assertIn('"/diagnostics/client-error"', source)
        self.assertNotIn('VBScript.RegExp', source)

    def test_upgrade_macro_and_route_are_removed(self):
        source = self.modules['EqnTideMacros']
        self.assertNotIn('UpgradeMathTypeMacro', source)
        self.assertNotIn('RibbonUpgradeMathType', source)
        self.assertNotIn('/convert/document', source)
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        button_ids = {b.attrib['id'] for b in self.ribbon.findall('.//r:button', ns)}
        self.assertEqual(button_ids, {'btnInsertEquation', 'btnEditEquation', 'btnToggleLatex', 'btnBatchConverter'})
        with zipfile.ZipFile(ROOT / 'word-template/EqnTide.dotm') as package:
            vba_data = package.read('word/vbaData.xml').decode('utf-8')
        self.assertNotIn('UPGRADEMATHTYPEMACRO', vba_data)

    def test_toggle_latex_declares_word_constants_for_option_explicit(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('Option Explicit', source)
        self.assertIn('Private Const wdInlineShapeEmbeddedOLEObject As Long = 1', source)
        self.assertIn('Private Const wdCollapseEnd As Long = 0', source)
        self.assertIn('Private Function ResolveMatchRange(', source)
        self.assertIn('Private Function IsEquationShape(', source)
        self.assertIn('Private Function CompactFlatOpc(', source)
        toggle = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        omath_flush = source.split('Private Sub FlushWordOMathBatch(', 1)[1].split('End Sub', 1)[0]
        replace_omath = source.split('Private Sub ReplaceWordOMathWithLatex(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('FlushWordOMathBatch', toggle)
        self.assertIn('ReplaceWordOMathWithLatex', toggle)
        self.assertIn('ReplaceWordOMathWithLatex', omath_flush)
        self.assertIn('TrimTrailingRangeBreaks mathRange', replace_omath)
        self.assertIn('mathRange.Delete', replace_omath)
        self.assertIn('On Error Resume Next', replace_omath)
        self.assertIn('om.Remove', replace_omath)
        self.assertIn('mathRange.SetRange omStart, omStart', replace_omath)
        self.assertIn('mathRange.Text = "$" & latexStr & "$"', replace_omath)
        self.assertLess(toggle.index('Set shapesCol = scope.InlineShapes'), toggle.index('Set omathsCol = scope.OMaths'))
        self.assertIn('origStoryLen = scope.StoryLength', toggle)
        self.assertIn('scope.SetRange origStart, newEnd', toggle)
        self.assertNotIn('stepCount = 0', toggle)
        self.assertIn('ResolveMatchRange(', toggle)
        self.assertIn('IsEquationShape(shape, shapeXml)', toggle)
        self.assertIn('For Each shape In shapesCol', toggle)
        self.assertIn('For Each om In omathsCol', toggle)
        self.assertNotIn('shapesCol(i)', toggle)
        self.assertNotIn('omathsCol(i)', toggle)
        self.assertEqual(toggle.count('shapeRange.WordOpenXML'), 1)
        self.assertIn('Application.Options.Pagination = False', toggle)
        self.assertIn('Application.UndoRecord.StartCustomRecord', toggle)
        self.assertIn('Private Const MAX_SNIPPET_CHUNK_ITEMS As Long = 64', source)
        self.assertIn('Private Const MAX_SNIPPET_CHUNK_BYTES As Long = 4194304', source)
        self.assertIn('Private Type FlatOpcBatchItem', source)
        self.assertIn('Private Function CallConvertFlatOpcBatch(', source)
        self.assertIn('Private Function ParseFlatOpcBatchResponse(', source)
        self.assertIn('CallConvertFlatOpcBatch(', toggle)
        self.assertIn('"omaths"', toggle)
        self.assertIn('"inline_shapes"', toggle)
        self.assertIn('omBatchRange.OMaths.Count = omSpanCount', toggle)
        self.assertIn('shpBatchRange.InlineShapes.Count = shpSpanCount', toggle)
        self.assertIn('MAX_FLAT_OPC_BATCH_BYTES', toggle)
        self.assertIn('QuickClassifyShape(allShapes(', toggle)

    def test_json_helpers_avoid_quadratic_char_concatenation(self):
        source = self.modules['EqnTideMacros']
        escape_fn = source.split('Private Function JsonEscape(', 1)[1].split('End Function', 1)[0]
        parse_str_fn = source.split('Private Function JsonParseString(', 1)[1].split('End Function', 1)[0]
        self.assertIn('Replace$(', escape_fn)
        self.assertNotIn('out = out & ch', escape_fn)
        self.assertIn('Join(chunks, "")', parse_str_fn)
        self.assertNotIn('value = value & ch', parse_str_fn)

    def test_json_parsers_are_byref_single_pass_and_skip_analyze_without_delimiters(self):
        source = self.modules['EqnTideMacros']
        self.assertNotIn('ByVal json As String', source)
        self.assertNotIn('ByVal payload As String', source)
        self.assertIn('ByRef payload As String', source)
        self.assertIn('Private Function JsonEscapeXml(ByRef s As String)', source)
        self.assertIn('Private Function JsonEscape(ByRef s As String)', source)
        self.assertIn('Private Function CompactFlatOpc(ByRef xml As String)', source)
        self.assertIn('Private Function HasDelimitedLatexCue(ByRef text As String) As Boolean', source)
        for name in ('ParseAnalyzeLatexResponse', 'ParseBatchConvertResponse', 'ParseFlatOpcBatchResponse'):
            parser = source.split(f'Private Function {name}(', 1)[1].split('End Function', 1)[0]
            self.assertNotIn('JsonSkipValue', parser)
            self.assertIn('JsonNextObjectElement', parser)
        toggle = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        guard = toggle.index('If HasDelimitedLatexCue(txt) Then')
        self.assertLess(guard, toggle.index('CallAnalyzeLatex(txt, analyzeMode'))
        self.assertEqual(toggle.count('subRng.SetRange matchStarts('), 0)
        cue_fn = source.split('Private Function HasDelimitedLatexCue(', 1)[1].split('End Function', 1)[0]
        self.assertIn('InStr(pos + 1, text, "$", vbBinaryCompare)', cue_fn)
        self.assertIn('"\\["', cue_fn)
        self.assertIn('"\\("', cue_fn)

    def test_all_flat_opc_insertions_use_inline_break_cleanup(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('Private Sub InsertFlatOpcInline(', source)
        self.assertEqual(source.count('.InsertXML'), 1)
        self.assertIn('target.InsertXML flatOpc', source)
        self.assertIn('atCaret = (scope.Start = scope.End)', source)
        self.assertIn('InsertFlatOpcInline subRng, results(idx).ResultText, moveCursorAfter', source)
        self.assertIn('InsertFlatOpcInline sel.Range.Duplicate, opc, True', source)
        self.assertIn('InsertFlatOpcInline target, flatOpc, True', source)
        self.assertIn('If actualSuffix = suffix Then', source)
        self.assertIn('tail.SetRange insertedEnd - 1, insertedEnd', source)
        self.assertIn('tail.Delete', source)


if __name__ == '__main__':
    unittest.main()
