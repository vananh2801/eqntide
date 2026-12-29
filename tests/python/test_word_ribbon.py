"""Validate packaged VBA event classes with the dependencies in addins/shared/test-requirements.txt.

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
        with zipfile.ZipFile(ROOT / 'addins/word/EqnTide.dotm') as package:
            cls.ribbon = ET.fromstring(package.read('customUI/customUI14.xml'))
            binary = package.read('word/vbaProject.bin')
        with olefile.OleFileIO(BytesIO(binary)) as ole:
            cls.project = ole.openstream('PROJECT').read()
            cls.directory = decompress_stream(ole.openstream('VBA/dir').read())
            cls.modules = {
                name: decompress_stream(ole.openstream('VBA/' + name).read()).decode('cp1252')
                for name in ('EqnTideMacros', 'ThisDocument', 'EqnTideEvents')
            }

    def test_ribbon_localization_uses_only_dynamic_control_attributes(self):
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        tab = self.ribbon.find('.//r:tab', ns)
        self.assertEqual(tab.attrib['label'], 'EqnTide')
        self.assertNotIn('getLabel', tab.attrib)
        groups = self.ribbon.findall('.//r:group', ns)
        self.assertEqual([group.attrib['id'] for group in groups],
                         ['EqnTideEqGroup', 'EqnTideTikzGroup', 'EqnTideToolsGroup'])
        for control in groups + self.ribbon.findall('.//r:button', ns):
            attributes = ('label',) if control in groups else ('label', 'screentip', 'supertip')
            for attribute in attributes:
                callback = 'RibbonGet' + attribute.capitalize()
                self.assertEqual(control.attrib.get('get' + attribute.capitalize()), callback)
                self.assertNotIn(attribute, control.attrib)
                body = self.modules['EqnTideMacros'].split(
                    f'Public Sub {callback}(control As IRibbonControl, ByRef returnedVal)', 1)[1].split('End Sub', 1)[0]
                self.assertIn('returnedVal = LookupAddinText(ActiveRibbonLanguage(), "ribbon." & control.ID & ".' + attribute + '")', body)

    def test_ribbon_language_refresh_and_initialization(self):
        source = self.modules['EqnTideMacros']
        load = source.split('Public Sub RibbonOnLoad(', 1)[1].split('End Sub', 1)[0]
        for fragment in ('Set m_Ribbon = ribbon', 'm_RibbonLang = ReadUiLanguage()',
                         'EnsureAppEvents', 'RefreshInsertShortcut'):
            self.assertIn(fragment, load)
        self.assertNotIn('RefreshRibbonLanguage', source)
        self.assertNotIn('m_Ribbon.Invalidate', source)
        active = source.split('Private Function ActiveRibbonLanguage()', 1)[1].split('End Function', 1)[0]
        self.assertIn('If Len(m_RibbonLang) = 0 Then m_RibbonLang = ReadUiLanguage()', active)
        self.assertIn('ActiveRibbonLanguage = m_RibbonLang', active)
        event = self.modules['EqnTideEvents'].split('Private Sub App_WindowActivate(', 1)[1].split('End Sub', 1)[0]
        self.assertNotIn('RefreshRibbonLanguage', event)
        self.assertIn('EqnTideMacros.RefreshInsertShortcut', event)

    def test_ui_language_reads_disk_fresh_and_defaults_to_english(self):
        source = self.modules['EqnTideMacros']
        reader = source.split('Private Function ReadUiLanguage() As String', 1)[1].split('End Function', 1)[0]
        for fragment in ('CreateObject("WScript.Shell")', 'CreateObject("Scripting.FileSystemObject")',
                         'ExpandEnvironmentStrings("%LOCALAPPDATA%")',
                         r'\eqntide\EqnTide\data\ui.language',
                         'On Error GoTo LanguageError', 'fso.FileExists(languagePath)',
                         'fso.OpenTextFile(languagePath, 1, False)', 'ts.ReadAll', 'ts.Close',
                         'LCase$(Trim$(Replace(Replace(', 'vbCr, ""', 'vbLf, ""',
                         'Case "en", "vi", "ru": ReadUiLanguage = lang'):
            self.assertIn(fragment, reader)
        self.assertEqual(reader.count('ReadUiLanguage = "en"'), 2)
        self.assertNotIn('m_RibbonLang', reader)
        self.assertNotIn('Exit Function', reader.split('ts.ReadAll', 1)[0])

    def test_unicode_dialog_has_windows_declarations_and_portable_fallback(self):
        source = self.modules['EqnTideMacros']
        declarations = source.split('#If Win32 Or Win64 Then', 1)[1].split('Private Const wdCollapseEnd', 1)[0]
        self.assertIn('#If VBA7 Then', declarations)
        modern, legacy = declarations.split('#Else', 1)
        for name, arguments, return_type in (
            ('MessageBoxW', '(ByVal hWnd As LongPtr, ByVal lpText As LongPtr, ByVal lpCaption As LongPtr, ByVal uType As Long)', 'Long'),
            ('GetActiveWindow', '()', 'LongPtr'),
        ):
            self.assertIn(f'Private Declare PtrSafe Function {name} Lib "user32" {arguments} As {return_type}', modern)
            self.assertIn(f'Private Declare Function {name} Lib "user32" {arguments} As {return_type}'.replace('LongPtr', 'Long'), legacy)
        helper = source.split('Private Sub ShowUnicodeMsgBox(', 1)[1].split('End Sub', 1)[0]
        for fragment in ('#If Win32 Or Win64 Then', 'On Error GoTo FallbackMsgBox',
                         'MessageBoxW GetActiveWindow(), StrPtr(text), StrPtr(caption), style',
                         'Exit Sub', 'FallbackMsgBox:', 'MsgBox text, style, caption'):
            self.assertIn(fragment, helper)
        self.assertLess(helper.index('#End If'), helper.index('FallbackMsgBox:'))
        notify = source.split('Private Sub NotifyEqnTide(', 1)[1].split('End Sub', 1)[0]
        online, fallback = notify.split('\nFallback:', 1)
        self.assertNotIn('LookupAddinText', online)
        for variable, key, english in (('foundLabel', 'found', 'Found'),
                                       ('convertedLabel', 'converted', 'Converted'),
                                       ('skippedLabel', 'skipped', 'Skipped / Errors')):
            self.assertIn(f'{variable} = LookupAddinText(lang, "dialog.{key}")', fallback)
            self.assertIn(f'If Len({variable}) = 0 Then {variable} = "{english}"', fallback)

    def test_status_progress_uses_localized_templates_and_english_fallbacks(self):
        source = self.modules['EqnTideMacros']
        progress = source.split('Private Sub UpdateProgressStatus(', 1)[1].split('End Sub', 1)[0]
        for key in ('converting', 'scanning'):
            self.assertIn(f'LookupAddinText(ActiveRibbonLanguage(), "status.{key}")', progress)
        self.assertEqual(progress.count('Replace(statusText, "{done}", CStr(doneCount))'), 2)
        self.assertIn('Replace(statusText, "{total}", CStr(totalCount))', progress)
        self.assertIn('If Len(statusText) = 0 Then statusText = "EqnTide: Converting equations ("', progress)
        self.assertIn('If Len(statusText) = 0 Then statusText = "EqnTide: Scanning equations ("', progress)
        self.assertEqual(progress.count('Application.StatusBar = statusText'), 2)

    def test_generated_locale_section_and_vba_are_strict_ascii(self):
        source = (ROOT / 'addins/word/EqnTide.bas').read_bytes().decode('ascii')
        self.modules['EqnTideMacros'].encode('ascii')
        begin = "' BEGIN GENERATED ADDIN I18N"
        end = "' END GENERATED ADDIN I18N"
        self.assertEqual(source.count(begin), 1)
        self.assertEqual(source.count(end), 1)
        self.assertTrue(source.rstrip().endswith(end))
        generated = source.split(begin, 1)[1].split(end, 1)[0]
        self.assertIn('Private Function LookupAddinText(ByVal lang As String, ByVal key As String) As String', generated)
        for key in ('ribbon.EqnTideEqGroup.label', 'ribbon.EqnTideToolsGroup.label',
                    'dialog.found', 'dialog.converted', 'dialog.skipped',
                    'status.converting', 'status.scanning'):
            self.assertIn('"' + key + '"', generated)
        for identifier in ('btnInsertEquation', 'btnEditEquation', 'btnToggleLatex', 'btnBatchConverter'):
            for attribute in ('label', 'screentip', 'supertip'):
                self.assertIn(f'"ribbon.{identifier}.{attribute}"', generated)

    def test_only_fixed_ctrl_alt_q_is_registered(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('Const INSERT_KEY As Long = 512 Or 1024 Or 81', source)
        self.assertEqual(source.count('KeyBindings.Add'), 1)
        self.assertIn('KeyBindings.Add(wdKeyCategoryMacro, target, INSERT_KEY)', source)
        for obsolete in ('office-insert.json', 'office-status', 'ReadShortcutRequest', 'InsertKeyCode'):
            self.assertNotIn(obsolete, source)
        self.assertIsNone(self.ribbon.find(".//*[@id='btnInsertEquation']").get('keytip'))

    def test_word_shortcut_respects_ownership_and_template_scope(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('EqnTideMacros.RefreshInsertShortcut', self.modules['EqnTideEvents'])
        register = source.split('Public Sub RefreshInsertShortcut()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('Application.CustomizationContext = previous', register)
        self.assertLess(register.index('item.Name, "MathType", vbTextCompare) > 0 Then target = MATHTYPE_COMMAND'), register.index('Application.KeyBindings.Add'))
        self.assertLess(register.index('binding.KeyCategory = -1'), register.index('Application.KeyBindings.Add'))
        self.assertIn('EqnTide.EqnTideMacros.InsertEquationMacro', source)
        self.assertIn('MathTypeCommands.UILib.MTCommand_InsertInlineEqn', source)
        self.assertIn('If blocked Or m_BoundCommand <> target Then ReleaseInsertKey owner', register)
        self.assertIn('StrComp(binding.Command, m_BoundCommand', source)
        self.assertIn('binding.KeyCode = INSERT_KEY And IsOwnInsertKey(binding, owner)', source)
        self.assertIn('binding.Context Is owner', source)
        self.assertIn('Set scope = Application.ActiveDocument', source)
        self.assertIn('Set scope = Application.Templates.Item(idx)', source)
        self.assertLess(register.index('HasCompetingShortcut('), register.index('Application.KeyBindings.Add'))
        self.assertNotIn('KeyBindings.ClearAll', source)
        self.assertNotIn('NormalTemplate.Save', source)

    def test_pending_results_validate_captured_native_sources(self):
        source = self.modules['EqnTideMacros']
        editor = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(editor.index('Set editorSource = CaptureWordSource(target)'), editor.index('"/session/open"'))
        self.assertLess(editor.index('Set target = ValidateWordSource(editorSource)'), editor.index('InsertFlatOpcInline target, flatOpc'))
        self.assertIn('target.InStory(source("Story"))', source)
        self.assertIn('Set shapeRange = ValidateWordSource(shpSources(shpChunkIdx))', source)
        self.assertIn('Set subRng = ValidateWordSource(omSources(omChunkIdx))', source)
        self.assertNotIn('omChunkRanges', source)
        self.assertNotIn('omChunkStarts', source)

    def test_batch_ids_and_recovery_export_are_packaged(self):
        source = self.modules['EqnTideMacros']
        request = source.split('Private Function CallBridgeSnippets(', 1)[1].split('End Function', 1)[0]
        self.assertIn('OrderBatchResults(sendItems, chunkCount, results, resultCount)', request)
        ordering = source.split('Private Function OrderBatchResults(', 1)[1].split('End Function', 1)[0]
        self.assertIn('If resultCount <> count Then Exit Function', ordering)
        self.assertIn('Not expected.Exists(identifier) Or seen.Exists(identifier)', ordering)
        self.assertIn('CreateObject("ADODB.Stream")', source)
        self.assertIn('stream.Charset = "utf-8"', source)
        self.assertIn('stream.SaveToFile recoveryPath, 1', source)

    def test_native_actions_guard_reentry_and_release_owned_state(self):
        source = self.modules['EqnTideMacros']
        for signature in ('Public Sub ToggleLatexMacro()', 'Private Sub EditInNativeDesktop(ByVal editExisting As Boolean)'):
            body = source.split(signature, 1)[1].split('End Sub', 1)[0]
            self.assertIn('If Not BeginNativeAction() Then Exit Sub', body)
            self.assertIn('EndNativeAction', body)
        guard = source.split('Private Function BeginNativeAction()', 1)[1].split('End Function', 1)[0]
        self.assertLess(guard.index('If m_ActionBusy Then'), guard.index('m_ActionBusy = True'))
        self.assertIn('ValidateNativeActionOwner', source)
        self.assertIn('NATIVE_SOURCE_CONFLICT', source)

    def test_vba_project_modules_and_names_avoid_vbe_collision(self):
        self.assertIn(b'Name="EqnTide"\r\n', self.project)
        self.assertIn(b'Document=ThisDocument/&H00000000\r\n', self.project)
        self.assertIn(b'Module=EqnTideMacros\r\n', self.project)
        self.assertIn(b'Class=EqnTideEvents\r\n', self.project)
        # MODULETYPE 0x0022 is required for ThisDocument and EqnTideEvents, 0x0021 for standard EqnTideMacros.
        macros_idx = self.directory.index(b'EqnTideMacros')
        events_idx = self.directory.index(b'EqnTideEvents')
        doc_record = self.directory[self.directory.index(b'ThisDocument'):macros_idx]
        macros_record = self.directory[macros_idx:events_idx]
        events_record = self.directory[events_idx:]
        self.assertIn(b'\x22\x00\x00\x00\x00\x00', doc_record)
        self.assertIn(b'\x21\x00\x00\x00\x00\x00', macros_record)
        self.assertIn(b'\x22\x00\x00\x00\x00\x00', events_record)

    def test_packaged_sources_match_repository_sources_without_duplication(self):
        source = (ROOT / 'addins/word/EqnTide.bas').read_text()
        self.assertEqual(self.modules['EqnTideMacros'].replace('\r\n', '\n'), source)
        self.assertEqual(self.modules['EqnTideMacros'].count('Attribute VB_Name ='), 1)
        events_source = (ROOT / 'addins/word/EqnTideEvents.cls').read_text()
        self.assertEqual(self.modules['EqnTideEvents'].replace('\r\n', '\n'), events_source)
        self.assertIn('Attribute VB_Base = "0{FCFB3D2A-A0FA-1068-A738-08002B3371B5}"', self.modules['EqnTideEvents'])
        self.assertIn('Attribute App.VB_VarHelpID = -1', self.modules['EqnTideEvents'])
        self.assertIn('Public WithEvents App As Application', self.modules['EqnTideEvents'])
        self.assertIn('App_WindowBeforeDoubleClick', self.modules['EqnTideEvents'])
        self.assertIn('Attribute VB_Name = "ThisDocument"', self.modules['ThisDocument'])

    def test_ribbon_buttons_map_to_packaged_vba_callbacks(self):
        self.assertEqual(self.ribbon.attrib.get('onLoad'), 'RibbonOnLoad')
        self.assertIn('Public Sub RibbonOnLoad(ribbon As IRibbonUI)', self.modules['EqnTideMacros'])
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        tab = self.ribbon.find('.//r:tab', ns)
        self.assertIsNotNone(tab)
        self.assertEqual(tab.attrib['id'], 'EqnTideTab')
        buttons = self.ribbon.findall('.//r:button', ns)
        self.assertEqual(len(buttons), 7)
        for button in buttons:
            callback = button.attrib['onAction']
            self.assertIn(f'Public Sub {callback}(control As IRibbonControl)', self.modules['EqnTideMacros'])
        self.assertEqual(self.ribbon.findall('.//r:toggleButton', ns), [])

    def test_tikz_ribbon_has_distinct_icons_and_generated_text(self):
        source = self.modules['EqnTideMacros']
        group = self.ribbon.find(".//*[@id='EqnTideTikzGroup']")
        self.assertEqual(
            [(button.get('id'), button.get('onAction'), button.get('size'), button.get('image'))
             for button in group],
            [('btnInsertTikz', 'RibbonInsertTikz', 'large', 'iconInsertTikz'),
             ('btnEditTikz', 'RibbonEditTikz', 'large', 'iconEditTikz'),
             ('btnToggleTikz', 'RibbonToggleTikz', 'large', 'iconToggleTikz')],
        )
        generated = source.split("' BEGIN GENERATED ADDIN I18N", 1)[1]
        self.assertIn('"ribbon.EqnTideTikzGroup.label"', generated)
        for control in ('btnInsertTikz', 'btnEditTikz', 'btnToggleTikz'):
            for attribute in ('label', 'screentip', 'supertip'):
                self.assertIn(f'"ribbon.{control}.{attribute}"', generated)

    def test_tikz_edit_prefers_png_metadata_and_inserts_at_bridge_dimensions(self):
        source = self.modules['EqnTideMacros']
        handler = source.split('Public Sub HandleWindowBeforeDoubleClick(', 1)[1].split('End Sub', 1)[0]
        self.assertRegex(handler, r'And Left\$\(altText, 12\) = "EqnTideTikZ:" Then\s+Cancel = True\s+'
                                  r'Application.OnTime When:=Now, Name:="EqnTideMacros.EditTikzMacro"')
        callback = source.split('Public Sub RibbonEditTikz(', 1)[1].split('End Sub', 1)[0]
        self.assertRegex(callback, r'EnsureAppEvents\s+EditTikzMacro')
        macro = source.split('Public Sub EditTikzMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If Not BeginNativeAction() Then Exit Sub', macro)
        self.assertIn('If scope.InlineShapes.Count <= 1 Then Set picture = FindSelectedWordTikz(sel, scope)', macro)
        self.assertIn('NotifyEqnTide "edit_select_single_tikz", "info"', macro)
        self.assertIn('RunWordTikzEditor picture.Range.Duplicate, picture', macro)
        editor = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(editor.index('FindSelectedWordTikz'), editor.index('QuickClassifyShape'))
        self.assertIn('RunWordTikzEditor tikzPicture.Range.Duplicate, tikzPicture', editor)
        read_input = source.split('Private Sub ReadWordTikzInput(', 1)[1].split('End Sub', 1)[0]
        for fragment in ('picture.AlternativeText', 'CompactFlatOpc(picture.Range.WordOpenXML)',
                         'inputFormat = "flat_opc"', 'inputFormat = "tikz_tag"'):
            self.assertIn(fragment, read_input)
        session = source.split('Private Sub RunWordTikzEditor(', 1)[1].split('End Sub', 1)[0].replace('\r\n', '\n')
        self.assertIn('inputFormat = "tikz"', session)
        self.assertIn('If Len(ExtractTikzCode(inputData, inputFormat)) = 0 Then', session)
        before_open, after_open = session.split('sessionId = OpenTikzSession', 1)
        insert_selection, edit_picture = before_open.split('\n    Else\n', 1)
        self.assertIn('If picture Is Nothing Then', insert_selection)
        self.assertIn('CaptureWordSource(target)', insert_selection)
        self.assertIn('target.Sections(1).PageSetup', insert_selection)
        self.assertIn('(.PageWidth - .LeftMargin - .RightMargin) / 3', insert_selection)
        self.assertIn('widthPt = picture.Width', edit_picture)
        self.assertIn('actionId, widthPt, fallbackTag', after_open)
        self.assertIn('OpenTikzSession(operation, fallbackTag, "tikz_tag", actionId, widthPt)', source)
        self.assertIn('ValidateWordTikzPicture(picture, target, fallbackTag)', edit_picture)
        stage_picture, replace_selection = after_open.split('\n        Else\n', 1)
        self.assertRegex(stage_picture, r'If WaitForTikzResult\(sessionId, diagram\) Then\s+If floating Then\s+'
                                        r'ReplaceFloatingTikz picture, target, fallbackTag, diagram\s+'
                                        r'ElseIf Not picture Is Nothing Then\s+'
                                        r'Set target = ValidateWordTikzPicture\(picture, target, fallbackTag\)\s+'
                                        r'target.End = target.Start\s+InsertWordTikzPicture target, diagram, True, picture')
        self.assertIn('ValidateWordSource(editorSource)', replace_selection)
        for branch in (edit_picture, stage_picture):
            self.assertNotRegex(branch, r'CaptureWordSource|ValidateWordSource')
        self.assertLess(replace_selection.index('InsertWordTikzPicture'), replace_selection.index('AcknowledgeBridgeSession'))
        picture = source.split('Private Sub InsertWordTikzPicture(', 1)[1].split('End Sub', 1)[0]
        for fragment in ('insertAt.End = insertAt.Start',
                         'InlineShapes.AddPicture(diagram.PngPath, False, True, insertAt)',
                         'picture.Width = diagram.WidthPt', 'picture.Height = diagram.HeightPt',
                         'picture.AlternativeText = tikzTag', 'picture.Range.Font.Position = 0',
                         'ElseIf snapshot.Finish > snapshot.Start Then', 'originalText.Text = ""'):
            self.assertIn(fragment, picture)
        self.assertNotRegex(picture, r'\.Position\s*=\s*-')
        for dimension in ('Width', 'Height'):
            self.assertIn(f'Abs(picture.{dimension} - diagram.{dimension}Pt) > 1#', picture)
        self.assertLess(picture.index('Word could not verify'), picture.index('sourcePicture.Delete'))
        self.assertLess(picture.index('Word could not verify'), picture.index('originalText.Text = ""'))
        with zipfile.ZipFile(ROOT / 'addins/word/EqnTide.dotm', 'r') as dotm:
            vba_data = dotm.read('word/vbaData.xml').decode('utf-8')
        for macro_name in ('InsertTikzMacro', 'EditTikzMacro', 'ToggleTikzMacro'):
            self.assertIn(f'EqnTide.EqnTideMacros.{macro_name}', vba_data)

    def test_floating_tikz_commands_do_not_consume_anchor_text(self):
        source = self.modules['EqnTideMacros']
        for handler in ('HandleWindowBeforeDoubleClick', 'EditInNativeDesktop', 'EditTikzMacro'):
            body = source.split(f'Sub {handler}(', 1)[1].split('End Sub', 1)[0]
            self.assertIn('wdSelectionShape', body)
            self.assertLess(body.index('wdSelectionShape'), body.index('InlineShapes'))
        insert = source.split('Sub InsertTikzMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If Selection.Type = wdSelectionShape Then target.End = target.Start', insert)
        toggle = source.split('Sub ToggleTikzMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertLess(toggle.index('ToggleFloatingSelection'), toggle.index('scope.InlineShapes'))
        floating = source.split('Function ToggleFloatingTikz(', 1)[1].split('End Function', 1)[0]
        self.assertIn('ExtractTikzCode(original, "tikz_tag")', floating)
        self.assertLess(floating.index('matches.Count <> 1'), floating.index('CompileTikz('))
        self.assertLess(floating.index('matches(1)("Raw") <> code'), floating.index('CompileTikz('))

    def test_floating_tikz_stages_and_checks_placement_before_deleting(self):
        source = self.modules['EqnTideMacros']
        replace = source.split('Sub ReplaceFloatingTikz(', 1)[1].split('End Sub', 1)[0]
        for guard in ('ValidateNativeActionOwner', 'item.Anchor.InStory(anchor)',
                      'TikzBoxCode(item) <> original', 'item.AlternativeText <> original',
                      'insertAt.End = insertAt.Start'):
            self.assertLess(replace.index(guard), replace.index('AddTextbox('))
        for check in ('TikzBoxCode(staged) <> diagram.Code', 'staged.ConvertToShape()',
                      'staged.AlternativeText <> diagram.Tag', 'CopyTikzLayout item, staged'):
            self.assertLess(replace.index(check), replace.index('item.Delete'))
        self.assertIn('staged.Delete', replace.split('Failed:', 1)[1])
        self.assertIn('If boxWidth < TIKZ_MIN_CODE_WIDTH_PT Then', replace)
        layout = source.split('Sub CopyTikzLayout(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(layout.index('staged.Rotation ='), layout.index('staged.Left ='))
        self.assertIn('staged.Anchor.Start + 1 <> source.Anchor.Start', layout)
        for prop in ('RelativeHorizontalPosition', 'RelativeVerticalPosition', 'Left', 'Top',
                     'WrapFormat.Type', 'WrapFormat.Side', 'LockAnchor'):
            self.assertIn(f'= source.{prop}', layout)

    def test_word_signature_ignores_transient_drawingml_attributes(self):
        source = self.modules['EqnTideMacros']
        canonical = source.split('Private Sub AppendCanonicalWordNode(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('name = LCase$(xmlAttribute.baseName)', canonical)
        for name in ('anchorid', 'editid', 'creationid'):
            self.assertIn(f'name <> "{name}"', canonical)

    def test_tikz_toggle_isolated_from_equation_conversion(self):
        source = self.modules['EqnTideMacros']
        classify = source.split('Private Function QuickClassifyShape(', 1)[1].split('End Function', 1)[0]
        self.assertRegex(classify, r'If IsTikzTag\(altText\) Then\s+QuickClassifyShape = -1\s+Exit Function')
        toggle = source.split('Public Sub ToggleTikzMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If IsWordTikzPicture(picture) Then pictures.Add picture', toggle)
        self.assertNotIn('ToggleLatexMacro', toggle)
        extract = source.split('Private Function ToggleWordTikzPicture(', 1)[1].split('End Function', 1)[0]
        self.assertIn('ExtractTikzCode(data, inputFormat)', extract)
        self.assertIn('ExtractTikzCode(fallbackTag, "tikz_tag")', extract)
        self.assertRegex(extract, r'ValidateWordTikzPicture\(picture, target, fallbackTag\)\s+'
                                  r'ReplaceWordTikzPictureWithText target, picture, code')
        self.assertNotRegex(extract, r'CaptureWordSource|ValidateWordSource')
        replace = source.split('Private Sub ReplaceWordTikzPictureWithText(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('normalized = Replace$(Replace$(code, vbCrLf, vbCr), vbLf, vbCr)', replace)
        self.assertIn('target.End = target.Start', replace)
        self.assertLess(replace.index('target.Text = normalized'), replace.index('If inserted.Text <> normalized'))
        self.assertLess(replace.index('If inserted.Text <> normalized'), replace.index('picture.Delete'))
        scan = source.split('Private Sub ToggleWordTikzText(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('AnalyzeTikz text, caretUtf16, matches, enclosing', scan)
        self.assertIn('target.InlineShapes.Count = 0 And target.OMaths.Count = 0', scan)
        self.assertIn('For idx = last To first Step -1', scan)
        self.assertRegex(scan, r'If CompileTikz\([^\n]+\) Then[\s\S]+?InsertWordTikzPicture[\s\S]+?End If')
        self.assertIn('statusCode = 422', source)

    def test_packaged_word_output_policy_uses_dual_mathtype_package(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('BuildBatchItemJson(CStr(i), matches(i).LatexText, "latex", "flat_opc_mathtype", matchFonts(i))', source)
        self.assertIn('CallBridgeEx(cleanLatex, "latex", "flat_opc_mathtype", False, errKind, lastHttpErr, EquationFontSize(initialRange), actionId, "toggle_tex")', source)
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
        self.assertEqual(button_ids, {'btnInsertEquation', 'btnEditEquation', 'btnToggleLatex',
                                      'btnInsertTikz', 'btnEditTikz', 'btnToggleTikz', 'btnBatchConverter'})
        with zipfile.ZipFile(ROOT / 'addins/word/EqnTide.dotm') as package:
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
        self.assertIn('TryReplaceWordOMath', toggle)
        self.assertIn('TryReplaceWordOMath', omath_flush)
        self.assertIn('TrimTrailingRangeBreaks mathRange', replace_omath)
        self.assertIn('IsWordDisplayOMath(om)', replace_omath)
        self.assertIn('"$$" & latexStr & "$$"', replace_omath)
        self.assertIn('ReplaceWordRangeWithLatex mathRange, wrappedLatex, om, moveCursorAfter', replace_omath)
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
        self.assertLess(toggle.index('Set initialRange = sel.Range.Duplicate'), toggle.index('Application.Options.Pagination = False'))
        self.assertLess(toggle.index('selType = sel.Type'), toggle.index('Application.Options.Pagination = False'))
        self.assertIn('If Not atCaret And selType <> wdSelectionInlineShape Then', toggle)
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
        self.assertLess(guard, toggle.index('CallAnalyzeLatex(analyzeTxt, analyzeMode'))
        self.assertEqual(toggle.count('subRng.SetRange matchStarts('), 0)
        cue_fn = source.split('Private Function HasDelimitedLatexCue(', 1)[1].split('End Function', 1)[0]
        self.assertIn('InStr(pos + 1, text, "$", vbBinaryCompare)', cue_fn)
        self.assertIn('"\\["', cue_fn)
        self.assertIn('"\\("', cue_fn)

    def test_all_flat_opc_insertions_use_inline_break_cleanup(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('Private Sub InsertFlatOpcInline(', source)
        self.assertEqual(source.count('.InsertXML'), 2)
        self.assertIn('target.InsertXML flatOpc', source)
        self.assertIn('probe.InsertXML snapshot.SourceXml', source)
        self.assertIn('atCaret = (scope.Start = scope.End)', source)
        self.assertIn('If TryInsertWordPackage(subRng, results(idx).ResultText, moveCursorAfter, lastHttpErr) Then batchConverted', source)
        self.assertIn('InsertFlatOpcInline bareTarget, opc, True', source)
        self.assertIn('InsertFlatOpcInline target, flatOpc, True', source)
        self.assertIn('If actualSuffix = suffix Then', source)
        self.assertIn('tail.SetRange insertedEnd - 1, insertedEnd', source)
        self.assertIn('tail.Delete', source)

    def test_word_recovery_stays_within_the_snapshot_story(self):
        source = self.modules['EqnTideMacros']
        for name, mutation in [('InsertFlatOpcInline', 'target.InsertXML flatOpc'),
                               ('ReplaceWordRangeWithLatex', 'nativeMath.Remove')]:
            body = source.split(f'Private Sub {name}(', 1)[1].split('End Sub', 1)[0]
            self.assertLess(body.index('CaptureWordMutation target, snapshot'), body.index(mutation))
            self.assertIn('FailWordMutation snapshot, Err.Number, Err.Description', body)
        recovery = source.split('Private Function RestoreWordMutation(', 1)[1].split('End Function', 1)[0]
        self.assertIn('Set probe = snapshot.Anchor.Duplicate', recovery)
        self.assertIn('If probe.Text <> snapshot.Prefix Then Exit Function', recovery)
        self.assertIn('If probe.Text <> snapshot.Suffix Then Exit Function', recovery)
        self.assertIn('WordMutationIntact(snapshot)', recovery)
        self.assertNotIn('ActiveDocument.Range', recovery)
        self.assertNotIn('DoEvents', recovery)
        self.assertNotRegex(source, r'\.Undo(?:\s|\()')
        self.assertIn('WORD_RECOVERY_REQUIRED', source)
        self.assertIn('ReleaseWordMutation snapshot', source)

    def test_hardened_vba_word_rollback_and_session_contracts(self):
        source = self.modules['EqnTideMacros']
        toggle_macro = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        edit_macro = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        save_recovery = source.split('Private Function SaveRecoveryPayload(', 1)[1].split('End Function', 1)[0]
        flush_latex = source.split('Private Sub FlushWordLatexBatch(', 1)[1].split('End Sub', 1)[0]
        insert_opc = source.split('Private Sub InsertFlatOpcInline(', 1)[1].split('End Sub', 1)[0]
        restore_word = source.split('Private Function RestoreWordMutation(', 1)[1].split('End Function', 1)[0]
        trim_breaks = source.split('Private Sub TrimTrailingRangeBreaks(', 1)[1].split('End Sub', 1)[0]
        send_post = source.split('Private Function SendBridgePostJson(', 1)[1].split('End Function', 1)[0]

        self.assertIn('PrefixSpan As Long', source)
        self.assertIn('SuffixSpan As Long', source)
        self.assertIn('snapshot.PrefixSpan', restore_word)
        self.assertIn('snapshot.SuffixSpan', restore_word)
        self.assertIn('On Error GoTo -1', toggle_macro)
        self.assertIn('Toggle LaTeX completed with skipped items or errors.', toggle_macro)
        self.assertIn('On Error GoTo -1', edit_macro)
        self.assertIn('Set cancelHttp = CreateObject(', edit_macro)
        self.assertIn('probeHttp.Open "GET", BRIDGE_ROOT & "/session/" & sessionId, False', edit_macro)
        self.assertIn('On Error GoTo -1', save_recovery)
        self.assertIn('If stream.State <> 0 Then stream.Close', save_recovery)
        self.assertIn('original.Text <> chunkRawTexts(sourceIndex)', flush_latex)
        self.assertIn('WordEquationCoreSignature(', insert_opc)
        self.assertIn('vbCr & Chr$(7)', trim_breaks)
        self.assertIn('tail.OMaths.Count', trim_breaks)
        is_display = source.split('Private Function IsWordDisplayOMath(', 1)[1].split('End Function', 1)[0]
        self.assertNotIn('ElseIf Not om.ParentOMathPara Is Nothing', is_display)
        self.assertIn('Set parentPara = om.ParentOMathPara', is_display)
        self.assertIn('m_CachedBridgeToken = ""', send_post)
        self.assertIn('Private Const wdSelectionInlineShape As Long = 7', source)
        self.assertIn('FindWordClickedInlineShape(sel, scope)', toggle_macro)
        self.assertIn('FindWordClickedInlineShape(editSel, editRange)', edit_macro)
        self.assertIn('Multiple equations are selected. Select a single MathType or Office equation to edit.', edit_macro)
        self.assertIn('Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX.', edit_macro)
        self.assertNotIn('StripDelimiters', source)
        self.assertNotIn('inputFormat = "latex"', edit_macro)
        self.assertIn('Private Const wdOMathDisplay As Long = 0', source)
        self.assertIn('WaitForWordBridgeReady(25)', send_post)
        self.assertIn('eqntide://open', send_post)
        replace_range = source.split('Private Sub ReplaceWordRangeWithLatex(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('verify.Font.Italic = False', replace_range)
        self.assertIn('verify.Collapse wdCollapseEnd', replace_range)
        self.assertIn('Open a document before editing equations.', source)
        self.assertIn('Failed to edit equation.', edit_macro)
        self.assertIn('Failed to insert equation.', edit_macro)
        ns = {'r': 'http://schemas.microsoft.com/office/2009/07/customui'}
        toggle_btn = self.ribbon.find('.//r:button[@id="btnToggleLatex"]', ns)
        self.assertEqual(toggle_btn.attrib.get('getScreentip'), 'RibbonGetScreentip')

    def test_notifications_use_short_authenticated_requests_and_local_fallback(self):
        source = self.modules['EqnTideMacros']
        helper_start = source.index('Private Sub NotifyEqnTide(')
        helper_end = source.index('End Sub', helper_start) + len('End Sub')
        helper = source[helper_start:helper_end]
        self.assertEqual(source.count('    MsgBox '), 1)
        self.assertNotIn('    MsgBox ', helper)
        self.assertIn('ShowUnicodeMsgBox fallbackText, fallbackStyle, "EqnTide"', helper)
        for fragment in (
            'If allowBridge Then', 'token = ReadBridgeToken()', 'If Len(token) > 0 Then',
            'CreateObject("MSXML2.ServerXMLHTTP.6.0")', 'http.setTimeouts 250, 250, 400, 600',
            'http.Open "POST", BRIDGE_ROOT & "/dialog/notify", False',
            'http.setRequestHeader "Content-Type", "application/json"',
            'http.setRequestHeader "X-EqnTide-Token", token', 'http.send payload',
            'If http.Status = 202 Or http.Status = 200 Then Exit Sub',
            'On Error GoTo Fallback', 'fallbackText = localizedMsg',
            'lang = ActiveRibbonLanguage()', 'localizedMsg = LookupAddinText(lang, "dialog." & code)',
            'If Len(localizedMsg) = 0 Then localizedMsg = message',
            'If foundCount >= 0 Then', 'foundLabel & ": " & foundCount',
            'convertedLabel & ": " & convertedCount', 'skippedLabel & ": " & skippedCount',
            'If Len(detail) > 0 Then fallbackText = fallbackText & vbCrLf & vbCrLf & detail',
            'Case "warning": fallbackStyle = vbExclamation',
            'Case "error": fallbackStyle = vbCritical', 'Case Else: fallbackStyle = vbInformation',
        ):
            self.assertIn(fragment, helper)
        for field in ('code', 'level', 'message', 'actionId', 'operation', 'detail'):
            self.assertIn(f'JsonEscape({field})', helper)
        for field in ('source_app', 'word', 'action_id', 'stats', 'found', 'converted', 'skipped'):
            self.assertIn(f'""{field}""', helper)
        self.assertNotIn('eqntide://', helper)
        self.assertNotIn('SendBridgePostJson', helper)
        self.assertNotIn('WaitForWordBridgeReady', helper)
        self.assertNotIn('m_SnippetHttp', helper)
        self.assertIn('Optional ByVal allowBridge As Boolean = True', helper)
        for count in ('foundCount', 'convertedCount', 'skippedCount'):
            self.assertIn(f'Optional ByVal {count} As Long = -1', helper)
        (ROOT / 'addins/word/EqnTide.bas').read_bytes().decode('ascii')

    def test_notification_codes_and_standard_messages(self):
        source = self.modules['EqnTideMacros']
        notifications = {
            'action_busy': ('info', 'An equation conversion is already running. Wait for it to finish.'),
            'no_active_document': ('info', 'Open a document before editing equations.'),
            'toggle_nothing_found': ('info', 'Place the cursor inside a delimited LaTeX formula or select an equation.'),
            'toggle_partial': ('warning', 'Toggle LaTeX completed with skipped items or errors.'),
            'toggle_failed': ('error', 'Toggle LaTeX could not convert any formulas.'),
            'toggle_recovery_stopped': ('error', 'Toggle LaTeX stopped because the document changed or host recovery was required.'),
            'toggle_unsupported_formula': ('warning', 'Skipped an unsupported formula or equation.'),
            'edit_multiple_selected': ('info', 'Multiple equations are selected. Select a single MathType or Office equation to edit.'),
            'edit_select_single_equation': ('info', 'Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX.'),
            'insert_failed': ('error', 'Failed to insert equation.'),
            'edit_failed': ('error', 'Failed to edit equation.'),
            'toggle_error': ('error', 'Toggle LaTeX failed.'),
            'bridge_request_failed': ('error', 'EqnTide bridge request failed.'),
            'bridge_unavailable': ('error', 'EqnTide desktop is not running or could not be reached. Launch EqnTide and try again.'),
            'uri_handler_missing': ('error', 'Please install EqnTide desktop and register its URI handler.'),
        }
        for code, (level, message) in notifications.items():
            self.assertIn(f'NotifyEqnTide "{code}", "{level}", "{message}"', source)
        for code in ('bridge_unavailable', 'uri_handler_missing'):
            call = next(line for line in source.splitlines() if f'NotifyEqnTide "{code}"' in line)
            self.assertIn('allowBridge:=False', call)
        for obsolete in ('Toggle LaTeX Succeeded!', 'start-server.bat', '"EqnTide Bridge"'):
            self.assertNotIn(obsolete, source)

    def test_toggle_success_is_silent_and_failures_include_counts(self):
        source = self.modules['EqnTideMacros']
        toggle = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        cleanup = toggle.split('Cleanup:', 1)[1].split('ErrorHandler:', 1)[0]
        self.assertIn('If batchFound > 1 And batchConverted < batchFound Then', cleanup)
        self.assertIn('If batchConverted = 0 Then', cleanup)
        self.assertIn('ElseIf batchFound = 1 And batchConverted = 0 And Len(lastHttpErr) > 0 Then', cleanup)
        self.assertIn('"HTTP 422:"', cleanup)
        self.assertNotIn('batchConverted = batchFound Then', cleanup)
        for line in cleanup.splitlines():
            if 'NotifyEqnTide ' in line:
                self.assertIn('lastHttpErr, batchFound, batchConverted, batchFound - batchConverted', line)
        errors = toggle.split('ErrorHandler:', 1)[1]
        self.assertIn('If errNum = WORD_RECOVERY_REQUIRED Or errNum = NATIVE_SOURCE_CONFLICT Then', errors)
        self.assertIn('NotifyEqnTide "toggle_recovery_stopped"', errors)
        self.assertIn('NotifyEqnTide "toggle_error"', errors)

    def test_word_memory_and_ack_contracts(self):
        source = self.modules['EqnTideMacros']
        capture_mutation = source.split('Private Sub CaptureWordMutation(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('snapshot.SourceXml = CompactFlatOpc(target.WordOpenXML)', capture_mutation)

        for sig_name in ('WordSourceSignature', 'WordEquationCoreSignature'):
            sig_fn = source.split(f'Private Function {sig_name}(', 1)[1].split('End Function', 1)[0]
            self.assertIn('LoadWordXml(CompactFlatOpc(xml))', sig_fn)
            self.assertIn('DigestWordBinaryPayload(payload)', sig_fn)

        canon_fn = source.split('Private Function CanonicalWordNode(', 1)[1].split('End Function', 1)[0]
        self.assertIn('AppendCanonicalWordNode node, references, chunks, chunkCount, chunkCap', canon_fn)
        self.assertIn('Join(chunks, "")', canon_fn)
        self.assertNotIn('CanonicalWordNode = CanonicalWordNode &', source)

        toggle_macro = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('Erase matchRanges', toggle_macro)
        self.assertIn('Erase shpSources', toggle_macro)
        self.assertIn('Erase omSources', toggle_macro)
        self.assertIn('ReleaseBatchSlots ', toggle_macro)
        self.assertIn('FindOverlappingSpanIndex(', toggle_macro)
        self.assertIn('RecordConvertedSpan pass1Starts, pass1Ends, pass1Count', toggle_macro)
        self.assertIn('FindOverlappingSpanIndex(omStart, omEnd, pass1Starts, pass1Ends, pass1Count)', toggle_macro)
        self.assertIn('FindOverlappingSpanIndex(omStart, omEnd, omStarts, omEnds, omIdx)', toggle_macro)
        self.assertIn('If omIdx > 0 Then', toggle_macro)

        overlap_fn = source.split('Private Function FindOverlappingSpanIndex(', 1)[1].split('End Function', 1)[0]
        self.assertIn('If candStart < ends(idx) And candEnd > starts(idx) Then', overlap_fn)
        record_sub = source.split('Private Sub RecordConvertedSpan(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If starts(idx) >= repOrigEnd Then', record_sub)

        for flush_name in ('FlushWordLatexBatch', 'FlushWordOMathBatch', 'FlushWordShapeBatch'):
            flush_sub = source.split(f'Private Sub {flush_name}(', 1)[1].split('End Sub', 1)[0]
            self.assertIn('ReleaseBatchSlots ', flush_sub)
            self.assertIn('Erase sources', flush_sub)

        edit_macro = source.split('Private Sub EditInNativeDesktop(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('AcknowledgeBridgeSession sessionId', edit_macro)
        ack_sub = source.split('Private Sub AcknowledgeBridgeSession(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('"/session/" & sessionId & "/ack"', ack_sub)

        story_fn = source.split('Private Function WordStorySupportsFlatOpcInsert(', 1)[1].split('End Function', 1)[0]
        self.assertIn('storyKind = 1 Or (storyKind >= 6 And storyKind <= 11)', story_fn)
        insert_sub = source.split('Private Sub InsertFlatOpcInline(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If Not WordStorySupportsFlatOpcInsert(target) Then', insert_sub)
        self.assertIn('If nativeMath Is Nothing Then TrimTrailingRangeBreaks target', insert_sub)
        self.assertIn('If tail.OMaths.Count > 0 Then Exit For', insert_sub)
        self.assertLess(insert_sub.index('nativeMath.Remove'), insert_sub.index('remMathRng.Delete'))
        restore_fn = source.split('Private Function RestoreWordMutation(', 1)[1].split('End Function', 1)[0]
        self.assertIn('probe.Text = snapshot.SourceText', restore_fn)

    def test_word_double_click_interception_and_mathtype_priority(self):
        source = self.modules['EqnTideMacros']
        handler = source.split('Public Sub HandleWindowBeforeDoubleClick(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If m_ActionBusy Then Exit Sub', handler)
        self.assertIn('omCount = Sel.OMaths.Count', handler)
        self.assertLess(handler.index('picture.OLEFormat.ProgID'), handler.index('picture.AlternativeText'))
        self.assertIn('If IsMathTypeServerInstalled(progId) Then Exit Sub', handler)
        self.assertIn('Application.OnTime When:=Now, Name:="EqnTideMacros.EditEquationMacro"', handler)
        self.assertIn('HasEmbeddedAppsMfcc(shapeXml)', handler)

        detector = source.split('Private Function IsMathTypeServerInstalled(', 1)[1].split('End Function', 1)[0]
        self.assertIn('MATHTYPE_CACHE_TTL_SECONDS', detector)
        self.assertIn('ReadRegistryString("HKCR\\" & keyProgId & "\\CLSID\\")', detector)
        self.assertIn('fso.FileExists(exePath)', detector)
        self.assertNotIn('RegWrite', source)
        self.assertIn('EnsureAppEvents', source.split('Public Sub AutoExec()', 1)[1].split('End Sub', 1)[0])
        self.assertIn('EnsureAppEvents', source.split('Public Sub RibbonOnLoad(', 1)[1].split('End Sub', 1)[0])

    def test_word_display_and_centerline_toggle_contracts(self):
        source = self.modules['EqnTideMacros']
        # Required Option Explicit constants for paragraph centering, table cells, and caret expansion.
        self.assertIn('Private Const wdAlignParagraphCenter As Long = 1', source)
        self.assertIn('Private Const wdWithInTable As Long = 12', source)
        self.assertIn('Private Const wdUndefined As Long = 9999999', source)
        self.assertIn('Private Const MAX_CARET_SCAN_UTF16 As Long = 2000', source)

        # Display delimiter helper & multi-paragraph caret scope expansion.
        delim_fn = source.split('Private Function IsDisplayLatexDelimiter(', 1)[1].split('End Function', 1)[0]
        self.assertIn('delim = "$$" Or delim = "\\["', delim_fn)
        expand_sub = source.split('Private Sub ExpandWordCaretScope(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('SameWordScanCell(origin, candidate)', expand_sub)
        self.assertIn('WordRangeHasContent(candidate)', expand_sub)
        self.assertIn('MAX_CARET_SCAN_UTF16', expand_sub)
        same_cell_fn = source.split('Private Function SameWordScanCell(', 1)[1].split('End Function', 1)[0]
        self.assertIn('Information(wdWithInTable)', same_cell_fn)

        # ToggleLatexMacro threads display flags and centerline checks on all paths.
        toggle_macro = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertIn('ExpandWordCaretScope ', toggle_macro)
        self.assertIn('singleIsDisplay(0) = IsDisplayLatexDelimiter(', toggle_macro)
        self.assertIn('chunkIsDisplay(chunkCount) = IsDisplayLatexDelimiter(', toggle_macro)
        self.assertIn('shapeCentered = IsWordCenterlineEquation(shapeRange)', toggle_macro)
        self.assertIn('If shapeCentered Then shapeDelimiter = "$$"', toggle_macro)

        flush_latex = source.split('Private Sub FlushWordLatexBatch(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('ByRef chunkIsDisplay() As Boolean', flush_latex)
        self.assertIn('TryInsertWordPackage(subRng, results(idx).ResultText, moveCursorAfter, lastHttpErr, True)', flush_latex)

        flush_shape = source.split('Private Sub FlushWordShapeBatch(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('shapeCentered = IsWordCenterlineEquation(shapeRange)', flush_shape)
        self.assertIn('If shapeCentered Then shapeDelimiter = "$$"', flush_shape)

        replace_omath = source.split('Private Sub ReplaceWordOMathWithLatex(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('keepCentered = IsWordCenterlineEquation(mathRange, om)', replace_omath)
        self.assertIn('ReplaceWordRangeWithLatex mathRange, wrappedLatex, om, moveCursorAfter, keepCentered', replace_omath)

        replace_range = source.split('Private Sub ReplaceWordRangeWithLatex(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('If keepCentered Then CenterWordEquationParagraph verify', replace_range)

        # Centerline detection handles display OMML, full EMBED field span, alignment, and MTDisplayEquation.
        centerline_fn = source.split('Private Function IsWordCenterlineEquation(', 1)[1].split('End Function', 1)[0]
        self.assertIn('IsWordDisplayOMath(nativeMath)', centerline_fn)
        self.assertIn('fld.Code.Start - 1', centerline_fn)
        self.assertIn('fld.Result.End + 1', centerline_fn)
        self.assertIn('para.ParagraphFormat.Alignment = wdAlignParagraphCenter', centerline_fn)
        self.assertIn('"mtdisplayequation"', centerline_fn)

        # Centering resets CharacterUnitFirstLineIndent before FirstLineIndent; ApplyWordParagraphFormat guards wdUndefined.
        center_sub = source.split('Private Sub CenterWordEquationParagraph(', 1)[1].split('End Sub', 1)[0]
        self.assertLess(center_sub.index('.CharacterUnitFirstLineIndent = 0'), center_sub.index('.FirstLineIndent = 0'))
        apply_fmt = source.split('Private Sub ApplyWordParagraphFormat(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('<> wdUndefined', apply_fmt)

        # InsertFlatOpcInline splits prose, preserves format, centers equation, and restores formats on rollback.
        insert_sub = source.split('Private Sub InsertFlatOpcInline(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('PrepareWordDisplayRange target, hasBeforeContent, hasAfterContent, proseFormat', insert_sub)
        self.assertIn('ApplyWordParagraphFormat layoutRange, proseFormat', insert_sub)
        self.assertIn('CenterWordEquationParagraph layoutRange', insert_sub)
        self.assertIn('If insertedEnd < newEnd Then', insert_sub)
        capture_mut = source.split('Private Sub CaptureWordMutation(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('Set snapshot.ParagraphFormats = New Collection', capture_mut)
        restore_mut = source.split('Private Function RestoreWordMutation(', 1)[1].split('End Function', 1)[0]
        self.assertIn('RestoreWordParagraphFormats snapshot', restore_mut)

    def test_toggle_latex_forwards_story_window_only_when_tikzpicture_is_present(self):
        source = self.modules['EqnTideMacros']
        self.assertIn('Private Const MAX_TIKZ_STORY_CONTEXT_CHARS As Long = 4194304', source)
        ctx_fn = source.split('Private Sub ResolveWordLatexContext(', 1)[1].split('End Sub', 1)[0]
        self.assertIn('story.WholeStory', ctx_fn)
        self.assertIn(r'InStr(1, storyText, "\begin{tikzpicture}", vbBinaryCompare) = 0', ctx_fn)
        self.assertIn('If scope.Start <= story.Start And scope.End >= story.End Then Exit Sub', ctx_fn)
        self.assertIn('prefixRng.SetRange story.Start, scope.Start', ctx_fn)
        self.assertIn('winStart = Len(prefixRng.Text)', ctx_fn)
        self.assertIn('StrComp(Mid$(storyText, winStart + 1, Len(scopeText)), scopeText, vbBinaryCompare) <> 0', ctx_fn)

        analyze_fn = source.split('Private Function CallAnalyzeLatex(', 1)[1].split('End Function', 1)[0]
        self.assertIn('Optional ByVal selectionStartUtf16 As Long = -1', analyze_fn)
        self.assertIn('Optional ByVal selectionEndUtf16 As Long = -1', analyze_fn)
        self.assertIn('""selection_start_utf16"":', analyze_fn)
        self.assertIn('""selection_end_utf16"":', analyze_fn)

        toggle = source.split('Public Sub ToggleLatexMacro()', 1)[1].split('End Sub', 1)[0]
        self.assertEqual(toggle.count('ResolveWordLatexContext '), 3)
        self.assertIn('CallAnalyzeLatex(analyzeTxt, analyzeMode, caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr, winStartUtf16, winEndUtf16)', toggle)
        self.assertIn('CallAnalyzeLatex(analyzeTxt, "caret", caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr, winStartUtf16, winEndUtf16)', toggle)
        self.assertIn('CallAnalyzeLatex(bareAnalyzeTxt, "bare_check", -1, bareMatches, bareMatchCount, bareEnclosing, bareOk, errKind, lastHttpErr, bareWinStart, bareWinEnd)', toggle)


if __name__ == '__main__':
    unittest.main()
