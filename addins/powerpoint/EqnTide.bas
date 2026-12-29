Attribute VB_Name = "EqnTideMacros"
Option Explicit

Private Const BRIDGE_ROOT As String = "http://127.0.0.1:17890"
Private Const SOURCE_APP As String = "powerpoint"
Private Const MAX_SNIPPET_CHUNK_ITEMS As Long = 64
Private Const MAX_SNIPPET_CHUNK_BYTES As Long = 4194304
Private Const MAX_TIKZ_STORY_CONTEXT_CHARS As Long = 4194304
Private Const PPT_RECOVERY_REQUIRED As Long = vbObjectError + 140

' PowerPoint & Office Constants (late-bound; no PowerPoint TypeLib dependency)
Private Const ppSelectionNone As Long = 0
Private Const ppSelectionSlides As Long = 1
Private Const ppSelectionShapes As Long = 2
Private Const ppSelectionText As Long = 3

Private Const msoFalse As Long = 0
Private Const msoTrue As Long = -1
Private Const msoGroup As Long = 6
Private Const msoTextBox As Long = 17
Private Const msoLinkedOLEObject As Long = 10
Private Const msoLinkedPicture As Long = 11
Private Const msoPicture As Long = 13
Private Const msoLinkedGraphic As Long = 29
Private Const msoTextOrientationHorizontal As Long = 1
Private Const ppAutoSizeShapeToFitText As Long = 1

Private Const BRIDGE_ERR_NONE As Long = 0
Private Const BRIDGE_ERR_HTTP As Long = 1
Private Const BRIDGE_ERR_CONNECT As Long = 2

Private Const JSON_NONE As Long = 0
Private Const JSON_STRING As Long = 1
Private Const JSON_NUMBER As Long = 2
Private Const JSON_BOOL As Long = 3
Private Const JSON_NULL As Long = 4
Private Const JSON_OBJECT As Long = 5
Private Const JSON_ARRAY As Long = 6

Private Const TIKZ_ERROR As Long = vbObjectError + 160

Private Type TikzRenderResult
    PngPath As String
    WidthPt As Single
    HeightPt As Single
    Code As String
    Tag As String
End Type

Private Type LatexMatchSpan
    Utf16Start As Long
    Utf16End As Long
    RawText As String
    LatexText As String
    Delimiter As String
End Type

Private Type BatchSnippetResultItem
    ItemId As String
    Ok As Boolean
    StatusCode As Long
    ResultText As String
    TargetMode As String
    EmfPath As String
    PngPath As String
    PptxPath As String
    Omml As String
    Mathml As String
    Latex As String
    WidthPt As Single
    HeightPt As Single
    DepthPt As Single
    ErrorText As String
End Type

Private Type PptTextSnapshot
    OwnerShape As Object
    FullRange As Object
    SourceText As String
    RawText As String
    Start As Long
    Fonts As Collection
    Paragraphs As Collection
End Type

#If VBA7 Then
Private Declare PtrSafe Function MessageBoxW Lib "user32" (ByVal hWnd As LongPtr, ByVal lpText As LongPtr, ByVal lpCaption As LongPtr, ByVal uType As Long) As Long
Private Declare PtrSafe Function GetActiveWindow Lib "user32" () As LongPtr
Private Declare PtrSafe Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
Private Declare PtrSafe Function SetWinTimer Lib "user32" Alias "SetTimer" ( _
    ByVal hwnd As LongPtr, _
    ByVal nIDEvent As LongPtr, _
    ByVal uElapse As Long, _
    ByVal lpTimerFunc As LongPtr _
) As LongPtr
Private Declare PtrSafe Function KillWinTimer Lib "user32" Alias "KillTimer" ( _
    ByVal hwnd As LongPtr, _
    ByVal nIDEvent As LongPtr _
) As Long
#Else
Private Declare Function MessageBoxW Lib "user32" (ByVal hWnd As Long, ByVal lpText As Long, ByVal lpCaption As Long, ByVal uType As Long) As Long
Private Declare Function GetActiveWindow Lib "user32" () As Long
Private Declare Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
Private Declare Function SetWinTimer Lib "user32" Alias "SetTimer" ( _
    ByVal hwnd As Long, _
    ByVal nIDEvent As Long, _
    ByVal uElapse As Long, _
    ByVal lpTimerFunc As Long _
) As Long
Private Declare Function KillWinTimer Lib "user32" Alias "KillTimer" ( _
    ByVal hwnd As Long, _
    ByVal nIDEvent As Long _
) As Long
#End If

Private m_CachedBridgeToken As String
Private m_SnippetHttp As Object
Private m_Fso As Object
Private m_ActionSeq As Long
Private m_ActionBusy As Boolean
Private m_ActionOwner As Object
Private m_ActionOwnerInvalidated As Boolean
Private m_Ribbon As IRibbonUI
Private m_RibbonLang As String
Private m_AppEvents As EqnTideEvents
Private m_DeferredEditTikz As Boolean
#If VBA7 Then
Private m_DeferredEditTimerId As LongPtr
#Else
Private m_DeferredEditTimerId As Long
#End If
Private Const NATIVE_SOURCE_CONFLICT As Long = vbObjectError + 151


Private Function BeginNativeAction() As Boolean
    If m_ActionBusy Then
        NotifyEqnTide "action_busy", "info", "An equation conversion is already running. Wait for it to finish."
        Exit Function
    End If
    m_ActionBusy = True
    On Error GoTo Unavailable
    Set m_ActionOwner = ActivePresentation
    m_ActionOwnerInvalidated = False
    BeginNativeAction = True
    Exit Function
Unavailable:
    m_ActionBusy = False
    Set m_ActionOwner = Nothing
    NotifyEqnTide "no_active_slide", "info", "Open a presentation slide before editing equations."
End Function

Private Sub EndNativeAction()
    Set m_ActionOwner = Nothing
    Set m_SnippetHttp = Nothing
    Set m_Fso = Nothing
    m_ActionBusy = False
End Sub

Private Function GetPptFso() As Object
    If m_Fso Is Nothing Then Set m_Fso = CreateObject("Scripting.FileSystemObject")
    Set GetPptFso = m_Fso
End Function

Private Sub ValidateNativeActionOwner()
    If Not m_ActionBusy Then Exit Sub
    On Error GoTo Changed
    If m_ActionOwnerInvalidated Then GoTo Changed
    If Not (ActivePresentation Is m_ActionOwner) Then GoTo Changed
    Exit Sub
Changed:
    m_ActionOwnerInvalidated = True
    Err.Raise NATIVE_SOURCE_CONFLICT, , "The source document or presentation changed. Start a new equation action."
End Sub

' =========================================================================
' Ribbon Callbacks, Event Hook & Add-in Entry Point
' =========================================================================

Public Sub RibbonOnLoad(ribbon As IRibbonUI)
    Set m_Ribbon = ribbon
    m_RibbonLang = ReadUiLanguage()
    EnsureAppEvents
End Sub

Public Sub Auto_Open()
    ' PowerPoint loads the global .ppam add-in and customUI14 ribbon automatically.
    EnsureAppEvents
End Sub

Public Sub Auto_Close()
    On Error Resume Next
    If m_DeferredEditTimerId <> 0 Then
        KillWinTimer 0, m_DeferredEditTimerId
        m_DeferredEditTimerId = 0
    End If
    m_DeferredEditTikz = False
    Set m_AppEvents = Nothing
    On Error GoTo 0
End Sub

Public Sub HandleWindowBeforeDoubleClick(ByVal Sel As Object, ByRef Cancel As Boolean)
    If m_ActionBusy Then Exit Sub
    If Sel Is Nothing Then Exit Sub

    On Error GoTo Cleanup
    If Sel.Type <> ppSelectionShapes Then Exit Sub
    If Sel.ShapeRange.Count <> 1 Then Exit Sub

    Dim targetShape As Object
    Set targetShape = Sel.ShapeRange.Item(1)
    If targetShape Is Nothing Then Exit Sub

    ' Only intercept standalone embedded picture shapes; never intercept OLE, OMML, groups, or links.
    If targetShape.Type <> msoPicture Then Exit Sub

    Dim isChild As Long
    isChild = msoFalse
    On Error Resume Next
    isChild = targetShape.Child
    Err.Clear
    On Error GoTo Cleanup
    If isChild = msoTrue Then Exit Sub

    If IsEqnTideTikzShape(targetShape) Then
        Cancel = True
        ScheduleDeferredEditEquation True
        Exit Sub
    End If

    Dim picMathml As String, picLatex As String, picMode As String
    Dim picFont As Single, picDepth As Single
    If Not TryReadEqnTidePictureMetadata(targetShape, picMathml, picLatex, picFont, picDepth, picMode) Then
        Exit Sub
    End If
    If LCase$(picMode) = "omml" Then Exit Sub
    If Len(picMathml) = 0 And Len(picLatex) = 0 Then Exit Sub

    Cancel = True
    ScheduleDeferredEditEquation

Cleanup:
End Sub

Private Sub ScheduleDeferredEditEquation(Optional ByVal isTikz As Boolean = False)
    On Error GoTo Failed
    If m_DeferredEditTimerId <> 0 Then
        KillWinTimer 0, m_DeferredEditTimerId
        m_DeferredEditTimerId = 0
    End If
    m_DeferredEditTikz = isTikz
    m_DeferredEditTimerId = SetWinTimer(0, 0, 10, AddressOf DeferredDoubleClickEditTimer)
    If m_DeferredEditTimerId <> 0 Then Exit Sub
    If isTikz Then
        EditTikzMacro
    Else
        EditEquationMacro
    End If
Failed:
    m_DeferredEditTikz = False
End Sub

#If VBA7 Then
Public Sub DeferredDoubleClickEditTimer( _
    ByVal hwnd As LongPtr, _
    ByVal uMsg As Long, _
    ByVal idEvent As LongPtr, _
    ByVal dwTime As Long _
)
#Else
Public Sub DeferredDoubleClickEditTimer( _
    ByVal hwnd As Long, _
    ByVal uMsg As Long, _
    ByVal idEvent As Long, _
    ByVal dwTime As Long _
)
#End If
    On Error GoTo Cleanup
    KillWinTimer 0, idEvent
    If idEvent <> m_DeferredEditTimerId Or idEvent = 0 Then Exit Sub
    m_DeferredEditTimerId = 0
    Dim isTikz As Boolean
    isTikz = m_DeferredEditTikz
    m_DeferredEditTikz = False
    If m_ActionBusy Then Exit Sub
    If isTikz Then
        EditTikzMacro
    Else
        EditEquationMacro
    End If
Cleanup:
End Sub

' =========================================================================
' Core Macros: Insert, Edit, Toggle LaTeX, Batch Converter
' =========================================================================

Public Sub ToggleLatexMacro()
    If Not BeginNativeAction() Then Exit Sub
    Dim actionId As String
    actionId = NewActionId("ppt")

    On Error GoTo ToggleError

    Dim slide As Object
    Set slide = GetActiveSlide()
    If slide Is Nothing Then
        NotifyEqnTide "no_active_slide", "info", "Open a presentation slide before editing equations."
        GoTo ToggleActionCleanup
    End If

    Dim sel As Object
    Set sel = ActiveWindow.Selection
    Dim selType As Long
    selType = sel.Type

    Dim batchFound As Long, batchConverted As Long
    Dim bridgeAborted As Boolean, lastHttpErr As String

    If selType = ppSelectionText Then
        ToggleSelectionText slide, sel, actionId, batchFound, batchConverted, bridgeAborted, lastHttpErr
    ElseIf selType = ppSelectionShapes Then
        ToggleSelectedShapes slide, sel, actionId, batchFound, batchConverted, bridgeAborted, lastHttpErr
    Else
        NotifyEqnTide "toggle_nothing_found", "info", "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation."
        GoTo ToggleActionCleanup
    End If

    If Not bridgeAborted Then
        If batchFound > 1 And batchConverted < batchFound Then
            If batchConverted = 0 Then
                NotifyEqnTide "toggle_failed", "error", "Toggle LaTeX could not convert any formulas.", _
                    lastHttpErr, batchFound, batchConverted, batchFound - batchConverted, "toggle_tex", actionId
            Else
                NotifyEqnTide "toggle_partial", "warning", "Toggle LaTeX completed with skipped items or errors.", _
                    lastHttpErr, batchFound, batchConverted, batchFound - batchConverted, "toggle_tex", actionId
            End If
        ElseIf batchFound = 1 And batchConverted = 0 And Len(lastHttpErr) > 0 Then
            NotifyEqnTide "toggle_failed", "error", "Toggle LaTeX could not convert any formulas.", _
                lastHttpErr, batchFound, batchConverted, batchFound - batchConverted, "toggle_tex", actionId
        End If
    End If
    GoTo ToggleActionCleanup

ToggleError:
    Dim errDesc As String, errNum As Long
    errNum = Err.Number
    errDesc = Err.Description
    On Error GoTo -1
    On Error Resume Next
    If Len(errDesc) = 0 Then errDesc = "VBA Error " & CStr(errNum)
    ReportClientError actionId, "", "toggle_tex", "toggle_latex_macro", errDesc, ""
    If errNum = PPT_RECOVERY_REQUIRED Or errNum = NATIVE_SOURCE_CONFLICT Then
        NotifyEqnTide "toggle_recovery_stopped", "error", "Toggle LaTeX stopped because the slide changed or host recovery was required.", _
            errDesc, batchFound, batchConverted, batchFound - batchConverted, "toggle_tex", actionId
    Else
        NotifyEqnTide "toggle_error", "error", "Toggle LaTeX failed.", _
            errDesc, batchFound, batchConverted, batchFound - batchConverted, "toggle_tex", actionId
    End If
    On Error GoTo 0
ToggleActionCleanup:
    EndNativeAction

End Sub

' =========================================================================
' Toggle LaTeX Handlers (Text Selection & Shape Selection)
' =========================================================================

Private Sub ToggleSelectionText( _
    ByVal slide As Object, _
    ByVal sel As Object, _
    ByVal actionId As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    Dim selTr As Object
    Set selTr = sel.TextRange
    Dim parentShape As Object
    Set parentShape = ResolveParentShape(selTr)
    If parentShape Is Nothing Then
        NotifyEqnTide "toggle_nothing_found", "info", "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation."
        Exit Sub
    End If

    Dim fullTr As Object
    Set fullTr = parentShape.TextFrame.TextRange
    Dim atCaret As Boolean
    atCaret = (selTr.Length = 0)
    Dim caretPos As Long
    caretPos = selTr.Start

    Dim scopeTr As Object
    If atCaret Then
        Set scopeTr = fullTr
    Else
        Set scopeTr = selTr
    End If

    Dim handled As Boolean
    handled = ConvertDelimitedLatexInTextRange( _
        slide, parentShape, fullTr, scopeTr, atCaret, caretPos, actionId, _
        batchFound, batchConverted, bridgeAborted, lastHttpErr _
    )
    If bridgeAborted Or handled Then Exit Sub

    ' Check for inline OMML MathZones overlapping the selection or cursor
    Dim hasOverlappingMathZone As Boolean
    hasOverlappingMathZone = False
    Dim mathZones As Object
    On Error Resume Next
    Set mathZones = parentShape.TextFrame2.TextRange.MathZones
    On Error GoTo 0
    If Not mathZones Is Nothing Then
        If mathZones.Count > 0 Then
            Dim selStart As Long, selEnd As Long
            selStart = selTr.Start
            selEnd = selTr.Start + selTr.Length
            Dim idx As Long, mz As Object
            Dim mzStart As Long, mzEnd As Long
            For idx = 1 To mathZones.Count
                Set mz = parentShape.TextFrame2.TextRange.MathZones(idx, 1)
                mzStart = mz.Start
                mzEnd = mzStart + mz.Length
                If atCaret Then
                    If caretPos >= mzStart And caretPos <= mzEnd Then
                        hasOverlappingMathZone = True
                        Exit For
                    End If
                Else
                    If mzEnd > selStart And mzStart < selEnd Then
                        hasOverlappingMathZone = True
                        Exit For
                    End If
                End If
            Next idx
        End If
    End If
    If hasOverlappingMathZone Then
        NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
        Exit Sub
    End If

    ' If non-empty selection without delimiters and without MathZones, check bare formula via bridge
    If Not atCaret Then
        Dim selText As String
        selText = selTr.Text
        If Len(Trim$(selText)) > 0 Then
            Dim bareMatches() As LatexMatchSpan
            Dim bareMatchCount As Long, bareEnclosing As Long, isBareLatex As Boolean, errKind As Long
            Dim bareAnalyzeText As String, bareWinStart As Long, bareWinEnd As Long
            ResolvePptLatexContext fullTr, selTr, selText, bareAnalyzeText, bareWinStart, bareWinEnd
            If Not CallAnalyzeLatex(bareAnalyzeText, "bare_check", -1, bareMatches, bareMatchCount, bareEnclosing, isBareLatex, errKind, lastHttpErr, True, bareWinStart, bareWinEnd) Then
                If errKind = BRIDGE_ERR_CONNECT Then
                    bridgeAborted = True
                ElseIf Len(lastHttpErr) > 0 Then
                    ReportClientError actionId, "", "toggle_tex", "analyze_latex_bare", lastHttpErr, Left$(selText, 200)
                    NotifyEqnTide "toggle_unsupported_formula", "warning", "Skipped an unsupported formula or equation.", _
                        detail:=lastHttpErr, operation:="toggle_tex", actionId:=actionId
                    bridgeAborted = True
                End If
                Exit Sub
            End If
            If isBareLatex Then
                Dim rawSel As String
                rawSel = Trim$(selText)
                Do While Len(rawSel) > 0 And (Right$(rawSel, 1) = vbCr Or Right$(rawSel, 1) = vbLf)
                    rawSel = Left$(rawSel, Len(rawSel) - 1)
                Loop
                rawSel = Trim$(rawSel)
                If Len(rawSel) > 0 Then
                            ConvertSingleLatexSlice slide, parentShape, selTr, rawSel, batchFound, batchConverted, bridgeAborted, lastHttpErr, actionId
                    If Not bridgeAborted And batchConverted > 0 Then
                        DeleteShapeIfEmptyText parentShape
                    End If
                    Exit Sub
                End If
            End If
        End If
    End If

    NotifyEqnTide "toggle_nothing_found", "info", "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation."
End Sub

Private Sub ToggleSelectedShapes( _
    ByVal slide As Object, _
    ByVal sel As Object, _
    ByVal actionId As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    Dim shpRange As Object
    Set shpRange = sel.ShapeRange
    Dim shpCount As Long
    shpCount = shpRange.Count
    If shpCount = 0 Then
        NotifyEqnTide "toggle_nothing_found", "info", "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation."
        Exit Sub
    End If

    Dim shapes() As Object
    ReDim shapes(1 To shpCount)
    Dim idx As Long
    For idx = 1 To shpCount
        Set shapes(idx) = shpRange.Item(idx)
    Next idx

    Dim picChunkShapes() As Object, picChunkFonts() As Single, picChunkItems() As String
    ReDim picChunkShapes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim picChunkFonts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim picChunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    Dim picChunkCount As Long, picChunkBytes As Long, picItemJson As String
    picChunkCount = 0
    picChunkBytes = 0

    Dim ltxChunkShapes() As Object, ltxChunkFullTrs() As Object
    Dim ltxChunkStarts() As Long, ltxChunkLens() As Long, ltxChunkFonts() As Single
    Dim ltxChunkRawTexts() As String, ltxChunkLatexes() As String, ltxChunkItems() As String
    ReDim ltxChunkShapes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkFullTrs(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkLens(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkFonts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkRawTexts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkLatexes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    Dim ltxChunkCount As Long, ltxChunkBytes As Long
    ltxChunkCount = 0
    ltxChunkBytes = 0

    Dim shapeHasLatex() As Boolean
    ReDim shapeHasLatex(1 To shpCount)

    Dim anyHandled As Boolean
    Dim skippedOmml As Long
    skippedOmml = 0
    Dim shp As Object
    For idx = 1 To shpCount
        Set shp = shapes(idx)
        If shp.Type = msoPicture Or shp.Type = msoLinkedPicture Then
            Dim mml As String, ltx As String, fontPt As Single, depthPt As Single, eqMode As String
            If TryReadEqnTidePictureMetadata(shp, mml, ltx, fontPt, depthPt, eqMode) Then
                If LCase$(eqMode) = "omml" Then
                    skippedOmml = skippedOmml + 1
                Else
                    anyHandled = True
                    batchFound = batchFound + 1
                    If Len(ltx) > 0 Then
                        If TryReplacePptPicture(slide, shp, ltx, fontPt, lastHttpErr) Then batchConverted = batchConverted + 1
                    ElseIf Len(mml) > 0 Then
                        picItemJson = BuildBatchItemJson(CStr(batchFound), mml, "mathml", "latex", fontPt)
                        If picChunkCount > 0 And (picChunkCount >= MAX_SNIPPET_CHUNK_ITEMS Or picChunkBytes + Len(picItemJson) > MAX_SNIPPET_CHUNK_BYTES) Then
                            FlushPptPictureBatch slide, actionId, picChunkShapes, picChunkFonts, picChunkItems, picChunkCount, batchConverted, bridgeAborted, lastHttpErr
                            picChunkCount = 0
                            picChunkBytes = 0
                            If bridgeAborted Then Exit Sub
                        End If
                        Set picChunkShapes(picChunkCount) = shp
                        picChunkFonts(picChunkCount) = fontPt
                        picChunkItems(picChunkCount) = picItemJson
                        picChunkCount = picChunkCount + 1
                        picChunkBytes = picChunkBytes + Len(picItemJson)
                    Else
                        lastHttpErr = "No LaTeX source stored for an equation shape."
                    End If
                End If
            End If
        ElseIf ShapeHasTextFrame(shp) Then
            Dim fullTr As Object
            Set fullTr = shp.TextFrame.TextRange
            Dim hadTextMatch As Boolean
            hadTextMatch = QueueDelimitedLatexInTextRange( _
                slide, shp, fullTr, fullTr, False, 1, actionId, _
                batchFound, batchConverted, bridgeAborted, lastHttpErr, _
                ltxChunkShapes, ltxChunkFullTrs, ltxChunkStarts, ltxChunkLens, ltxChunkFonts, ltxChunkRawTexts, ltxChunkLatexes, ltxChunkItems, ltxChunkCount, ltxChunkBytes _
            )
            If bridgeAborted Then Exit Sub
            If hadTextMatch Then
                anyHandled = True
                shapeHasLatex(idx) = True
            Else
                Dim mathZones As Object
                Set mathZones = Nothing
                On Error Resume Next
                Set mathZones = shp.TextFrame2.TextRange.MathZones
                On Error GoTo 0
                If Not mathZones Is Nothing Then
                    If mathZones.Count > 0 Then
                        skippedOmml = skippedOmml + 1
                    End If
                End If
            End If
        ElseIf shp.Type = msoGroup Or shp.Type = msoLinkedOLEObject Or shp.Type = msoLinkedGraphic Then
            anyHandled = True
            batchFound = batchFound + 1
            lastHttpErr = "Grouped or linked targets cannot be replaced safely."
        End If
    Next idx

    If picChunkCount > 0 And Not bridgeAborted Then
        FlushPptPictureBatch slide, actionId, picChunkShapes, picChunkFonts, picChunkItems, picChunkCount, batchConverted, bridgeAborted, lastHttpErr
    Else
        ReleasePptPictureSlots picChunkShapes, picChunkItems, picChunkCount
    End If
    picChunkCount = 0
    If ltxChunkCount > 0 And Not bridgeAborted Then
        FlushPptLatexBatch slide, actionId, ltxChunkShapes, ltxChunkFullTrs, ltxChunkStarts, ltxChunkLens, ltxChunkFonts, ltxChunkRawTexts, ltxChunkLatexes, ltxChunkItems, ltxChunkCount, batchConverted, bridgeAborted, lastHttpErr
    Else
        ReleasePptLatexSlots ltxChunkShapes, ltxChunkFullTrs, ltxChunkRawTexts, ltxChunkLatexes, ltxChunkItems, ltxChunkCount
    End If
    ltxChunkCount = 0
    If batchConverted > 0 Then
        For idx = 1 To shpCount
            If shapeHasLatex(idx) Then DeleteShapeIfEmptyText shapes(idx)
        Next idx
    End If
    For idx = 1 To shpCount
        Set shapes(idx) = Nothing
    Next idx
    If bridgeAborted Then Exit Sub

    If Not anyHandled Then
        If skippedOmml > 0 Then
            NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
        Else
            NotifyEqnTide "toggle_nothing_found", "info", "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation."
        End If
    End If
End Sub

Private Function ConvertDelimitedLatexInTextRange( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal fullTr As Object, _
    ByVal scopeTr As Object, _
    ByVal atCaret As Boolean, _
    ByVal caretPos As Long, _
    ByVal actionId As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
) As Boolean
    Dim chunkShapes() As Object, chunkFullTrs() As Object
    Dim chunkStarts() As Long, chunkLens() As Long, chunkFonts() As Single
    Dim chunkRawTexts() As String, chunkLatexes() As String, chunkItems() As String
    ReDim chunkShapes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkFullTrs(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkLens(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkFonts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkRawTexts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkLatexes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    Dim chunkCount As Long, chunkBytes As Long
    chunkCount = 0
    chunkBytes = 0

    ConvertDelimitedLatexInTextRange = QueueDelimitedLatexInTextRange( _
        slide, parentShape, fullTr, scopeTr, atCaret, caretPos, actionId, _
        batchFound, batchConverted, bridgeAborted, lastHttpErr, _
        chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkRawTexts, chunkLatexes, chunkItems, chunkCount, chunkBytes _
    )
    If bridgeAborted Then
        ReleasePptLatexSlots chunkShapes, chunkFullTrs, chunkRawTexts, chunkLatexes, chunkItems, chunkCount
        Exit Function
    End If

    If chunkCount > 0 Then
        FlushPptLatexBatch slide, actionId, chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkRawTexts, chunkLatexes, chunkItems, chunkCount, batchConverted, bridgeAborted, lastHttpErr
        chunkCount = 0
        chunkBytes = 0
        If bridgeAborted Then Exit Function
    End If

    If batchConverted > 0 Then
        DeleteShapeIfEmptyText parentShape
    End If
End Function

Private Function QueueDelimitedLatexInTextRange( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal fullTr As Object, _
    ByVal scopeTr As Object, _
    ByVal atCaret As Boolean, _
    ByVal caretPos As Long, _
    ByVal actionId As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String, _
    ByRef chunkShapes() As Object, _
    ByRef chunkFullTrs() As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkLens() As Long, _
    ByRef chunkFonts() As Single, _
    ByRef chunkRawTexts() As String, _
    ByRef chunkLatexes() As String, _
    ByRef chunkItems() As String, _
    ByRef chunkCount As Long, _
    ByRef chunkBytes As Long _
) As Boolean
    Dim scopeText As String
    scopeText = scopeTr.Text
    If Len(scopeText) = 0 Then Exit Function
    If Not HasDelimitedLatexCue(scopeText) Then Exit Function

    Dim analyzeMode As String, caretUtf16 As Long
    If atCaret Then
        analyzeMode = "caret"
        caretUtf16 = caretPos - scopeTr.Start
        If caretUtf16 < 0 Then caretUtf16 = 0
    Else
        analyzeMode = "delimited"
        caretUtf16 = -1
    End If

    Dim matches() As LatexMatchSpan
    Dim matchCount As Long, enclosingIndex As Long, isBareLatex As Boolean, errKind As Long
    Dim analyzeText As String, winStartUtf16 As Long, winEndUtf16 As Long
    ResolvePptLatexContext fullTr, scopeTr, scopeText, analyzeText, winStartUtf16, winEndUtf16
    If Not CallAnalyzeLatex(analyzeText, analyzeMode, caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr, True, winStartUtf16, winEndUtf16) Then
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
        ElseIf Len(lastHttpErr) > 0 Then
            ReportClientError actionId, "", "toggle_tex", "analyze_latex", lastHttpErr, Left$(scopeText, 200)
            NotifyEqnTide "toggle_unsupported_formula", "warning", "Skipped an unsupported formula or equation.", _
                detail:=lastHttpErr, operation:="toggle_tex", actionId:=actionId
            bridgeAborted = True
        End If
        Exit Function
    End If
    If scopeTr.Text <> scopeText Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: the text changed during analysis."
    If matchCount = 0 Then Exit Function

    Dim resolveLimit As Long
    If atCaret Then
        If enclosingIndex >= 0 And enclosingIndex < matchCount Then
            resolveLimit = enclosingIndex
        Else
            Exit Function
        End If
    Else
        resolveLimit = matchCount - 1
    End If

    Dim matchStarts() As Long
    Dim matchLengths() As Long
    Dim matchFonts() As Single
    Dim matchRawTexts() As String
    Dim matchLatexes() As String
    ReDim matchStarts(0 To resolveLimit)
    ReDim matchLengths(0 To resolveLimit)
    ReDim matchFonts(0 To resolveLimit)
    ReDim matchRawTexts(0 To resolveLimit)
    ReDim matchLatexes(0 To resolveLimit)

    Dim scopeBaseStart As Long
    scopeBaseStart = scopeTr.Start

    Dim idx As Long, subTr As Object
    Dim minSearch As Long
    minSearch = scopeBaseStart
    For idx = 0 To resolveLimit
        matchLengths(idx) = -1
        Set subTr = ResolvePptMatchRange(fullTr, matches(idx).RawText, scopeBaseStart + matches(idx).Utf16Start, minSearch)
        If Not subTr Is Nothing Then
            matchStarts(idx) = subTr.Start
            matchLengths(idx) = subTr.Length
            matchFonts(idx) = ResolveTextRangeFontSize(subTr, parentShape)
            matchRawTexts(idx) = matches(idx).RawText
            matchLatexes(idx) = matches(idx).LatexText
            minSearch = subTr.Start + subTr.Length
        End If
    Next idx


    Dim startIdx As Long, endIdx As Long
    If atCaret Then
        If matchLengths(resolveLimit) <= 0 Then Exit Function
        startIdx = resolveLimit
        endIdx = resolveLimit
    Else
        startIdx = resolveLimit
        endIdx = 0
    End If

    Dim itemJson As String
    For idx = startIdx To endIdx Step -1
        If matchLengths(idx) > 0 Then
            QueueDelimitedLatexInTextRange = True
            batchFound = batchFound + 1
            itemJson = BuildBatchItemJson(CStr(batchFound), matchLatexes(idx), "latex", "picture", matchFonts(idx))
            If chunkCount > 0 And (chunkCount >= MAX_SNIPPET_CHUNK_ITEMS Or chunkBytes + Len(itemJson) > MAX_SNIPPET_CHUNK_BYTES) Then
                FlushPptLatexBatch slide, actionId, chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkRawTexts, chunkLatexes, chunkItems, chunkCount, batchConverted, bridgeAborted, lastHttpErr
                chunkCount = 0
                chunkBytes = 0
                If bridgeAborted Then Exit Function
            End If
            Set chunkShapes(chunkCount) = parentShape
            Set chunkFullTrs(chunkCount) = fullTr
            chunkStarts(chunkCount) = matchStarts(idx)
            chunkLens(chunkCount) = matchLengths(idx)
            chunkFonts(chunkCount) = matchFonts(idx)
            chunkRawTexts(chunkCount) = matchRawTexts(idx)
            chunkLatexes(chunkCount) = matchLatexes(idx)
            chunkItems(chunkCount) = itemJson
            chunkCount = chunkCount + 1
            chunkBytes = chunkBytes + Len(itemJson)
        End If
    Next idx
End Function

Private Sub ReleasePptLatexSlots( _
    ByRef chunkShapes() As Object, _
    ByRef chunkFullTrs() As Object, _
    ByRef chunkRawTexts() As String, _
    ByRef chunkLatexes() As String, _
    ByRef chunkItems() As String, _
    ByVal slotCount As Long _
)
    Dim slotIndex As Long
    For slotIndex = 0 To slotCount - 1
        Set chunkShapes(slotIndex) = Nothing
        Set chunkFullTrs(slotIndex) = Nothing
        chunkRawTexts(slotIndex) = ""
        chunkLatexes(slotIndex) = ""
        chunkItems(slotIndex) = ""
    Next slotIndex
End Sub

Private Sub ReleasePptPictureSlots(ByRef chunkShapes() As Object, ByRef chunkItems() As String, ByVal slotCount As Long)
    Dim slotIndex As Long
    For slotIndex = 0 To slotCount - 1
        Set chunkShapes(slotIndex) = Nothing
        chunkItems(slotIndex) = ""
    Next slotIndex
End Sub

Private Sub FlushPptLatexBatch( _
    ByVal slide As Object, _
    ByVal actionId As String, _
    ByRef chunkShapes() As Object, _
    ByRef chunkFullTrs() As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkLens() As Long, _
    ByRef chunkFonts() As Single, _
    ByRef chunkRawTexts() As String, _
    ByRef chunkLatexes() As String, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    If chunkCount <= 0 Then Exit Sub
    Dim sources() As Object, sourceIndex As Long, sourceText As Object
    ReDim sources(0 To chunkCount - 1)
    For sourceIndex = 0 To chunkCount - 1
        Set sources(sourceIndex) = CapturePptSource(chunkShapes(sourceIndex))
        Set sourceText = chunkShapes(sourceIndex).TextFrame.TextRange.Characters(chunkStarts(sourceIndex), chunkLens(sourceIndex))
        If sourceText.Text <> chunkRawTexts(sourceIndex) Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: a LaTeX span changed before conversion."
    Next sourceIndex
    Set sourceText = Nothing
    Dim results() As BatchSnippetResultItem
    Dim resultCount As Long, errKind As Long, errMsg As String, callOk As Boolean
    callOk = CallBridgeSnippets(actionId, "toggle_tex", chunkItems, chunkCount, results, resultCount, errKind, errMsg)
    For sourceIndex = 0 To chunkCount - 1
        chunkItems(sourceIndex) = ""
    Next sourceIndex
    If Not callOk Then
        ReleasePptLatexSlots chunkShapes, chunkFullTrs, chunkRawTexts, chunkLatexes, chunkItems, chunkCount
        Erase sources
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
        ElseIf Len(errMsg) > 0 Then
            lastHttpErr = errMsg
            ReportClientError actionId, "", "toggle_tex", "convert_snippets_latex", errMsg, ""
        End If
        Exit Sub
    End If

    Dim applyCount As Long, idx As Long, subTr As Object
    Dim leftPt As Single, topPt As Single, latexVal As String
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    On Error GoTo FlushError
    For idx = 0 To applyCount - 1
        ValidatePptSource sources(idx), slide
        DeleteTempFileQuietly results(idx).PptxPath
        If results(idx).Ok And (Len(results(idx).EmfPath) > 0 Or Len(results(idx).PngPath) > 0) Then
            Set subTr = chunkShapes(idx).TextFrame.TextRange.Characters(chunkStarts(idx), chunkLens(idx))
            ResolveTextRangeCoords subTr, chunkShapes(idx), leftPt, topPt
            latexVal = results(idx).Latex
            If Len(latexVal) = 0 Then latexVal = chunkLatexes(idx)
            If TryInsertPptBatchPicture(slide, chunkShapes(idx), subTr, leftPt, topPt, results(idx), latexVal, chunkFonts(idx), lastHttpErr) Then batchConverted = batchConverted + 1
            Set subTr = Nothing
        Else
            DeleteTempFileQuietly results(idx).EmfPath
            DeleteTempFileQuietly results(idx).PngPath
            If Len(results(idx).ErrorText) > 0 Then lastHttpErr = results(idx).ErrorText
        End If
        For sourceIndex = idx + 1 To applyCount - 1
            If sources(sourceIndex)("Id") = sources(idx)("Id") Then sources(sourceIndex)("Text") = chunkShapes(idx).TextFrame.TextRange.Text
        Next sourceIndex
        Set sources(idx) = Nothing
        Set chunkShapes(idx) = Nothing
        Set chunkFullTrs(idx) = Nothing
        chunkRawTexts(idx) = ""
        chunkLatexes(idx) = ""
    Next idx
    ReleasePptLatexSlots chunkShapes, chunkFullTrs, chunkRawTexts, chunkLatexes, chunkItems, chunkCount
    Erase sources
    Exit Sub
FlushError:
    Dim flushErrNum As Long, flushErrDesc As String
    flushErrNum = Err.Number
    flushErrDesc = Err.Description
    On Error GoTo -1
    On Error GoTo 0
    CleanupBatchResultFiles results, idx, resultCount
    ReleasePptLatexSlots chunkShapes, chunkFullTrs, chunkRawTexts, chunkLatexes, chunkItems, chunkCount
    Erase sources
    Err.Raise flushErrNum, , flushErrDesc
End Sub

Private Sub FlushPptPictureBatch( _
    ByVal slide As Object, _
    ByVal actionId As String, _
    ByRef chunkShapes() As Object, _
    ByRef chunkFonts() As Single, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    If chunkCount <= 0 Then Exit Sub
    Dim sources() As Object, sourceIndex As Long
    ReDim sources(0 To chunkCount - 1)
    For sourceIndex = 0 To chunkCount - 1
        Set sources(sourceIndex) = CapturePptSource(chunkShapes(sourceIndex))
        Dim mathml As String, latex As String, fontPt As Single, depthPt As Single, mode As String
        If Not TryReadEqnTidePictureMetadata(chunkShapes(sourceIndex), mathml, latex, fontPt, depthPt, mode) Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: equation metadata is unavailable."
        If mathml <> ExtractJsonField(chunkItems(sourceIndex), "data") Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: equation metadata changed before conversion."
    Next sourceIndex
    Dim results() As BatchSnippetResultItem
    Dim resultCount As Long, errKind As Long, errMsg As String, callOk As Boolean
    callOk = CallBridgeSnippets(actionId, "toggle_tex", chunkItems, chunkCount, results, resultCount, errKind, errMsg)
    ReleasePptPictureSlots chunkShapes, chunkItems, chunkCount
    If Not callOk Then
        Erase sources
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
        ElseIf Len(errMsg) > 0 Then
            lastHttpErr = errMsg
            ReportClientError actionId, "", "toggle_tex", "convert_snippets_picture", errMsg, ""
        End If
        Exit Sub
    End If

    Dim applyCount As Long, idx As Long, targetShape As Object
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    For idx = 0 To applyCount - 1
        ValidatePptSource sources(idx), slide
        If results(idx).Ok And Len(results(idx).ResultText) > 0 Then
            Set targetShape = sources(idx)("Shape")
            If TryReplacePptPicture(slide, targetShape, results(idx).ResultText, chunkFonts(idx), lastHttpErr) Then batchConverted = batchConverted + 1
            Set targetShape = Nothing
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
        results(idx).ResultText = ""
        Set sources(idx) = Nothing
    Next idx
    Erase sources
End Sub

Private Sub ConvertSingleLatexSlice( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal subTr As Object, _
    ByVal rawLatex As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String, _
    Optional ByVal actionId As String = "" _
)
    batchFound = batchFound + 1
    Dim sourceGuard As Object, originalText As String
    Set sourceGuard = CapturePptSource(parentShape)
    originalText = subTr.Text
    Dim fontPt As Single
    fontPt = ResolveTextRangeFontSize(subTr, parentShape)

    Dim errKind As Long, respJson As String
    respJson = CallBridgeSnippet(rawLatex, "latex", "picture", fontPt, False, errKind, lastHttpErr, actionId, "toggle_tex")
    If errKind = BRIDGE_ERR_CONNECT Then
        bridgeAborted = True
        Exit Sub
    ElseIf errKind = BRIDGE_ERR_HTTP Then
        ReportClientError actionId, "", "toggle_tex", "convert_bare", lastHttpErr, Left$(rawLatex, 200)
        Exit Sub
    End If
    If Len(respJson) = 0 Then Exit Sub

    Dim emfPath As String, pngPath As String
    Dim widthPt As Single, heightPt As Single, depthPt As Single
    Dim mathmlVal As String, latexVal As String
    emfPath = ExtractJsonField(respJson, "emf_path")
    pngPath = ExtractJsonField(respJson, "png_path")
    widthPt = ParseSingleInvariant(ExtractJsonField(respJson, "width_pt"), 0)
    heightPt = ParseSingleInvariant(ExtractJsonField(respJson, "height_pt"), 0)
    depthPt = ParseSingleInvariant(ExtractJsonField(respJson, "depth_pt"), 0)
    mathmlVal = ExtractJsonField(respJson, "mathml")
    latexVal = ExtractJsonField(respJson, "latex")
    If Len(latexVal) = 0 Then latexVal = rawLatex

    ValidatePptSource sourceGuard, slide
    If subTr.Text <> originalText Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: the original text span changed."
    Dim leftPt As Single, topPt As Single
    ResolveTextRangeCoords subTr, parentShape, leftPt, topPt
    Dim stage As Object
    Set stage = InsertPictureEquation(slide, leftPt, topPt, emfPath, pngPath, widthPt, heightPt, mathmlVal, latexVal, fontPt, depthPt, parentShape, subTr)
    If Not stage Is Nothing Then batchConverted = batchConverted + 1
End Sub

Private Sub ReplacePptPictureWithTextbox( _
    ByVal slide As Object, _
    ByVal shp As Object, _
    ByVal text As String, _
    ByVal fontPt As Single _
)
    RequireReplaceablePptShape slide, shp
    Dim originalCount As Long, tb As Object, mutationSource As Object
    Set mutationSource = CapturePptSource(shp)
    originalCount = slide.Shapes.Count
    On Error GoTo Failed
    Dim boxWidth As Single, boxHeight As Single
    boxWidth = shp.Width + 24
    If boxWidth < 140 Then boxWidth = 140
    boxHeight = shp.Height + 12
    If boxHeight < 36 Then boxHeight = 36
    Set tb = slide.Shapes.AddTextbox(msoTextOrientationHorizontal, shp.Left, shp.Top, boxWidth, boxHeight)
    If tb Is Nothing Then Err.Raise vbObjectError + 141, , "The replacement text box was not created."
    If slide.Shapes.Count <> originalCount + 1 Then Err.Raise vbObjectError + 141, , "Unexpected replacement shape count."
    If slide.Shapes(originalCount + 1).Id <> tb.Id Then Err.Raise vbObjectError + 141, , "The replacement shape could not be verified."
    If Abs(tb.Left - shp.Left) > 0.5 Or Abs(tb.Top - shp.Top) > 0.5 Then Err.Raise vbObjectError + 141, , "The replacement position could not be verified."
    Dim expectedText As String
    expectedText = Replace$(Replace$(text, vbCrLf, vbCr), vbLf, vbCr)
    tb.TextFrame.WordWrap = msoTrue
    tb.TextFrame.AutoSize = ppAutoSizeShapeToFitText
    tb.TextFrame.TextRange.Text = expectedText
    tb.TextFrame.TextRange.Font.Size = fontPt
    If tb.TextFrame.TextRange.Text <> expectedText Then Err.Raise vbObjectError + 141, , "The replacement text could not be verified."
    PreparePptLayer slide, tb, shp
    ValidatePptSource mutationSource, slide
    CommitPptSourceRemoval slide, shp, tb, originalCount
    Exit Sub
Failed:
    Dim errorNumber As Long, errorText As String, cleaned As Boolean
    errorNumber = Err.Number
    errorText = Err.Description
    If errorNumber <> PPT_RECOVERY_REQUIRED Then
        If tb Is Nothing Then
            cleaned = CleanPptPreparedShapes(slide, originalCount)
        Else
            cleaned = RemovePptStage(slide, tb)
        End If
    End If
    If Not cleaned Then Err.Raise PPT_RECOVERY_REQUIRED, , "Recovery required on slide " & slide.SlideID & ": " & errorText & SavePptSourceRecovery(mutationSource)
    Err.Raise errorNumber, , errorText
End Sub

Private Function TryReplacePptPicture(ByVal slide As Object, ByVal shape As Object, ByVal latexText As String, ByVal fontPt As Single, ByRef errorText As String) As Boolean
    On Error GoTo Failed
    Dim delimiter As String
    delimiter = "$"
    If InStr(latexText, vbCr) Or InStr(latexText, vbLf) Or InStr(latexText, Chr$(11)) Then delimiter = "$$"
    ReplacePptPictureWithTextbox slide, shape, delimiter & latexText & delimiter, fontPt
    TryReplacePptPicture = True
    Exit Function
Failed:
    Dim errorNumber As Long
    errorNumber = Err.Number
    errorText = Err.Description
    If errorNumber = PPT_RECOVERY_REQUIRED Or errorNumber = NATIVE_SOURCE_CONFLICT Then Err.Raise errorNumber, , errorText
End Function

Private Function TryInsertPptBatchPicture(ByVal slide As Object, ByVal source As Object, ByVal textRange As Object, _
    ByVal leftPt As Single, ByVal topPt As Single, ByRef result As BatchSnippetResultItem, ByVal latexText As String, ByVal fontPt As Single, ByRef errorText As String) As Boolean
    On Error GoTo Failed
    Dim stage As Object
    Set stage = InsertPictureEquation(slide, leftPt, topPt, result.EmfPath, result.PngPath, result.WidthPt, result.HeightPt, _
        result.Mathml, latexText, fontPt, result.DepthPt, source, textRange)
    TryInsertPptBatchPicture = Not stage Is Nothing
    Exit Function
Failed:
    Dim errorNumber As Long
    errorNumber = Err.Number
    errorText = Err.Description
    If errorNumber = PPT_RECOVERY_REQUIRED Or errorNumber = NATIVE_SOURCE_CONFLICT Then Err.Raise errorNumber, , errorText
End Function

' =========================================================================
' Native Desktop Editor Session Flow (Insert & Edit)
' =========================================================================

Private Sub EditInNativeDesktop(ByVal editExisting As Boolean)
    If Not BeginNativeAction() Then Exit Sub
    Dim actionId As String, opName As String
    actionId = NewActionId("ppt")
    If editExisting Then
        opName = "edit"
    Else
        opName = "insert"
    End If

    On Error GoTo EditError

    Dim slide As Object
    Set slide = GetActiveSlide()
    If slide Is Nothing Then
        NotifyEqnTide "no_active_slide", "info", "Open a presentation slide before editing equations."
        GoTo EditorActionCleanup
    End If

    Dim sel As Object
    Set sel = ActiveWindow.Selection
    Dim selType As Long
    selType = sel.Type

    Dim editKind As String
    Dim inputData As String, inputFormat As String, initialMode As String
    Dim fontPt As Single
    fontPt = 18

    Dim targetShape As Object
    Dim parentShape As Object
    Dim targetSubRange As Object
    Dim targetMz As Object
    Dim editorSource As Object
    Dim insertLeft As Single, insertTop As Single
    Dim hasSavedTextCursor As Boolean

    inputFormat = "mathml"
    editKind = "insert"

    If editExisting Then
        If selType = ppSelectionShapes Then
            If sel.ShapeRange.Count > 1 Then
                Dim multiIdx As Long, multiEqCount As Long, multiCand As Object
                Dim multiMathml As String, multiLatex As String, multiMode As String
                Dim multiFont As Single, multiDepth As Single
                multiEqCount = 0
                For multiIdx = 1 To sel.ShapeRange.Count
                    Set multiCand = sel.ShapeRange.Item(multiIdx)
                    If multiCand.Type = msoPicture Or multiCand.Type = msoLinkedPicture Then
                        If TryReadEqnTidePictureMetadata(multiCand, multiMathml, multiLatex, multiFont, multiDepth, multiMode) Then
                            multiEqCount = multiEqCount + 1
                        End If
                    End If
                Next multiIdx
                If multiEqCount > 1 Then
                    NotifyEqnTide "edit_multiple_selected", "info", "Multiple objects are selected. Select a single EqnTide equation picture to edit."
                Else
                    NotifyEqnTide "edit_multiple_selected", "info", "Multiple objects are selected. Select a single EqnTide equation picture to edit."
                End If
                GoTo EditorActionCleanup
            ElseIf sel.ShapeRange.Count = 0 Then
                NotifyEqnTide "edit_select_single_equation", "info", "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX."
                GoTo EditorActionCleanup
            End If
            Set targetShape = sel.ShapeRange.Item(1)
            If IsEqnTideTikzShape(targetShape) Then
                RunPptTikzEditor slide, targetShape
                GoTo EditorActionCleanup
            End If
            Set editorSource = CapturePptSource(targetShape)
            If targetShape.Type = msoPicture Or targetShape.Type = msoLinkedPicture Then
                Dim picDepth As Single, picMode As String, picLatex As String, picMathml As String
                If Not TryReadEqnTidePictureMetadata(targetShape, picMathml, picLatex, fontPt, picDepth, picMode) Then
                    NotifyEqnTide "edit_invalid_picture_metadata", "info", "The selected picture does not contain EqnTide equation metadata."
                    GoTo EditorActionCleanup
                End If
                If LCase$(picMode) = "omml" Then
                    NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
                    GoTo EditorActionCleanup
                End If
                If Len(picMathml) > 0 Then
                    inputData = picMathml
                    inputFormat = "mathml"
                ElseIf Len(picLatex) > 0 Then
                    inputData = picLatex
                    inputFormat = "latex"
                Else
                    NotifyEqnTide "edit_invalid_picture_metadata", "info", "The selected picture does not contain EqnTide equation metadata."
                    GoTo EditorActionCleanup
                End If
                initialMode = "mathtype"
                editKind = "picture"
                insertLeft = targetShape.Left
                insertTop = targetShape.Top
            ElseIf ShapeHasTextFrame(targetShape) Then
                Set parentShape = targetShape
                Dim shpZones As Object
                On Error Resume Next
                Set shpZones = parentShape.TextFrame2.TextRange.MathZones
                On Error GoTo EditError
                If Not shpZones Is Nothing Then
                    If shpZones.Count > 0 Then
                        NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
                        GoTo EditorActionCleanup
                    End If
                End If
                NotifyEqnTide "edit_select_single_equation", "info", "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX."
                GoTo EditorActionCleanup
            ElseIf targetShape.Type = msoGroup Or targetShape.Type = msoLinkedOLEObject Or targetShape.Type = msoLinkedGraphic Then
                RequireReplaceablePptShape slide, targetShape
            Else
                NotifyEqnTide "edit_select_single_equation", "info", "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX."
                GoTo EditorActionCleanup
            End If
        ElseIf selType = ppSelectionText Then
            Dim selTr As Object, selTr2 As Object
            On Error Resume Next
            Set selTr = sel.TextRange
            Set selTr2 = sel.TextRange2
            If selTr Is Nothing Then Set selTr = selTr2
            If Not selTr Is Nothing Then Set parentShape = ResolveParentShape(selTr)
            If parentShape Is Nothing Then Set parentShape = sel.ShapeRange.Item(1)
            On Error GoTo EditError
            If Not parentShape Is Nothing And Not selTr Is Nothing Then
                If Not selTr2 Is Nothing Then Set targetMz = FindMathZoneAtTextRange(parentShape, selTr2)
                If targetMz Is Nothing Then Set targetMz = FindMathZoneAtTextRange(parentShape, selTr)
                If Not targetMz Is Nothing Then
                    NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
                    GoTo EditorActionCleanup
                End If
            End If
            NotifyEqnTide "edit_select_single_equation", "info", "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX."
            GoTo EditorActionCleanup
        Else
            NotifyEqnTide "edit_select_single_equation", "info", "Select a single EqnTide equation picture to edit. To convert LaTeX text, use Toggle LaTeX."
            GoTo EditorActionCleanup
        End If
    Else
        ' Insert new equation: capture cursor/slide placement
        If selType = ppSelectionText Then
            Set targetSubRange = sel.TextRange
            Set parentShape = ResolveParentShape(targetSubRange)
            hasSavedTextCursor = Not (parentShape Is Nothing)
            If hasSavedTextCursor Then
                fontPt = ResolveTextRangeFontSize(targetSubRange, parentShape)
                ResolveTextRangeCoords targetSubRange, parentShape, insertLeft, insertTop
            Else
                ResolveSlideCenterCoords 240, 48, insertLeft, insertTop
            End If
        ElseIf selType = ppSelectionShapes Then
            If sel.ShapeRange.Count >= 1 Then
                Set targetShape = sel.ShapeRange.Item(1)
                insertLeft = targetShape.Left
                insertTop = targetShape.Top
            Else
                ResolveSlideCenterCoords 240, 48, insertLeft, insertTop
            End If
        Else
            ResolveSlideCenterCoords 240, 48, insertLeft, insertTop
        End If
    End If

    ' Validate replaceability before opening the desktop editor.
    If editKind = "picture" Then
        RequireReplaceablePptShape slide, targetShape
    End If
    If Not editorSource Is Nothing Then ValidatePptSource editorSource, slide
    CreateObject("WScript.Shell").Run "eqntide://open", 1, False

    ' Wait for an authenticated bridge without reading the shared output preference.
    Dim http As Object, response As String, sessionId As String
    Dim attempts As Long, openStatus As Long, openErrBody As String
    If Not WaitForBridgeReady(20) Then Err.Raise vbObjectError + 101, , "The local bridge did not start."

    initialMode = "mathtype"
    For attempts = 1 To 20
        openStatus = 0
        openErrBody = ""
        response = ""
        On Error Resume Next
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "POST", BRIDGE_ROOT & "/session/open", False
        http.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader http
        http.send "{""action_id"":" & JsonEscape(actionId) & ",""source_app"":" & JsonEscape(SOURCE_APP) & ",""operation"":" & JsonEscape(opName) & ",""data"":" & JsonEscape(inputData) & ",""format"":" & JsonEscape(inputFormat) & ",""target_mode"":" & JsonEscape(initialMode) & ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
        If Err.Number = 0 Then
            openStatus = http.Status
            If openStatus = 200 Then
                response = http.responseText
            Else
                openErrBody = http.responseText
                If openStatus = 401 Or openStatus = 403 Then m_CachedBridgeToken = ""
            End If
        Else
            m_CachedBridgeToken = ""
        End If
        Err.Clear
        On Error GoTo EditError
        If openStatus >= 400 And openStatus < 500 And openStatus <> 401 And openStatus <> 403 Then
            Err.Raise vbObjectError + 101, , "Bridge rejected the editing session (HTTP " & CStr(openStatus) & "): " & openErrBody
        End If
        sessionId = ExtractJsonField(response, "session_id")
        If Len(sessionId) > 0 Then Exit For
        DoEvents
        ValidateNativeActionOwner
        SleepMs 150
    Next attempts
    If Len(sessionId) = 0 Then Err.Raise vbObjectError + 101, , "The local bridge did not start."

    Dim timeoutCount As Long, probeHttp As Object, probeState As String
    timeoutCount = 0
    Do
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "GET", BRIDGE_ROOT & "/session/" & sessionId & "/wait?timeout=1", False
        SetBridgeTokenHeader http
        http.send
        If http.Status <> 200 Then Err.Raise vbObjectError + 102, , "The editing session is no longer available."
        response = http.responseText
        Dim state As String
        state = ExtractJsonField(response, "status")
        If state = "cancelled" Then GoTo EditorActionCleanup
        If state = "ready" Then
            ValidateNativeActionOwner
            If Not editorSource Is Nothing Then ValidatePptSource editorSource, slide
            ApplySessionReadyResult slide, response, editKind, targetShape, parentShape, targetSubRange, insertLeft, insertTop, fontPt
            response = ""
            AcknowledgeBridgeSession sessionId
            GoTo EditorActionCleanup
        End If
        If state <> "timeout" And state <> "waiting" Then
            Err.Raise vbObjectError + 102, , "The editing session returned an invalid status."
        End If
        timeoutCount = timeoutCount + 1
        If timeoutCount >= 30 Then
            timeoutCount = 0
            Set probeHttp = CreateObject("MSXML2.ServerXMLHTTP.6.0")
            probeHttp.setTimeouts 1000, 1000, 2000, 3000
            probeHttp.Open "GET", BRIDGE_ROOT & "/session/" & sessionId, False
            SetBridgeTokenHeader probeHttp
            probeHttp.send
            If probeHttp.Status <> 200 Then Err.Raise vbObjectError + 102, , "The editing session is no longer available."
            probeState = ExtractJsonField(probeHttp.responseText, "state")
            If probeState = "cancelled" Then GoTo EditorActionCleanup
            If probeState <> "waiting" And probeState <> "ready" Then Err.Raise vbObjectError + 102, , "The editing session is no longer available."
        End If
        DoEvents
        ValidateNativeActionOwner
    Loop

EditError:
    Dim message As String, errNum As Long, cancelHttp As Object
    errNum = Err.Number
    message = Err.Description
    On Error GoTo -1
    If Len(message) = 0 Then message = "VBA Error " & CStr(errNum)
    On Error Resume Next
    If Len(sessionId) > 0 Then
        Set cancelHttp = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        cancelHttp.setTimeouts 500, 500, 1000, 1500
        cancelHttp.Open "POST", BRIDGE_ROOT & "/session/" & sessionId & "/cancel", False
        cancelHttp.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader cancelHttp
        cancelHttp.send "{}"
    End If
    ReportClientError actionId, sessionId, opName, "native_edit", message, Left$(inputData, 200)
    If editExisting Then
        NotifyEqnTide "edit_failed", "error", "Failed to edit equation.", detail:=message, operation:=opName, actionId:=actionId
    Else
        NotifyEqnTide "insert_failed", "error", "Failed to insert equation.", detail:=message, operation:=opName, actionId:=actionId
    End If
    On Error GoTo 0
EditorActionCleanup:
    EndNativeAction

End Sub

Private Sub ApplySessionReadyResult( _
    ByVal slide As Object, _
    ByVal response As String, _
    ByVal editKind As String, _
    ByVal targetShape As Object, _
    ByVal parentShape As Object, _
    ByVal targetSubRange As Object, _
    ByVal insertLeft As Single, _
    ByVal insertTop As Single, _
    ByVal defaultFontPt As Single _
)
    Dim outMode As String
    outMode = LCase$(ExtractJsonField(response, "target_mode"))
    Dim emfPath As String, pngPath As String, pptxPath As String
    Dim mathmlVal As String, latexVal As String
    Dim widthPt As Single, heightPt As Single, depthPt As Single, outFontPt As Single

    emfPath = ExtractJsonField(response, "emf_path")
    pngPath = ExtractJsonField(response, "png_path")
    pptxPath = ExtractJsonField(response, "pptx_path")
    mathmlVal = ExtractJsonField(response, "mathml")
    latexVal = ExtractJsonField(response, "latex")
    widthPt = ParseSingleInvariant(ExtractJsonField(response, "width_pt"), 0)
    heightPt = ParseSingleInvariant(ExtractJsonField(response, "height_pt"), 0)
    depthPt = ParseSingleInvariant(ExtractJsonField(response, "depth_pt"), 0)
    outFontPt = ParseSingleInvariant(ExtractJsonField(response, "font_pt"), defaultFontPt)
    If outFontPt < 6 Or outFontPt > 200 Then outFontPt = defaultFontPt

    If Len(outMode) = 0 Then
        If Len(emfPath) > 0 Or Len(pngPath) > 0 Then
            outMode = "mathtype"
        Else
            outMode = "omml"
        End If
    End If

    If outMode = "mathtype" Then
        If Len(emfPath) = 0 And Len(pngPath) = 0 Then
            Err.Raise vbObjectError + 103, , "The editor did not produce a picture file."
        End If
        DeleteTempFileQuietly pptxPath

        Dim sourceShape As Object, stage As Object
        If editKind = "picture" Then
            insertLeft = targetShape.Left
            insertTop = targetShape.Top
            Set sourceShape = targetShape
        End If
        Set stage = InsertPictureEquation(slide, insertLeft, insertTop, emfPath, pngPath, widthPt, heightPt, mathmlVal, latexVal, outFontPt, depthPt, sourceShape, Nothing)
    Else
        DeleteTempFileQuietly emfPath
        DeleteTempFileQuietly pngPath
        DeleteTempFileQuietly pptxPath
        NotifyEqnTide "omml_unsupported_in_slides", "info", "Native OMML equations are not supported in PowerPoint."
    End If
End Sub

' =========================================================================
' Slide & Shape Helpers (EMF Picture, OMML Textbox, MathZones)
' =========================================================================

Private Function GetActiveSlide() As Object
    On Error Resume Next
    Dim win As Object
    Set win = Application.ActiveWindow
    If win Is Nothing Then Exit Function
    Set GetActiveSlide = win.View.Slide
    If GetActiveSlide Is Nothing Then
        If win.Selection.SlideRange.Count > 0 Then
            Set GetActiveSlide = win.Selection.SlideRange(1)
        End If
    End If
    Err.Clear
    On Error GoTo 0
End Function

Private Function ShapeHasTextFrame(ByVal shp As Object) As Boolean
    On Error GoTo Done
    ShapeHasTextFrame = (shp.HasTextFrame = msoTrue)
Done:
End Function

Private Function ResolveParentShape(ByVal tr As Object) As Object
    On Error GoTo Done
    Dim cur As Object
    Set cur = tr.Parent
    Dim depth As Long
    For depth = 1 To 4
        If cur Is Nothing Then Exit Function
        If ShapeHasTextFrame(cur) Then
            Set ResolveParentShape = cur
            Exit Function
        End If
        Set cur = cur.Parent
    Next depth
Done:
End Function

Private Function ResolveTextRangeFontSize(ByVal tr As Object, ByVal fallbackShape As Object) As Single
    Dim sz As Single
    sz = 0
    On Error Resume Next
    sz = tr.Font.Size
    If (sz < 6 Or sz > 200) And Not (fallbackShape Is Nothing) Then
        sz = fallbackShape.TextFrame.TextRange.Font.Size
    End If
    On Error GoTo 0
    If sz < 6 Or sz > 200 Then sz = 18
    ResolveTextRangeFontSize = sz
End Function

Private Sub ResolveTextRangeCoords(ByVal tr As Object, ByVal parentShape As Object, ByRef outLeft As Single, ByRef outTop As Single)
    On Error Resume Next
    outLeft = tr.BoundLeft
    outTop = tr.BoundTop
    If Err.Number <> 0 Or outLeft < -10000 Or outTop < -10000 Then
        Err.Clear
        If Not parentShape Is Nothing Then
            outLeft = parentShape.Left
            outTop = parentShape.Top
        Else
            ResolveSlideCenterCoords 120, 36, outLeft, outTop
        End If
    End If
    On Error GoTo 0
End Sub



Private Sub ResolveSlideCenterCoords(ByVal boxW As Single, ByVal boxH As Single, ByRef outLeft As Single, ByRef outTop As Single)
    Dim slideW As Single, slideH As Single
    slideW = 960
    slideH = 540
    On Error Resume Next
    slideW = ActivePresentation.PageSetup.SlideWidth
    slideH = ActivePresentation.PageSetup.SlideHeight
    On Error GoTo 0
    outLeft = (slideW - boxW) / 2
    outTop = (slideH - boxH) / 2
    If outLeft < 12 Then outLeft = 12
    If outTop < 12 Then outTop = 12
End Sub

Private Function InsertPictureEquation( _
    ByVal slide As Object, _
    ByVal leftPt As Single, _
    ByVal topPt As Single, _
    ByVal emfPath As String, _
    ByVal pngPath As String, _
    ByVal widthPt As Single, _
    ByVal heightPt As Single, _
    ByVal mathmlVal As String, _
    ByVal latexVal As String, _
    ByVal fontPt As Single, _
    ByVal depthPt As Single, _
    Optional ByVal sourceShape As Object = Nothing, _
    Optional ByVal sourceText As Object = Nothing _
) As Object
    Dim snapshot As PptTextSnapshot, hasTextSnapshot As Boolean, sourceMutationStarted As Boolean
    Dim mutationSource As Object
    Dim originalCount As Long, picShape As Object, slideIdText As String
    slideIdText = "unknown"
    On Error GoTo Failed
    slideIdText = CStr(slide.SlideID)
    originalCount = slide.Shapes.Count
    ValidateNativeActionOwner
    If Not sourceShape Is Nothing Then
        RequireReplaceablePptShape slide, sourceShape
        Set mutationSource = CapturePptSource(sourceShape)
    End If
    If Not sourceText Is Nothing Then
        CapturePptText sourceShape, sourceText, snapshot
        hasTextSnapshot = True
    End If
    Dim fso As Object
    Set fso = GetPptFso()
    Dim widthArg As Single, heightArg As Single
    widthArg = -1
    heightArg = -1
    If widthPt > 0 And heightPt > 0 Then
        widthArg = widthPt
        heightArg = heightPt
    End If
    If Len(emfPath) > 0 Then
        If fso.FileExists(emfPath) Then Set picShape = TryAddPptPicture(slide, emfPath, leftPt, topPt, widthArg, heightArg)
    End If
    If picShape Is Nothing And Len(pngPath) > 0 Then
        If fso.FileExists(pngPath) Then Set picShape = TryAddPptPicture(slide, pngPath, leftPt, topPt, widthArg, heightArg)
    End If
    If picShape Is Nothing Then Err.Raise vbObjectError + 105, , "Failed to prepare the equation picture."
    TagShapeMetadata picShape, "mathtype", mathmlVal, latexVal, fontPt, depthPt
    Dim alternative As String
    alternative = picShape.AlternativeText
    If Left$(alternative, 8) <> "EqnTide:" Then Err.Raise vbObjectError + 105, , "Equation metadata was not stored."
    alternative = Mid$(alternative, 9)
    If ExtractJsonField(alternative, "mathml") <> mathmlVal Or ExtractJsonField(alternative, "latex") <> latexVal Then
        Err.Raise vbObjectError + 105, , "Equation metadata could not be verified."
    End If
    PreparePptLayer slide, picShape, sourceShape
    ValidateNativeActionOwner
    If Not mutationSource Is Nothing Then ValidatePptSource mutationSource, slide
    If hasTextSnapshot Then
        If snapshot.OwnerShape.TextFrame.TextRange.Text <> snapshot.SourceText Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: the original text changed during preparation."
        sourceMutationStarted = True
        DeletePptText snapshot
    ElseIf Not sourceShape Is Nothing Then
        CommitPptSourceRemoval slide, sourceShape, picShape, originalCount
    End If
    Set InsertPictureEquation = picShape
    On Error Resume Next
    picShape.Select
    On Error GoTo 0
    ReleasePptText snapshot
    DeleteTempFileQuietly emfPath
    DeleteTempFileQuietly pngPath
    Exit Function
Failed:
    Dim errorNumber As Long, errorText As String, recovered As Boolean, stageRemoved As Boolean
    errorNumber = Err.Number
    errorText = Err.Description
    recovered = True
    If hasTextSnapshot And sourceMutationStarted Then recovered = RestorePptText(snapshot)
    If errorNumber = PPT_RECOVERY_REQUIRED And Not hasTextSnapshot Then
        ' Retain the prepared equation when source removal itself is uncertain.
        stageRemoved = False
    ElseIf Not picShape Is Nothing Then
        stageRemoved = RemovePptStage(slide, picShape)
    Else
        stageRemoved = CleanPptPreparedShapes(slide, originalCount)
    End If
    Dim recoveryInfo As String
    If Not recovered Then
        recoveryInfo = SavePptRecovery(snapshot)
    ElseIf Not stageRemoved Or errorNumber = PPT_RECOVERY_REQUIRED Then
        If Not mutationSource Is Nothing Then recoveryInfo = SavePptSourceRecovery(mutationSource)
    End If
    ReleasePptText snapshot
    DeleteTempFileQuietly emfPath
    DeleteTempFileQuietly pngPath
    If Not recovered Or Not stageRemoved Or errorNumber = PPT_RECOVERY_REQUIRED Then
        Dim locationText As String
        locationText = "slide " & slideIdText
        If hasTextSnapshot Then locationText = locationText & " near text offset " & snapshot.Start
        Err.Raise PPT_RECOVERY_REQUIRED, , "Recovery required on " & locationText & ": " & errorText & recoveryInfo
    End If
    Err.Raise errorNumber, , errorText
End Function

Private Function TryAddPptPicture(ByVal slide As Object, ByVal file As String, ByVal leftPt As Single, ByVal topPt As Single, ByVal widthPt As Single, ByVal heightPt As Single) As Object
    Dim originalCount As Long, picture As Object
    originalCount = slide.Shapes.Count
    On Error GoTo Failed
    Set picture = slide.Shapes.AddPicture(file, msoFalse, msoTrue, leftPt, topPt, widthPt, heightPt)
    If picture Is Nothing Then Err.Raise vbObjectError + 105
    If slide.Shapes.Count <> originalCount + 1 Then Err.Raise vbObjectError + 105
    If slide.Shapes(originalCount + 1).Id <> picture.Id Then Err.Raise vbObjectError + 105
    If widthPt > 0 And heightPt > 0 Then
        picture.LockAspectRatio = msoFalse
        picture.Width = widthPt
        picture.Height = heightPt
        picture.LockAspectRatio = msoTrue
    End If
    If Abs(picture.Left - leftPt) > 0.5 Or Abs(picture.Top - topPt) > 0.5 Then Err.Raise vbObjectError + 105
    If picture.Width <= 0 Or picture.Height <= 0 Then Err.Raise vbObjectError + 105
    If widthPt > 0 And heightPt > 0 Then
        If Abs(picture.Width - widthPt) > 0.5 Or Abs(picture.Height - heightPt) > 0.5 Then Err.Raise vbObjectError + 105
    End If
    Set TryAddPptPicture = picture
    Exit Function
Failed:
    If Not CleanPptPreparedShapes(slide, originalCount) Then
        Err.Raise PPT_RECOVERY_REQUIRED, , "A partially created picture could not be removed."
    End If
End Function

Private Function FindPptShapeIndex(ByVal slide As Object, ByVal shapeId As Long) As Long
    Dim idx As Long
    On Error GoTo Unavailable
    For idx = 1 To slide.Shapes.Count
        If slide.Shapes(idx).Id = shapeId Then
            FindPptShapeIndex = idx
            Exit Function
        End If
    Next idx
Unavailable:
End Function

Private Function RemovePptStage(ByVal slide As Object, ByVal stage As Object) As Boolean
    On Error GoTo Unavailable
    Dim originalCount As Long
    originalCount = slide.Shapes.Count
    If FindPptShapeIndex(slide, stage.Id) = 0 Then Exit Function
    On Error Resume Next
    stage.Delete
    Err.Clear
    On Error GoTo Unavailable
    RemovePptStage = (slide.Shapes.Count = originalCount - 1)
Unavailable:
End Function

Private Function CleanPptPreparedShapes(ByVal slide As Object, ByVal originalCount As Long) As Boolean
    On Error GoTo Unavailable
    If slide.Shapes.Count < originalCount Then Exit Function
    Do While slide.Shapes.Count > originalCount
        If Not RemovePptStage(slide, slide.Shapes(slide.Shapes.Count)) Then Exit Function
    Loop
    CleanPptPreparedShapes = True
Unavailable:
End Function

Private Function PptAngleDelta(ByVal firstAngle As Single, ByVal secondAngle As Single) As Single
    Dim diff As Single
    diff = firstAngle - secondAngle
    Do While diff > 180
        diff = diff - 360
    Loop
    Do While diff < -180
        diff = diff + 360
    Loop
    PptAngleDelta = Abs(diff)
End Function

Private Sub PreparePptLayer(ByVal slide As Object, ByVal stage As Object, ByVal source As Object)
    If source Is Nothing Then Exit Sub
    If source.HorizontalFlip <> msoTrue And source.HorizontalFlip <> msoFalse Then Err.Raise vbObjectError + 141, , "The source horizontal flip cannot be verified."
    If source.VerticalFlip <> msoTrue And source.VerticalFlip <> msoFalse Then Err.Raise vbObjectError + 141, , "The source vertical flip cannot be verified."
    stage.Rotation = 0
    If source.HorizontalFlip = msoTrue Then stage.Flip 0
    If source.VerticalFlip = msoTrue Then stage.Flip 1
    stage.Rotation = source.Rotation
    Dim sourceIndex As Long, desiredIndex As Long, remaining As Long
    sourceIndex = FindPptShapeIndex(slide, source.Id)
    If sourceIndex = 0 Then Err.Raise vbObjectError + 141, , "The source shape is unavailable."
    desiredIndex = sourceIndex + 1
    remaining = slide.Shapes.Count
    Do While FindPptShapeIndex(slide, stage.Id) > desiredIndex And remaining > 0
        stage.ZOrder 3
        remaining = remaining - 1
    Loop
    If FindPptShapeIndex(slide, stage.Id) <> desiredIndex Or PptAngleDelta(stage.Rotation, source.Rotation) > 0.02 Or _
        stage.HorizontalFlip <> source.HorizontalFlip Or stage.VerticalFlip <> source.VerticalFlip Then
        Err.Raise vbObjectError + 141, , "Replacement rotation, flips or stacking order could not be verified."
    End If
End Sub

Private Sub CommitPptSourceRemoval(ByVal slide As Object, ByVal source As Object, ByVal stage As Object, ByVal originalCount As Long)
    ValidateNativeActionOwner
    Dim position As Long, sourceId As Long, errorText As String
    sourceId = source.Id
    position = FindPptShapeIndex(slide, sourceId)
    If position = 0 Then GoTo Uncertain
    On Error Resume Next
    source.Delete
    errorText = Err.Description
    Err.Clear
    On Error GoTo Uncertain
    Dim currentCount As Long
    currentCount = slide.Shapes.Count
    If currentCount = originalCount Then
        If position >= 1 And position <= currentCount Then
            If slide.Shapes(position).Id = stage.Id Then Exit Sub
        End If
    ElseIf currentCount = originalCount + 1 Then
        If position >= 1 And position <= currentCount Then
            If slide.Shapes(position).Id = sourceId Then
                On Error GoTo 0
                Err.Raise vbObjectError + 141, , "The source shape was not removed. " & errorText
            End If
        End If
    End If
Uncertain:
    On Error GoTo -1
    On Error GoTo 0
    Err.Raise PPT_RECOVERY_REQUIRED, , "Removal of source shape " & sourceId & " could not be verified."
End Sub

Private Sub RequireNoPptActions(ByVal owner As Object)
    Dim actionIndex As Long, action As Object
    For actionIndex = 1 To 2
        Set action = owner.ActionSettings(actionIndex)
        If action.Action <> 0 Then Err.Raise vbObjectError + 142, , "Targets with hyperlinks or slide-show actions cannot be replaced safely."
        If action.SoundEffect.Type <> 0 Then Err.Raise vbObjectError + 142, , "Targets with slide-show sounds cannot be replaced safely."
    Next actionIndex
End Sub

Private Sub RequireReplaceablePptShape(ByVal slide As Object, ByVal shape As Object)
    ValidateNativeActionOwner
    If Not (slide.Parent Is m_ActionOwner) Then Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: the original slide is unavailable."
    Dim isChild As Long
    isChild = msoFalse
    On Error Resume Next
    isChild = shape.Child
    Err.Clear
    On Error GoTo 0
    If isChild = msoTrue Or shape.Type = msoGroup Or shape.Type = msoLinkedPicture Or _
        shape.Type = msoLinkedOLEObject Or shape.Type = msoLinkedGraphic Then
        Err.Raise vbObjectError + 142, , "Grouped or linked targets cannot be replaced safely."
    End If
    If Not (shape.Parent Is slide) Then Err.Raise vbObjectError + 142, , "The source slide changed."
    If FindPptShapeIndex(slide, shape.Id) = 0 Then Err.Raise vbObjectError + 142, , "The source shape is unavailable."
    RequireNoPptActions shape
    If ShapeHasTextFrame(shape) Then RequireNoPptActions shape.TextFrame.TextRange
    RequireNoPptAnimation slide.TimeLine.MainSequence, shape.Id
    Dim sequenceIndex As Long
    For sequenceIndex = 1 To slide.TimeLine.InteractiveSequences.Count
        RequireNoPptAnimation slide.TimeLine.InteractiveSequences(sequenceIndex), shape.Id
    Next sequenceIndex
End Sub

Private Sub RequireNoPptAnimation(ByVal sequence As Object, ByVal shapeId As Long)
    Dim effectIndex As Long, effect As Object, effectShape As Object, triggerShape As Object
    For effectIndex = 1 To sequence.Count
        Set effect = sequence(effectIndex)
        Set effectShape = Nothing
        Set triggerShape = Nothing
        On Error Resume Next
        Set effectShape = effect.Shape
        Set triggerShape = effect.Timing.TriggerShape
        Err.Clear
        On Error GoTo 0
        If Not effectShape Is Nothing Then
            If effectShape.Id = shapeId Then Err.Raise vbObjectError + 142, , "Animated targets cannot be replaced safely."
        End If
        If Not triggerShape Is Nothing Then
            If triggerShape.Id = shapeId Then Err.Raise vbObjectError + 142, , "Animated targets cannot be replaced safely."
        End If
    Next effectIndex
End Sub

Private Function PptSourceMetadata(ByVal shape As Object) As String
    Dim mathml As String, latex As String, fontPt As Single, depthPt As Single, mode As String
    If IsEqnTideTikzShape(shape) Then
        PptSourceMetadata = ReadPptTikzTag(shape)
        Exit Function
    End If
    Dim hasMetadata As Boolean
    hasMetadata = TryReadEqnTidePictureMetadata(shape, mathml, latex, fontPt, depthPt, mode)
    PptSourceMetadata = CStr(hasMetadata) & "|" & Len(mathml) & ":" & mathml & "|" & Len(latex) & ":" & latex & _
        "|" & mode & "|" & FormatSingleInvariant(fontPt) & "|" & FormatSingleInvariant(depthPt)
End Function

Private Function CapturePptSource(ByVal shape As Object) As Object
    ValidateNativeActionOwner
    Dim source As Object
    Set source = CreateObject("Scripting.Dictionary")
    Set source("Shape") = shape
    Set source("Slide") = shape.Parent
    source("Id") = shape.Id
    source("Type") = shape.Type
    source("AlternativeText") = shape.AlternativeText
    source("Metadata") = PptSourceMetadata(shape)
    source("Text") = ""
    If ShapeHasTextFrame(shape) Then source("Text") = shape.TextFrame.TextRange.Text
    Set CapturePptSource = source
End Function

Private Sub ValidatePptSource(ByVal source As Object, ByVal slide As Object)
    On Error GoTo Changed
    ValidateNativeActionOwner
    Dim shape As Object
    Set shape = source("Shape")
    If Not (shape.Parent Is source("Slide")) Then GoTo Changed
    If Not (slide Is source("Slide")) Then GoTo Changed
    If Not (slide.Parent Is m_ActionOwner) Then GoTo Changed
    If shape.Id <> source("Id") Or shape.Type <> source("Type") Then GoTo Changed
    If FindPptShapeIndex(slide, source("Id")) = 0 Then GoTo Changed
    If shape.AlternativeText <> source("AlternativeText") Then GoTo Changed
    If PptSourceMetadata(shape) <> source("Metadata") Then GoTo Changed
    If ShapeHasTextFrame(shape) Then
        If shape.TextFrame.TextRange.Text <> source("Text") Then GoTo Changed
    End If
    Exit Sub
Changed:
    Err.Raise NATIVE_SOURCE_CONFLICT, , "Source conflict: the original PowerPoint shape or text changed. Start a new action."
End Sub

Private Function CapturePptFormat(ByVal owner As Object, ByVal names As Variant) As Object
    Dim values As Object, name As Variant, value As Variant
    Set values = CreateObject("Scripting.Dictionary")
    For Each name In names
        value = Empty
        On Error Resume Next
        value = CallByName(owner, CStr(name), VbGet)
        If Err.Number = 0 And Not IsEmpty(value) And Not IsNull(value) Then values(CStr(name)) = value
        Err.Clear
        On Error GoTo 0
    Next name
    Set CapturePptFormat = values
End Function

Private Sub RestorePptFormat(ByVal owner As Object, ByVal values As Object)
    Dim name As Variant, current As Variant, ignored As Variant, keyName As String
    For Each name In values.Keys
        If Not IsObject(values(name)) Then
            keyName = CStr(name)
            If Left$(keyName, 4) = "Name" And VarType(values(name)) = vbString Then
                If Len(values(name)) = 0 Then GoTo NextRestoreKey
            End If
            current = CallByName(owner, keyName, VbGet)
            If current <> values(name) Then ignored = CallByName(owner, keyName, VbLet, values(name))
        End If
NextRestoreKey:
    Next name
End Sub

Private Function PptFormatMatches(ByVal owner As Object, ByVal values As Object) As Boolean
    On Error GoTo Unavailable
    Dim name As Variant, current As Variant, keyName As String
    For Each name In values.Keys
        If Not IsObject(values(name)) Then
            keyName = CStr(name)
            If Left$(keyName, 4) = "Name" And VarType(values(name)) = vbString Then
                If Len(values(name)) = 0 Then GoTo NextMatchKey
            End If
            current = CallByName(owner, keyName, VbGet)
            If VarType(values(name)) = vbSingle Or VarType(values(name)) = vbDouble Then
                If Abs(CDbl(current) - CDbl(values(name))) > 0.002 Then Exit Function
            ElseIf current <> values(name) Then
                Exit Function
            End If
        End If
NextMatchKey:
    Next name
    PptFormatMatches = True
Unavailable:
End Function

Private Function CapturePptFont(ByVal font As Object, ByVal advanced As Object) As Object
    Dim values As Object, color As Object
    Set values = CapturePptFormat(font, Array("Name", "NameAscii", "NameComplexScript", "NameFarEast", "NameOther", _
        "Size", "Bold", "Italic", "Underline", "Shadow", "Emboss", "BaselineOffset"))
    If Not values.Exists("Name") Or Not values.Exists("Size") Or Not values.Exists("Bold") Or Not values.Exists("Italic") Then
        Err.Raise vbObjectError + 143, , "The source font cannot be captured safely."
    End If
    If Len(values("Name")) = 0 Or values("Size") <= 0 Or values("Size") = 9999999 Then Err.Raise vbObjectError + 143, , "The source font is unresolved."
    If values("Bold") <> 0 And values("Bold") <> -1 Then Err.Raise vbObjectError + 143, , "The source font is mixed."
    If values("Italic") <> 0 And values("Italic") <> -1 Then Err.Raise vbObjectError + 143, , "The source font is mixed."
    Set color = CapturePptFormat(font.Color, Array("Type", "RGB", "SchemeColor", "ObjectThemeColor", "Brightness", "TintAndShade"))
    If Not color.Exists("Type") Then Err.Raise vbObjectError + 143, , "The source color cannot be captured safely."
    If color("Type") <> 1 And color("Type") <> 2 Then Err.Raise vbObjectError + 143, , "This source color is not supported for recovery."
    Set values("Color") = color
    If advanced.Fill.Type <> 1 Or advanced.Fill.Transparency <> 0 Or advanced.Line.Visible <> 0 Or _
        advanced.Glow.Radius <> 0 Or advanced.Reflection.Type <> 0 Or advanced.Shadow.Visible <> 0 Or _
        advanced.SoftEdgeFormat <> 0 Or advanced.UnderlineStyle <> 0 Then
        Err.Raise vbObjectError + 143, , "Text effects or underline styles cannot be recovered safely; use plain text for this conversion."
    End If
    Set values("Advanced") = CapturePptFormat(advanced, Array("Allcaps", "Smallcaps", "Caps", "DoubleStrikeThrough", _
        "Strike", "StrikeThrough", "Equalize", "Kerning", "Spacing", "Subscript", "Superscript"))
    Set CapturePptFont = values
End Function

Private Sub RestorePptFont(ByVal font As Object, ByVal values As Object, ByVal advanced As Object)
    RestorePptFormat font, values
    RestorePptFormat advanced, values("Advanced")
    Dim color As Object, ignored As Variant, name As Variant
    Set color = values("Color")
    If color("Type") = 1 Then
        If color.Exists("RGB") Then
            If font.Color.RGB <> color("RGB") Then font.Color.RGB = color("RGB")
        End If
    Else
        If color.Exists("ObjectThemeColor") Then
            If color("ObjectThemeColor") > 0 Then
                If font.Color.ObjectThemeColor <> color("ObjectThemeColor") Then font.Color.ObjectThemeColor = color("ObjectThemeColor")
            ElseIf color.Exists("SchemeColor") Then
                If color("SchemeColor") > 0 Then
                    If font.Color.SchemeColor <> color("SchemeColor") Then font.Color.SchemeColor = color("SchemeColor")
                End If
            End If
        ElseIf color.Exists("SchemeColor") Then
            If color("SchemeColor") > 0 Then
                If font.Color.SchemeColor <> color("SchemeColor") Then font.Color.SchemeColor = color("SchemeColor")
            End If
        End If
        For Each name In Array("Brightness", "TintAndShade")
            If color.Exists(name) Then
                If Abs(CDbl(CallByName(font.Color, CStr(name), VbGet)) - CDbl(color(name))) > 0.002 Then
                    ignored = CallByName(font.Color, CStr(name), VbLet, color(name))
                End If
            End If
        Next name
    End If
End Sub

Private Function PptColorMatches(ByVal actualColor As Object, ByVal expectedColor As Object) As Boolean
    On Error GoTo Unavailable
    If actualColor.Type <> expectedColor("Type") Then Exit Function
    If expectedColor("Type") = 1 Then
        If expectedColor.Exists("RGB") Then
            If actualColor.RGB <> expectedColor("RGB") Then Exit Function
        End If
    Else
        If expectedColor.Exists("ObjectThemeColor") And expectedColor("ObjectThemeColor") > 0 Then
            If actualColor.ObjectThemeColor <> expectedColor("ObjectThemeColor") Then Exit Function
        ElseIf expectedColor.Exists("SchemeColor") And expectedColor("SchemeColor") > 0 Then
            If actualColor.SchemeColor <> expectedColor("SchemeColor") Then Exit Function
        End If
        Dim name As Variant
        For Each name In Array("Brightness", "TintAndShade")
            If expectedColor.Exists(name) Then
                If Abs(CDbl(CallByName(actualColor, CStr(name), VbGet)) - CDbl(expectedColor(name))) > 0.002 Then Exit Function
            End If
        Next name
    End If
    PptColorMatches = True
Unavailable:
End Function

Private Function CapturePptParagraph(ByVal character As Object, ByVal offset As Long) As Object
    Dim paragraph As Object, format As Object
    Set paragraph = CreateObject("Scripting.Dictionary")
    paragraph("Offset") = offset
    Set format = character.ParagraphFormat
    Set paragraph("Format") = CapturePptFormat(format, Array("Alignment", "BaseLineAlignment", "FarEastLineBreakControl", _
        "HangingPunctuation", "LineRuleAfter", "LineRuleBefore", "LineRuleWithin", "SpaceAfter", "SpaceBefore", "SpaceWithin", "TextDirection", "WordWrap"))
    If format.Bullet.Type <> 0 Then Err.Raise vbObjectError + 143, , "Multiline bulleted text cannot be recovered safely."
    Set paragraph("Bullet") = CapturePptFormat(format.Bullet, Array("Type"))
    Set CapturePptParagraph = paragraph
End Function

Private Sub CapturePptText(ByVal shape As Object, ByVal source As Object, ByRef snapshot As PptTextSnapshot)
    If shape.TextFrame2.ThreeD.Visible <> 0 Then Err.Raise vbObjectError + 143, , "3D text cannot be recovered safely."
    Set snapshot.OwnerShape = shape
    Set snapshot.FullRange = shape.TextFrame.TextRange
    snapshot.SourceText = snapshot.FullRange.Text
    snapshot.RawText = source.Text
    Dim rawLen As Long
    rawLen = Len(snapshot.RawText)
    snapshot.Start = source.Start - snapshot.FullRange.Start + 1
    If snapshot.Start < 1 Or snapshot.Start + rawLen - 1 > Len(snapshot.SourceText) Then Err.Raise vbObjectError + 143, , "Invalid source text bounds."
    If Mid$(snapshot.SourceText, snapshot.Start, rawLen) <> snapshot.RawText Then Err.Raise vbObjectError + 143, , "The source text is unavailable."
    Set snapshot.Fonts = New Collection
    Set snapshot.Paragraphs = New Collection
    If rawLen = 0 Then Exit Sub

    Dim cuts() As Long, cutCount As Long, idx As Long, spanLen As Long
    CollectPptRunCuts shape, snapshot, rawLen, cuts, cutCount
    For idx = 0 To cutCount - 2
        spanLen = cuts(idx + 1) - cuts(idx)
        If spanLen > 0 Then CapturePptRunWithBisection shape, snapshot, cuts(idx), spanLen
    Next idx

    If InStr(snapshot.SourceText, vbCr) > 0 Or InStr(snapshot.SourceText, vbLf) > 0 Then
        Dim targetParaChar As Object
        Set targetParaChar = snapshot.FullRange.Characters(snapshot.Start, 1)
        If targetParaChar.ParagraphFormat.Bullet.Type <> 0 Or targetParaChar.ParagraphFormat.Bullet.Visible <> 0 Then
            Err.Raise vbObjectError + 143, , "Multiline bulleted text cannot be recovered safely."
        End If
    End If

    If InStr(snapshot.RawText, vbCr) > 0 Or InStr(snapshot.RawText, vbLf) > 0 Then
        Dim character As Object, beginsParagraph As Boolean
        For idx = 1 To rawLen
            beginsParagraph = (idx = 1)
            If idx > 1 Then beginsParagraph = (InStr(vbCrLf, Mid$(snapshot.RawText, idx - 1, 1)) > 0)
            If beginsParagraph Then
                Set character = snapshot.FullRange.Characters(snapshot.Start + idx - 1, 1)
                snapshot.Paragraphs.Add CapturePptParagraph(character, idx - 1)
            End If
        Next idx
        If snapshot.Start + rawLen <= Len(snapshot.SourceText) Then
            If InStr(vbCrLf, Right$(snapshot.RawText, 1)) > 0 Then
                Set character = snapshot.FullRange.Characters(snapshot.Start + rawLen, 1)
                snapshot.Paragraphs.Add CapturePptParagraph(character, rawLen)
            End If
        End If
    End If
End Sub

Private Sub AppendPptCut(ByRef cuts() As Long, ByRef cutCount As Long, ByVal pos As Long)
    If cutCount > UBound(cuts) Then ReDim Preserve cuts(0 To (UBound(cuts) + 1) * 2 - 1)
    cuts(cutCount) = pos
    cutCount = cutCount + 1
End Sub

Private Sub AddPptRunBoundaries(ByVal textRangeOwner As Object, ByVal rangeStart As Long, ByVal rawLen As Long, ByRef cuts() As Long, ByRef cutCount As Long)
    On Error Resume Next
    Dim runsObj As Object, runCount As Long, runIdx As Long, runItem As Object
    Dim relStart As Long, relEnd As Long
    Set runsObj = textRangeOwner.Runs(rangeStart, rawLen)
    If Err.Number <> 0 Or runsObj Is Nothing Then
        Err.Clear
        Exit Sub
    End If
    runCount = runsObj.Count
    If Err.Number <> 0 Or runCount <= 0 Then
        Err.Clear
        Exit Sub
    End If
    For runIdx = 1 To runCount
        Set runItem = runsObj(runIdx)
        If Err.Number = 0 And Not runItem Is Nothing Then
            relStart = runItem.Start - rangeStart
            relEnd = relStart + runItem.Length
            If relStart > 0 And relStart < rawLen Then AppendPptCut cuts, cutCount, relStart
            If relEnd > 0 And relEnd < rawLen Then AppendPptCut cuts, cutCount, relEnd
        End If
        Err.Clear
    Next runIdx
    On Error GoTo 0
End Sub

Private Sub CollectPptRunCuts(ByVal shape As Object, ByRef snapshot As PptTextSnapshot, ByVal rawLen As Long, ByRef cuts() As Long, ByRef cutCount As Long)
    ReDim cuts(0 To 15)
    AppendPptCut cuts, cutCount, 0
    AppendPptCut cuts, cutCount, rawLen
    AddPptRunBoundaries snapshot.FullRange, snapshot.Start, rawLen, cuts, cutCount
    AddPptRunBoundaries shape.TextFrame2.TextRange, snapshot.Start, rawLen, cuts, cutCount

    Dim leftIdx As Long, rightIdx As Long, swapVal As Long, uniqueCount As Long
    For leftIdx = 0 To cutCount - 2
        For rightIdx = leftIdx + 1 To cutCount - 1
            If cuts(leftIdx) > cuts(rightIdx) Then
                swapVal = cuts(leftIdx)
                cuts(leftIdx) = cuts(rightIdx)
                cuts(rightIdx) = swapVal
            End If
        Next rightIdx
    Next leftIdx
    uniqueCount = 0
    For leftIdx = 0 To cutCount - 1
        If uniqueCount = 0 Then
            cuts(uniqueCount) = cuts(leftIdx)
            uniqueCount = uniqueCount + 1
        ElseIf cuts(leftIdx) <> cuts(uniqueCount - 1) Then
            cuts(uniqueCount) = cuts(leftIdx)
            uniqueCount = uniqueCount + 1
        End If
    Next leftIdx
    cutCount = uniqueCount
End Sub

Private Function PptCapturedRunIsUniform(ByVal fontDict As Object, ByVal rangeDict As Object) As Boolean
    If fontDict Is Nothing Or rangeDict Is Nothing Then Exit Function
    If Not rangeDict.Exists("LanguageID") Or Not rangeDict.Exists("IndentLevel") Then Exit Function
    If CLng(rangeDict("LanguageID")) <= 0 Or CLng(rangeDict("IndentLevel")) < 0 Then Exit Function
    Dim propName As Variant
    For Each propName In Array("Underline", "Shadow", "Emboss")
        If fontDict.Exists(propName) Then
            If CLng(fontDict(propName)) = -2 Then Exit Function
        End If
    Next propName
    If fontDict.Exists("BaselineOffset") Then
        If CDbl(fontDict("BaselineOffset")) < -100# Or CDbl(fontDict("BaselineOffset")) > 100# Then Exit Function
    End If
    Dim colorDict As Object
    Set colorDict = fontDict("Color")
    If CLng(colorDict("Type")) = 1 Then
        If Not colorDict.Exists("RGB") Then Exit Function
        If CLng(colorDict("RGB")) < 0 Then Exit Function
    Else
        If colorDict.Exists("ObjectThemeColor") Then
            If CLng(colorDict("ObjectThemeColor")) < -1 Then Exit Function
        End If
        If colorDict.Exists("SchemeColor") Then
            If CLng(colorDict("SchemeColor")) < -1 Then Exit Function
        End If
    End If
    For Each propName In Array("Brightness", "TintAndShade")
        If colorDict.Exists(propName) Then
            If CDbl(colorDict(propName)) < -1.1 Or CDbl(colorDict(propName)) > 1.1 Then Exit Function
        End If
    Next propName
    Dim advDict As Object
    Set advDict = fontDict("Advanced")
    For Each propName In Array("Allcaps", "Smallcaps", "Caps", "DoubleStrikeThrough", "Strike", "StrikeThrough", "Subscript", "Superscript", "Equalize")
        If advDict.Exists(propName) Then
            If CLng(advDict(propName)) = -2 Then Exit Function
        End If
    Next propName
    If advDict.Exists("Kerning") Then
        If CDbl(advDict("Kerning")) < 0# Or CDbl(advDict("Kerning")) > 10000# Then Exit Function
    End If
    If advDict.Exists("Spacing") Then
        If CDbl(advDict("Spacing")) < -1000# Or CDbl(advDict("Spacing")) > 10000# Then Exit Function
    End If
    PptCapturedRunIsUniform = True
End Function

Private Sub CapturePptRunWithBisection(ByVal shape As Object, ByRef snapshot As PptTextSnapshot, ByVal runOffset As Long, ByVal runLength As Long)
    Dim runRange As Object, advRange As Object, fontDict As Object, rangeDict As Object
    Dim errNum As Long, errDesc As String
    On Error Resume Next
    Set runRange = snapshot.FullRange.Characters(snapshot.Start + runOffset, runLength)
    Set advRange = shape.TextFrame2.TextRange.Characters(snapshot.Start + runOffset, runLength)
    If Err.Number = 0 Then RequireNoPptActions runRange
    If Err.Number = 0 Then Set fontDict = CapturePptFont(runRange.Font, advRange.Font)
    If Err.Number = 0 Then Set rangeDict = CapturePptFormat(runRange, Array("LanguageID", "IndentLevel"))
    errNum = Err.Number
    errDesc = Err.Description
    Err.Clear
    On Error GoTo 0
    Set runRange = Nothing
    Set advRange = Nothing

    If errNum = 0 Then
        If runLength = 1 Or PptCapturedRunIsUniform(fontDict, rangeDict) Then
            fontDict("Offset") = runOffset
            fontDict("Length") = runLength
            Set fontDict("Range") = rangeDict
            snapshot.Fonts.Add fontDict
            Exit Sub
        End If
    ElseIf runLength = 1 Then
        Err.Raise errNum, , errDesc
    End If

    Dim halfLen As Long
    halfLen = runLength \ 2
    CapturePptRunWithBisection shape, snapshot, runOffset, halfLen
    CapturePptRunWithBisection shape, snapshot, runOffset + halfLen, runLength - halfLen
End Sub

Private Sub DeletePptText(ByRef snapshot As PptTextSnapshot)
    Set snapshot.FullRange = snapshot.OwnerShape.TextFrame.TextRange
    If snapshot.FullRange.Text <> snapshot.SourceText Then Err.Raise vbObjectError + 144, , "The source text changed before replacement."
    ' Use Text = "" instead of Delete so PowerPoint Smart Cut does not collapse adjacent spaces.
    snapshot.FullRange.Characters(snapshot.Start, Len(snapshot.RawText)).Text = ""
    Set snapshot.FullRange = snapshot.OwnerShape.TextFrame.TextRange
    Dim expected As String
    expected = Left$(snapshot.SourceText, snapshot.Start - 1) & Mid$(snapshot.SourceText, snapshot.Start + Len(snapshot.RawText))
    If snapshot.FullRange.Text <> expected Then Err.Raise vbObjectError + 144, , "The source text was not removed completely."
End Sub

Private Function RestorePptText(ByRef snapshot As PptTextSnapshot) As Boolean
    On Error GoTo Unavailable
    Set snapshot.FullRange = snapshot.OwnerShape.TextFrame.TextRange
    Dim current As String, prefix As String, suffix As String, changedLength As Long
    current = snapshot.FullRange.Text
    prefix = Left$(snapshot.SourceText, snapshot.Start - 1)
    suffix = Mid$(snapshot.SourceText, snapshot.Start + Len(snapshot.RawText))
    If current <> snapshot.SourceText Then
        If Left$(current, Len(prefix)) <> prefix Or Right$(current, Len(suffix)) <> suffix Then Exit Function
        changedLength = Len(current) - Len(prefix) - Len(suffix)
        If changedLength < 0 Then Exit Function
        If changedLength > 0 Then
            snapshot.FullRange.Characters(snapshot.Start, changedLength).Text = snapshot.RawText
        ElseIf snapshot.Start > Len(current) Then
            snapshot.FullRange.InsertAfter snapshot.RawText
        Else
            snapshot.FullRange.Characters(snapshot.Start, 1).InsertBefore snapshot.RawText
        End If
    End If
    Set snapshot.FullRange = snapshot.OwnerShape.TextFrame.TextRange
    Dim index As Long, paragraph As Object, character As Object, fontEntry As Object, runOffset As Long, runLength As Long
    For index = 1 To snapshot.Fonts.Count
        Set fontEntry = snapshot.Fonts(index)
        If fontEntry.Exists("Offset") And fontEntry.Exists("Length") Then
            runOffset = fontEntry("Offset")
            runLength = fontEntry("Length")
        Else
            runOffset = index - 1
            runLength = 1
        End If
        Set character = snapshot.FullRange.Characters(snapshot.Start + runOffset, runLength)
        RestorePptFont character.Font, fontEntry, snapshot.OwnerShape.TextFrame2.TextRange.Characters(snapshot.Start + runOffset, runLength).Font
        RestorePptFormat character, fontEntry("Range")
    Next index
    For Each paragraph In snapshot.Paragraphs
        Set character = snapshot.FullRange.Characters(snapshot.Start + paragraph("Offset"), 1)
        RestorePptFormat character.ParagraphFormat, paragraph("Format")
        RestorePptFormat character.ParagraphFormat.Bullet, paragraph("Bullet")
    Next paragraph
    If snapshot.FullRange.Text <> snapshot.SourceText Then Exit Function
    For index = 1 To snapshot.Fonts.Count
        Set fontEntry = snapshot.Fonts(index)
        If fontEntry.Exists("Offset") And fontEntry.Exists("Length") Then
            runOffset = fontEntry("Offset")
            runLength = fontEntry("Length")
        Else
            runOffset = index - 1
            runLength = 1
        End If
        Set character = snapshot.FullRange.Characters(snapshot.Start + runOffset, runLength)
        If Not PptFormatMatches(character, fontEntry("Range")) Then Exit Function
        If Not PptFormatMatches(character.Font, fontEntry) Then Exit Function
        If Not PptColorMatches(character.Font.Color, fontEntry("Color")) Then Exit Function
        If Not PptFormatMatches(snapshot.OwnerShape.TextFrame2.TextRange.Characters(snapshot.Start + runOffset, runLength).Font, fontEntry("Advanced")) Then Exit Function
    Next index
    For Each paragraph In snapshot.Paragraphs
        Set character = snapshot.FullRange.Characters(snapshot.Start + paragraph("Offset"), 1)
        If Not PptFormatMatches(character.ParagraphFormat, paragraph("Format")) Then Exit Function
        If Not PptFormatMatches(character.ParagraphFormat.Bullet, paragraph("Bullet")) Then Exit Function
    Next paragraph
    RestorePptText = True
Unavailable:
End Function

Private Sub ReleasePptText(ByRef snapshot As PptTextSnapshot)
    Set snapshot.OwnerShape = Nothing
    Set snapshot.FullRange = Nothing
    Set snapshot.Fonts = Nothing
    Set snapshot.Paragraphs = Nothing
    snapshot.SourceText = ""
    snapshot.RawText = ""
End Sub

Private Function RecoveryValueJson(ByVal value As Variant) As String
    Dim result As String, key As Variant, index As Long
    If IsObject(value) Then
        If TypeName(value) = "Collection" Then
            result = "["
            For index = 1 To value.Count
                If index > 1 Then result = result & ","
                result = result & RecoveryValueJson(value(index))
            Next index
            RecoveryValueJson = result & "]"
        Else
            result = "{"
            For Each key In value.Keys
                If Len(result) > 1 Then result = result & ","
                result = result & JsonEscape(CStr(key)) & ":" & RecoveryValueJson(value(key))
            Next key
            RecoveryValueJson = result & "}"
        End If
    ElseIf VarType(value) = vbString Then
        RecoveryValueJson = JsonEscape(CStr(value))
    ElseIf VarType(value) = vbBoolean Then
        If value Then RecoveryValueJson = "true" Else RecoveryValueJson = "false"
    ElseIf IsNumeric(value) Then
        RecoveryValueJson = Replace$(CStr(value), ",", ".")
    Else
        RecoveryValueJson = "null"
    End If
End Function

Private Function SavePptSourceRecovery(ByVal source As Object) As String
    On Error GoTo Unavailable
    Dim payload As String
    payload = "{""shape_id"":" & CStr(source("Id")) & ",""source_text"":" & JsonEscape(CStr(source("Text"))) & _
        ",""alternative_text"":" & JsonEscape(CStr(source("AlternativeText"))) & ",""metadata"":" & JsonEscape(CStr(source("Metadata"))) & "}"
    SavePptSourceRecovery = SaveRecoveryPayload(payload, ".json")
    Exit Function
Unavailable:
    SavePptSourceRecovery = " Keep this presentation open and save a separate copy for inspection."
End Function

Private Function SavePptRecovery(ByRef snapshot As PptTextSnapshot) As String
    On Error GoTo Unavailable
    Dim payload As String
    payload = "{""source_text"":" & JsonEscape(snapshot.SourceText) & ",""raw_text"":" & JsonEscape(snapshot.RawText) & _
        ",""start"":" & CStr(snapshot.Start) & ",""fonts"":" & RecoveryValueJson(snapshot.Fonts) & _
        ",""paragraphs"":" & RecoveryValueJson(snapshot.Paragraphs) & "}"
    SavePptRecovery = SaveRecoveryPayload(payload, ".json")
    Exit Function
Unavailable:
    SavePptRecovery = SaveRecoveryPayload(snapshot.SourceText, ".txt")
End Function

Private Function SaveRecoveryPayload(ByRef payload As String, ByVal extension As String) As String
    ' Deliberate recovery output belongs to the user; never include it in diagnostics.
    On Error GoTo Unavailable
    Dim files As Object, stream As Object, recoveryPath As String
    Set files = CreateObject("Scripting.FileSystemObject")
    recoveryPath = files.BuildPath(files.GetSpecialFolder(2), "EqnTide-recovery-" & files.GetTempName & extension)
    Set stream = CreateObject("ADODB.Stream")
    stream.Type = 2
    stream.Charset = "utf-8"
    stream.Open
    stream.WriteText payload
    stream.SaveToFile recoveryPath, 1
    stream.Close
    SaveRecoveryPayload = " Recovery source saved to: " & recoveryPath & ". Keep this file until recovery is verified, then delete it."
    Exit Function
Unavailable:
    On Error GoTo -1
    On Error Resume Next
    If Not stream Is Nothing Then
        If stream.State <> 0 Then stream.Close
    End If
    On Error GoTo 0
    SaveRecoveryPayload = " Recovery export failed. Keep this document open and save a separate copy for inspection."
End Function

Private Sub TagShapeMetadata( _
    ByVal shp As Object, _
    ByVal modeStr As String, _
    ByVal mathmlVal As String, _
    ByVal latexVal As String, _
    ByVal fontPt As Single, _
    ByVal depthPt As Single _
)
    Dim fontStr As String, depthStr As String
    fontStr = FormatSingleInvariant(fontPt)
    depthStr = FormatSingleInvariant(depthPt)

    On Error Resume Next
    shp.Tags.Add "EQNTIDE_FLAG", "1"
    shp.Tags.Add "EQNTIDE_MODE", modeStr
    shp.Tags.Add "EQNTIDE_MATHML", mathmlVal
    shp.Tags.Add "EQNTIDE_LATEX", latexVal
    shp.Tags.Add "EQNTIDE_FONT_PT", fontStr
    shp.Tags.Add "EQNTIDE_DEPTH_PT", depthStr
    shp.AlternativeText = "EqnTide:{""mode"":" & JsonEscape(modeStr) & _
                          ",""latex"":" & JsonEscape(latexVal) & _
                          ",""mathml"":" & JsonEscape(mathmlVal) & _
                          ",""font_pt"":" & fontStr & _
                          ",""depth_pt"":" & depthStr & "}"
    On Error GoTo 0
End Sub

Private Function TryReadEqnTidePictureMetadata( _
    ByVal shp As Object, _
    ByRef outMathml As String, _
    ByRef outLatex As String, _
    ByRef outFontPt As Single, _
    ByRef outDepthPt As Single, _
    ByRef outMode As String _
) As Boolean
    outMathml = ""
    outLatex = ""
    outFontPt = 18
    outDepthPt = 0
    outMode = ""
    If IsEqnTideTikzShape(shp) Then Exit Function

    Dim isEqn As Boolean
    Dim hasFontTag As Boolean
    Dim tagCount As Long
    Dim fontTagStr As String, depthTagStr As String
    tagCount = -1
    On Error Resume Next
    tagCount = shp.Tags.Count
    If tagCount <> 0 Then
        If shp.Tags("EQNTIDE_FLAG") = "1" Then isEqn = True
        outMathml = shp.Tags("EQNTIDE_MATHML")
        outLatex = shp.Tags("EQNTIDE_LATEX")
        If Len(outMathml) > 0 Or Len(outLatex) > 0 Then isEqn = True
        outMode = shp.Tags("EQNTIDE_MODE")
        fontTagStr = shp.Tags("EQNTIDE_FONT_PT")
        If Len(fontTagStr) > 0 Then
            hasFontTag = True
            outFontPt = ParseSingleInvariant(fontTagStr, 18)
        End If
        depthTagStr = shp.Tags("EQNTIDE_DEPTH_PT")
        If Len(depthTagStr) > 0 Then
            outDepthPt = ParseSingleInvariant(depthTagStr, 0)
        End If
    End If

    If Not isEqn Or Len(outMathml) = 0 Or Len(outLatex) = 0 Or Len(outMode) = 0 Or Not hasFontTag Then
        Dim alt As String
        alt = shp.AlternativeText
        If Left$(alt, 8) = "EqnTide:" Or Left$(alt, 8) = "EQNTIDE:" Then
            isEqn = True
            Dim jsonPart As String
            jsonPart = Mid$(alt, 9)
            If Len(outMathml) = 0 Then outMathml = ExtractJsonField(jsonPart, "mathml")
            If Len(outLatex) = 0 Then outLatex = ExtractJsonField(jsonPart, "latex")
            If Len(outMode) = 0 Then outMode = ExtractJsonField(jsonPart, "mode")
            If Not hasFontTag Then outFontPt = ParseSingleInvariant(ExtractJsonField(jsonPart, "font_pt"), 18)
            If Len(depthTagStr) = 0 And outDepthPt = 0 Then outDepthPt = ParseSingleInvariant(ExtractJsonField(jsonPart, "depth_pt"), 0)
        ElseIf alt = "EqnTide equation" Then
            isEqn = True
        End If
    End If
    On Error GoTo 0

    If outFontPt < 6 Or outFontPt > 200 Then outFontPt = 18
    TryReadEqnTidePictureMetadata = isEqn
End Function

Private Function IsShapeTextEmpty(ByVal shp As Object) As Boolean
    If shp Is Nothing Then Exit Function
    On Error Resume Next
    Dim zones As Object
    Set zones = shp.TextFrame2.TextRange.MathZones
    If Not zones Is Nothing Then
        If zones.Count > 0 Then Exit Function
    End If
    Dim clean As String
    clean = shp.TextFrame.TextRange.Text
    clean = Replace$(clean, vbCr, "")
    clean = Replace$(clean, vbLf, "")
    clean = Replace$(clean, Chr$(11), "")
    clean = Trim$(clean)
    IsShapeTextEmpty = (Len(clean) = 0)
    On Error GoTo 0
End Function

Private Sub DeleteShapeIfEmptyText(ByVal shp As Object)
    If IsShapeTextEmpty(shp) Then
        On Error Resume Next
        shp.Delete
        On Error GoTo 0
    End If
End Sub

' =========================================================================
' MathZone Readback & Replacement Helpers
' =========================================================================

Private Function FindMathZoneAtTextRange(ByVal parentShape As Object, ByVal selTr As Object) As Object
    On Error Resume Next
    Dim zones As Object
    Set zones = parentShape.TextFrame2.TextRange.MathZones
    If zones Is Nothing Then Exit Function
    If zones.Count = 0 Then Exit Function

    Dim selStart As Long, selEnd As Long
    selStart = selTr.Start
    selEnd = selStart + selTr.Length

    Dim idx As Long, mz As Object, mzStart As Long, mzEnd As Long
    For idx = 1 To zones.Count
        Set mz = parentShape.TextFrame2.TextRange.MathZones(idx, 1)
        mzStart = mz.Start
        mzEnd = mzStart + mz.Length
        If selTr.Length = 0 Then
            If selStart >= mzStart And selStart <= mzEnd Then
                Set FindMathZoneAtTextRange = mz
                Exit Function
            End If
        Else
            If mzEnd > selStart And mzStart < selEnd Then
                Set FindMathZoneAtTextRange = mz
                Exit Function
            End If
        End If
    Next idx
    On Error GoTo 0
End Function

Private Function ResolvePptMatchRange(ByVal fullTr As Object, ByVal expected As String, ByVal guessStart As Long, ByVal minStart As Long) As Object
    Dim matchLen As Long, maxLen As Long
    matchLen = Len(expected)
    maxLen = fullTr.Length
    If matchLen = 0 Or maxLen < matchLen Then Exit Function

    Dim probe As Object
    If guessStart >= minStart And guessStart + matchLen - 1 <= maxLen Then
        Set probe = fullTr.Characters(guessStart, matchLen)
        If probe.Text = expected Then
            Set ResolvePptMatchRange = probe
            Exit Function
        End If
    End If

    Dim pos As Long
    For pos = minStart To maxLen - matchLen + 1
        Set probe = fullTr.Characters(pos, matchLen)
        If probe.Text = expected Then
            Set ResolvePptMatchRange = probe
            Exit Function
        End If
    Next pos
End Function

' =========================================================================
' Bridge Token Auth, Target Sync, HTTP Client & JSON Helpers
' =========================================================================

Private Sub NotifyEqnTide(ByVal code As String, ByVal level As String, ByVal message As String, Optional ByVal detail As String = "", Optional ByVal foundCount As Long = -1, Optional ByVal convertedCount As Long = -1, Optional ByVal skippedCount As Long = -1, Optional ByVal operation As String = "", Optional ByVal actionId As String = "", Optional ByVal allowBridge As Boolean = True)
    On Error GoTo Fallback
    If allowBridge Then
        Dim token As String
        token = ReadBridgeToken()
        If Len(token) > 0 Then
            Dim payload As String
            payload = "{""source_app"":" & JsonEscape(SOURCE_APP) & _
                ",""code"":" & JsonEscape(code) & ",""level"":" & JsonEscape(level) & _
                ",""message"":" & JsonEscape(message)
            If Len(actionId) > 0 Then payload = payload & ",""action_id"":" & JsonEscape(actionId)
            If Len(operation) > 0 Then payload = payload & ",""operation"":" & JsonEscape(operation)
            If Len(detail) > 0 Then payload = payload & ",""detail"":" & JsonEscape(detail)
            If foundCount >= 0 Then
                payload = payload & ",""stats"":{""found"":" & CStr(foundCount) & _
                    ",""converted"":" & CStr(convertedCount) & ",""skipped"":" & CStr(skippedCount) & "}"
            End If
            payload = payload & "}"

            Dim http As Object
            Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
            http.setTimeouts 250, 250, 400, 600
            http.Open "POST", BRIDGE_ROOT & "/dialog/notify", False
            http.setRequestHeader "Content-Type", "application/json"
            http.setRequestHeader "X-EqnTide-Token", token
            http.send payload
            If http.Status = 202 Or http.Status = 200 Then Exit Sub
        End If
    End If
Fallback:
    On Error GoTo -1
    On Error GoTo 0
    Dim fallbackText As String, icon As VbMsgBoxStyle
    Dim lang As String, localizedMsg As String
    Dim foundLabel As String, convertedLabel As String, skippedLabel As String
    lang = ActiveRibbonLanguage()
    localizedMsg = LookupAddinText(lang, "dialog." & code)
    If Len(localizedMsg) = 0 Then localizedMsg = message
    fallbackText = localizedMsg
    If foundCount >= 0 Then
        foundLabel = LookupAddinText(lang, "dialog.found")
        convertedLabel = LookupAddinText(lang, "dialog.converted")
        skippedLabel = LookupAddinText(lang, "dialog.skipped")
        If Len(foundLabel) = 0 Then foundLabel = "Found"
        If Len(convertedLabel) = 0 Then convertedLabel = "Converted"
        If Len(skippedLabel) = 0 Then skippedLabel = "Skipped / Errors"
        fallbackText = fallbackText & vbCrLf & vbCrLf & foundLabel & ": " & foundCount & vbCrLf & _
            convertedLabel & ": " & convertedCount & vbCrLf & skippedLabel & ": " & skippedCount
    End If
    If Len(detail) > 0 Then fallbackText = fallbackText & vbCrLf & vbCrLf & detail
    Select Case level
        Case "warning": icon = vbExclamation
        Case "error": icon = vbCritical
        Case Else: icon = vbInformation
    End Select
    ShowUnicodeMsgBox fallbackText, icon, "EqnTide"
End Sub

Private Sub ShowUnicodeMsgBox(ByVal text As String, ByVal style As Long, ByVal caption As String)
    On Error GoTo FallbackMsgBox
    MessageBoxW GetActiveWindow(), StrPtr(text), StrPtr(caption), style
    Exit Sub
FallbackMsgBox:
    MsgBox text, style, caption
End Sub

Private Function ReadUiLanguage() As String
    ReadUiLanguage = "en"
    On Error GoTo LanguageError
    Dim shell As Object, fso As Object, languagePath As String, stream As Object
    Dim lang As String
    Set shell = CreateObject("WScript.Shell")
    languagePath = shell.ExpandEnvironmentStrings("%LOCALAPPDATA%") & "\eqntide\EqnTide\data\ui.language"
    Set fso = CreateObject("Scripting.FileSystemObject")
    If fso.FileExists(languagePath) Then
        Set stream = fso.OpenTextFile(languagePath, 1, False)
        If Not stream.AtEndOfStream Then
            lang = LCase$(Trim$(Replace$(Replace$(stream.ReadAll, vbCr, ""), vbLf, "")))
        End If
        stream.Close
        Select Case lang
            Case "en", "vi", "ru": ReadUiLanguage = lang
        End Select
    End If
    Exit Function
LanguageError:
    On Error Resume Next
    If Not stream Is Nothing Then stream.Close
    ReadUiLanguage = "en"
End Function

Private Function ReadBridgeToken() As String
    If Len(m_CachedBridgeToken) > 0 Then
        ReadBridgeToken = m_CachedBridgeToken
        Exit Function
    End If
    On Error GoTo TokenError
    Dim shell As Object, fso As Object, tokenPath As String, ts As Object
    Set shell = CreateObject("WScript.Shell")
    tokenPath = shell.ExpandEnvironmentStrings("%LOCALAPPDATA%") & "\eqntide\EqnTide\data\bridge.token"
    Set fso = CreateObject("Scripting.FileSystemObject")
    If fso.FileExists(tokenPath) Then
        Set ts = fso.OpenTextFile(tokenPath, 1, False)
        If Not ts.AtEndOfStream Then
            m_CachedBridgeToken = Trim$(Replace$(Replace$(ts.ReadAll, vbCr, ""), vbLf, ""))
        End If
        ts.Close
    End If
    ReadBridgeToken = m_CachedBridgeToken
    Exit Function
TokenError:
    ReadBridgeToken = ""
End Function

Private Function WaitForBridgeReady(ByVal maxAttempts As Long) As Boolean
    Dim attempt As Long, http As Object, ready As Boolean
    For attempt = 1 To maxAttempts
        ready = False
        On Error Resume Next
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "GET", BRIDGE_ROOT & "/target", False
        SetBridgeTokenHeader http
        http.send
        If Err.Number = 0 Then ready = (http.Status = 200)
        If Not ready Then m_CachedBridgeToken = ""
        Err.Clear
        On Error GoTo 0
        If ready Then
            WaitForBridgeReady = True
            Exit Function
        End If
        DoEvents
        ValidateNativeActionOwner
        SleepMs 150
    Next attempt
End Function

Private Function SendBridgePostJson( _
    ByVal endpointPath As String, _
    ByRef payload As String, _
    ByVal showHttpErrors As Boolean, _
    ByVal showConnectErrors As Boolean, _
    ByRef respText As String, _
    ByRef errKind As Long, _
    ByRef errMsg As String _
) As Boolean
    errKind = BRIDGE_ERR_NONE
    errMsg = ""
    respText = ""

    Dim targetUrl As String
    targetUrl = BRIDGE_ROOT & endpointPath
    Dim attempt As Long, launchedBridge As Boolean, hadConnectErr As Boolean
    launchedBridge = False
    For attempt = 1 To 3
        hadConnectErr = False
        On Error GoTo HttpError
        If m_SnippetHttp Is Nothing Then
            Set m_SnippetHttp = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        End If
        m_SnippetHttp.setTimeouts 2000, 2000, 5000, 30000
        m_SnippetHttp.Open "POST", targetUrl, False
        m_SnippetHttp.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader m_SnippetHttp
        m_SnippetHttp.send payload

        If m_SnippetHttp.Status = 200 Then
            respText = m_SnippetHttp.responseText
            SendBridgePostJson = True
        ElseIf (m_SnippetHttp.Status = 401 Or m_SnippetHttp.Status = 403) And attempt < 3 Then
            m_CachedBridgeToken = ""
            Set m_SnippetHttp = Nothing
            GoTo RetryNext
        Else
            If m_SnippetHttp.Status = 401 Or m_SnippetHttp.Status = 403 Then m_CachedBridgeToken = ""
            errKind = BRIDGE_ERR_HTTP
            errMsg = "Bridge Server returned HTTP " & m_SnippetHttp.Status & ": " & m_SnippetHttp.responseText
            If showHttpErrors Then
                NotifyEqnTide "bridge_request_failed", "error", "EqnTide bridge request failed.", detail:=errMsg
            End If
        End If
        Exit Function

HttpError:
        m_CachedBridgeToken = ""
        Set m_SnippetHttp = Nothing
        hadConnectErr = True
        Resume RetryNext
RetryNext:
        If hadConnectErr Then
            If Not launchedBridge Then
                launchedBridge = True
                On Error Resume Next
                CreateObject("WScript.Shell").Run "eqntide://open", 0, False
                Err.Clear
                On Error GoTo 0
                If Not WaitForBridgeReady(25) Then Exit For
            Else
                Exit For
            End If
        End If
    Next attempt

    errKind = BRIDGE_ERR_CONNECT
    errMsg = "Cannot connect to Bridge Server at " & targetUrl
    If showConnectErrors Then
        NotifyEqnTide "bridge_unavailable", "error", _
            "EqnTide desktop is not running or could not be reached. Launch EqnTide and try again.", detail:=errMsg, allowBridge:=False
    End If
End Function

Private Sub ResolvePptLatexContext( _
    ByVal fullTr As Object, _
    ByVal scopeTr As Object, _
    ByRef scopeText As String, _
    ByRef analyzeText As String, _
    ByRef selectionStartUtf16 As Long, _
    ByRef selectionEndUtf16 As Long _
)
    analyzeText = scopeText
    selectionStartUtf16 = -1
    selectionEndUtf16 = -1
    If fullTr Is Nothing Or scopeTr Is Nothing Or Len(scopeText) = 0 Then Exit Sub
    If scopeTr.Start <= fullTr.Start And scopeTr.Length >= fullTr.Length Then Exit Sub

    Dim fullText As String
    On Error Resume Next
    fullText = fullTr.Text
    If Err.Number <> 0 Then
        Err.Clear
        Exit Sub
    End If

    If Len(fullText) > MAX_TIKZ_STORY_CONTEXT_CHARS Then Exit Sub
    If InStr(1, fullText, "\begin{tikzpicture}", vbBinaryCompare) = 0 Then Exit Sub

    Dim winStart As Long
    winStart = scopeTr.Start - fullTr.Start
    If winStart < 0 Then Exit Sub
    If winStart > 0 Then
        Dim prefixText As String
        prefixText = fullTr.Characters(1, winStart).Text
        If Err.Number = 0 Then
            winStart = Len(prefixText)
        Else
            Err.Clear
        End If
    End If
    Dim winEnd As Long
    winEnd = winStart + Len(scopeText)
    If winEnd > Len(fullText) Then Exit Sub
    If StrComp(Mid$(fullText, winStart + 1, Len(scopeText)), scopeText, vbBinaryCompare) <> 0 Then Exit Sub

    analyzeText = fullText
    selectionStartUtf16 = winStart
    selectionEndUtf16 = winEnd
End Sub

Private Function CallAnalyzeLatex( _
    ByRef text As String, _
    ByVal mode As String, _
    ByVal caretUtf16 As Long, _
    ByRef matches() As LatexMatchSpan, _
    ByRef matchCount As Long, _
    ByRef enclosingIndex As Long, _
    ByRef isBareLatex As Boolean, _
    ByRef errKind As Long, _
    ByRef errMsg As String, _
    Optional ByVal showConnectErrors As Boolean = True, _
    Optional ByVal selectionStartUtf16 As Long = -1, _
    Optional ByVal selectionEndUtf16 As Long = -1 _
) As Boolean
    matchCount = 0
    enclosingIndex = -1
    isBareLatex = False

    Dim payload As String
    payload = "{""text"":" & JsonEscape(text) & ",""mode"":" & JsonEscape(mode)
    If caretUtf16 >= 0 Then
        payload = payload & ",""caret_utf16"":" & CStr(caretUtf16)
    End If
    If selectionStartUtf16 >= 0 And selectionEndUtf16 >= selectionStartUtf16 Then
        payload = payload & ",""selection_start_utf16"":" & CStr(selectionStartUtf16) & _
            ",""selection_end_utf16"":" & CStr(selectionEndUtf16)
    End If
    payload = payload & ",""max_match_len"":2000}"

    Dim respText As String
    If Not SendBridgePostJson("/analyze/latex", payload, False, showConnectErrors, respText, errKind, errMsg) Then
        Exit Function
    End If
    If Not ParseAnalyzeLatexResponse(respText, matches, matchCount, enclosingIndex, isBareLatex) Then
        errKind = BRIDGE_ERR_HTTP
        errMsg = "Invalid JSON response from /analyze/latex"
        Exit Function
    End If
    CallAnalyzeLatex = True
End Function

Private Function BuildBatchItemJson( _
    ByRef itemId As String, _
    ByRef dataStr As String, _
    ByRef fromFmt As String, _
    ByRef toFmt As String, _
    ByVal fontPt As Single _
) As String
    If fontPt < 1 Or fontPt > 200 Then fontPt = 18
    Dim itemHead As String, itemTail As String
    itemHead = "{""id"":" & JsonEscape(itemId) & ",""data"":"
    itemTail = ",""from"":" & JsonEscape(fromFmt) & _
               ",""to"":" & JsonEscape(toFmt) & _
               ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
    BuildBatchItemJson = itemHead & JsonEscape(dataStr) & itemTail
End Function

Private Function CallBridgeSnippets( _
    ByVal actionId As String, _
    ByVal operation As String, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByRef results() As BatchSnippetResultItem, _
    ByRef resultCount As Long, _
    ByRef errKind As Long, _
    ByRef errMsg As String _
) As Boolean
    resultCount = 0
    If chunkCount <= 0 Then Exit Function

    Dim sendItems() As String
    ReDim sendItems(0 To chunkCount - 1)
    Dim idx As Long
    For idx = 0 To chunkCount - 1
        sendItems(idx) = chunkItems(idx)
        chunkItems(idx) = ""
    Next idx

    Dim payload As String
    payload = "{""action_id"":" & JsonEscape(actionId) & _
              ",""source_app"":" & JsonEscape(SOURCE_APP) & _
              ",""operation"":" & JsonEscape(operation) & _
              ",""items"":[" & Join(sendItems, ",") & "]}"

    Dim respText As String
    If Not SendBridgePostJson("/convert/snippets", payload, False, True, respText, errKind, errMsg) Then
        Exit Function
    End If
    If Not ParseBatchConvertResponse(respText, results, resultCount) Then
        errKind = BRIDGE_ERR_HTTP
        errMsg = "Invalid JSON response from /convert/snippets"
        Exit Function
    End If
    If Not OrderBatchResults(sendItems, chunkCount, results, resultCount) Then
        CleanupBatchResultFiles results, 0, resultCount
        errKind = BRIDGE_ERR_HTTP
        errMsg = "Missing, duplicate or unexpected batch result IDs."
        Exit Function
    End If
    CallBridgeSnippets = True
End Function

Private Sub CleanupBatchResultFiles(ByRef results() As BatchSnippetResultItem, ByVal startIndex As Long, ByVal resultCount As Long)
    Dim idx As Long
    For idx = startIndex To resultCount - 1
        DeleteTempFileQuietly results(idx).EmfPath
        DeleteTempFileQuietly results(idx).PngPath
        DeleteTempFileQuietly results(idx).PptxPath
    Next idx
End Sub

Private Function CallBridgeSnippet( _
    ByRef dataStr As String, _
    ByVal fromFmt As String, _
    ByVal toFmt As String, _
    ByVal fontPt As Single, _
    ByVal showHttpErrors As Boolean, _
    ByRef errKind As Long, _
    ByRef errMsg As String, _
    Optional ByVal actionId As String = "", _
    Optional ByVal operation As String = "" _
) As String
    Dim payload As String
    payload = "{""data"":" & JsonEscape(dataStr) & _
              ",""from"":" & JsonEscape(fromFmt) & _
              ",""to"":" & JsonEscape(toFmt) & _
              ",""font_pt"":" & FormatSingleInvariant(fontPt) & _
              ",""source_app"":" & JsonEscape(SOURCE_APP)
    If Len(actionId) > 0 Then payload = payload & ",""action_id"":" & JsonEscape(actionId)
    If Len(operation) > 0 Then payload = payload & ",""operation"":" & JsonEscape(operation)
    payload = payload & "}"

    Dim respText As String
    If SendBridgePostJson("/convert/snippet", payload, showHttpErrors, True, respText, errKind, errMsg) Then
        CallBridgeSnippet = respText
    End If
End Function

Private Sub DeleteTempFileQuietly(ByVal filePath As String)
    If Len(filePath) = 0 Then Exit Sub
    On Error Resume Next
    Dim fso As Object
    Set fso = GetPptFso()
    If fso.FileExists(filePath) Then fso.DeleteFile filePath, True
    On Error GoTo 0
End Sub


Public Sub InsertTikzMacro()
    If Not BeginNativeAction() Then Exit Sub
    On Error GoTo Failed
    RunPptTikzEditor GetActiveSlide(), Nothing
    EndNativeAction
    Exit Sub
Failed:
    NotifyEqnTide "tikz_insert_failed", "error", "TikZ insertion failed.", detail:=Err.Description
    EndNativeAction
End Sub

Public Sub EditTikzMacro()
    If Not BeginNativeAction() Then Exit Sub
    Dim sel As Object, shp As Object
    On Error Resume Next
    Set sel = ActiveWindow.Selection
    Err.Clear
    On Error GoTo Failed
    If Not sel Is Nothing Then
        If sel.Type = ppSelectionShapes Then
            If sel.ShapeRange.Count = 1 Then Set shp = sel.ShapeRange.Item(1)
        End If
    End If
    If Not shp Is Nothing Then
        If IsEqnTideTikzShape(shp) Then
            RunPptTikzEditor GetActiveSlide(), shp
            GoTo Cleanup
        End If
    End If
    NotifyEqnTide "edit_select_single_tikz", "info", "Select a single TikZ image to edit. To convert TikZ source text, use Toggle TikZ."
Cleanup:
    EndNativeAction
    Exit Sub
Failed:
    NotifyEqnTide "tikz_edit_failed", "error", "The TikZ editor action failed.", detail:=Err.Description
    Resume Cleanup
End Sub

Private Sub RunPptTikzEditor(ByVal slide As Object, ByVal shp As Object)
    Dim actionId As String, operation As String, sessionId As String
    Dim inputData As String, inputFormat As String
    Dim editorSource As Object, diagram As TikzRenderResult, picture As Object, widthPt As Single
    On Error GoTo Failed
    If slide Is Nothing Then Err.Raise TIKZ_ERROR, , "Open a presentation slide before inserting TikZ."
    actionId = NewActionId(SOURCE_APP)
    operation = "insert"
    inputFormat = "tikz"
    If Not shp Is Nothing Then
        RequireReplaceablePptShape slide, shp
        operation = "edit"
        inputData = ReadPptTikzTag(shp)
        inputFormat = "tikz_tag"
        Set editorSource = CapturePptSource(shp)
        widthPt = shp.Width
    Else
        widthPt = ActivePresentation.PageSetup.SlideWidth / 3
    End If
    sessionId = OpenTikzSession(operation, inputData, inputFormat, actionId, widthPt)
    If WaitForTikzResult(sessionId, diagram) Then
        If Not editorSource Is Nothing Then ValidatePptSource editorSource, slide
        Set picture = InsertPptTikzPicture(slide, diagram, shp)
        AcknowledgeBridgeSession sessionId
        On Error Resume Next
        Dim currentSlide As Object
        Set currentSlide = GetActiveSlide()
        If currentSlide Is slide Then picture.Select
    End If
    Exit Sub
Failed:
    Dim detail As String
    detail = Err.Description
    CancelTikzSession sessionId
    NotifyEqnTide "tikz_edit_failed", "error", "The TikZ editor action failed.", detail:=detail, operation:=operation, actionId:=actionId
End Sub

Private Function IsEqnTideTikzShape(ByVal shp As Object) As Boolean
    If shp.Type <> msoPicture And shp.Type <> msoLinkedPicture Then Exit Function
    On Error Resume Next
    If shp.Tags("EQNTIDE_TIKZ_FLAG") = "1" Then
        IsEqnTideTikzShape = True
    Else
        IsEqnTideTikzShape = (Left$(shp.AlternativeText, 12) = "EqnTideTikZ:")
    End If
End Function

Private Function ReadPptTikzTag(ByVal shp As Object) As String
    Dim tagged As String, alternative As String
    On Error Resume Next
    tagged = shp.Tags("EQNTIDE_TIKZ_TAG")
    alternative = shp.AlternativeText
    On Error GoTo 0
    ' PowerPoint can uppercase tag values. Alternative text preserves the JSON and source case.
    If IsTikzTag(alternative) Then
        ReadPptTikzTag = alternative
    ElseIf IsTikzTag(tagged) Then
        ReadPptTikzTag = tagged
    Else
        Err.Raise TIKZ_ERROR, , "The selected TikZ picture has no readable metadata."
    End If
End Function

Private Function InsertPptTikzPicture(ByVal slide As Object, ByRef diagram As TikzRenderResult, _
    ByVal sourceShape As Object, Optional ByVal sourceText As Object = Nothing) As Object
    ValidateNativeActionOwner
    If Not (slide.Parent Is m_ActionOwner) Then Err.Raise NATIVE_SOURCE_CONFLICT, , "The TikZ target slide changed."
    Dim leftPt As Single, topPt As Single, originalCount As Long
    Dim picture As Object, source As Object, snapshot As PptTextSnapshot, deletingText As Boolean
    Dim tikzTag As String
    tikzTag = diagram.Tag
    If Not sourceShape Is Nothing Then
        RequireReplaceablePptShape slide, sourceShape
        Set source = CapturePptSource(sourceShape)
    End If
    If Not sourceText Is Nothing Then
        CapturePptText sourceShape, sourceText, snapshot
        ResolveTextRangeCoords sourceText, sourceShape, leftPt, topPt
    ElseIf Not sourceShape Is Nothing Then
        leftPt = sourceShape.Left
        topPt = sourceShape.Top
    Else
        ResolveSlideCenterCoords diagram.WidthPt, diagram.HeightPt, leftPt, topPt
    End If
    originalCount = slide.Shapes.Count
    On Error GoTo Failed
    Set picture = TryAddPptPicture(slide, diagram.PngPath, leftPt, topPt, diagram.WidthPt, diagram.HeightPt)
    If picture Is Nothing Then Err.Raise TIKZ_ERROR, , "PowerPoint could not insert the TikZ PNG."
    TagPptTikzPicture picture, tikzTag
    If sourceText Is Nothing And Not sourceShape Is Nothing Then
        PreparePptLayer slide, picture, sourceShape
        picture.Left = leftPt
        picture.Top = topPt
    End If
    If Abs(picture.Width - diagram.WidthPt) > 1# Or Abs(picture.Height - diagram.HeightPt) > 1# Or _
        Abs(picture.Left - leftPt) > 1# Or Abs(picture.Top - topPt) > 1# Then
        Err.Raise TIKZ_ERROR, , "PowerPoint could not verify the TikZ picture's size or position."
    End If
    If Not source Is Nothing Then ValidatePptSource source, slide
    If Not sourceText Is Nothing Then
        deletingText = True
        DeletePptText snapshot
    ElseIf Not sourceShape Is Nothing Then
        CommitPptSourceRemoval slide, sourceShape, picture, originalCount
    End If
    Set InsertPptTikzPicture = picture
    ReleasePptText snapshot
    Exit Function
Failed:
    Dim errorNumber As Long, errorText As String, restored As Boolean, cleaned As Boolean, recovery As String
    errorNumber = Err.Number
    errorText = Err.Description
    restored = True
    If deletingText Then restored = RestorePptText(snapshot)
    If errorNumber <> PPT_RECOVERY_REQUIRED Then
        If picture Is Nothing Then
            cleaned = CleanPptPreparedShapes(slide, originalCount)
        Else
            cleaned = RemovePptStage(slide, picture)
        End If
    End If
    If Not restored Then
        recovery = SavePptRecovery(snapshot)
    ElseIf Not cleaned And Not source Is Nothing Then
        recovery = SavePptSourceRecovery(source)
    End If
    ReleasePptText snapshot
    If Not restored Or Not cleaned Then Err.Raise PPT_RECOVERY_REQUIRED, , "TikZ replacement requires recovery. " & errorText & recovery
    Err.Raise errorNumber, , errorText
End Function

Private Sub TagPptTikzPicture(ByVal shp As Object, ByVal tikzTag As String)
    shp.Tags.Add "EQNTIDE_TIKZ_FLAG", "1"
    shp.Tags.Add "EQNTIDE_TIKZ_TAG", tikzTag
    shp.AlternativeText = tikzTag
    If shp.Tags("EQNTIDE_TIKZ_FLAG") <> "1" Or shp.AlternativeText <> tikzTag Then
        Err.Raise TIKZ_ERROR, , "PowerPoint could not verify the TikZ picture metadata."
    End If
End Sub

Public Sub ToggleTikzMacro()
    If Not BeginNativeAction() Then Exit Sub
    Dim actionId As String, found As Long, converted As Long, detail As String
    Dim slide As Object, sel As Object, shp As Object, selText As Object, shapes As Collection
    On Error GoTo Failed
    actionId = NewActionId(SOURCE_APP)
    Set slide = GetActiveSlide()
    If slide Is Nothing Then Err.Raise TIKZ_ERROR, , "Open a presentation slide before toggling TikZ."
    Set sel = ActiveWindow.Selection
    Select Case sel.Type
        Case ppSelectionShapes
            Set shapes = New Collection
            For Each shp In sel.ShapeRange
                shapes.Add shp
            Next shp
            For Each shp In shapes
                If IsEqnTideTikzShape(shp) Then
                    found = found + 1
                    If TogglePptTikzPicture(slide, shp, detail) Then converted = converted + 1
                ElseIf shp.Type <> msoPicture And shp.Type <> msoLinkedPicture Then
                    If ShapeHasTextFrame(shp) Then
                        TogglePptTikzText slide, shp, shp.TextFrame.TextRange, False, actionId, found, converted, detail
                    End If
                End If
            Next shp
        Case ppSelectionText
            Set selText = sel.TextRange
            Set shp = ResolveParentShape(selText)
            If Not shp Is Nothing Then
                TogglePptTikzText slide, shp, selText, (selText.Length = 0), actionId, found, converted, detail
            End If
    End Select
    ReportTikzToggle actionId, found, converted, detail
    GoTo Cleanup
Failed:
    NotifyEqnTide "tikz_toggle_failed", "error", "Toggle TikZ failed.", detail:=Err.Description, operation:="toggle_tikz", actionId:=actionId
Cleanup:
    EndNativeAction
End Sub

Private Function TogglePptTikzPicture(ByVal slide As Object, ByVal shp As Object, ByRef detail As String) As Boolean
    Dim source As Object, data As String, code As String
    Set source = CapturePptSource(shp)
    data = ReadPptTikzTag(shp)
    code = ExtractTikzCode(data, "tikz_tag")
    If Len(code) = 0 Then
        detail = "The selected TikZ picture has no readable source."
        Exit Function
    End If
    ValidatePptSource source, slide
    ReplacePptPictureWithTextbox slide, shp, code, 18
    TogglePptTikzPicture = True
End Function

Private Sub TogglePptTikzText(ByVal slide As Object, ByVal shp As Object, ByVal selectionText As Object, _
    ByVal atCaret As Boolean, ByVal actionId As String, ByRef found As Long, ByRef converted As Long, ByRef detail As String)
    Dim scope As Object, fullRange As Object, source As Object, caretUtf16 As Long
    Set scope = selectionText
    Set fullRange = shp.TextFrame.TextRange
    caretUtf16 = -1
    If atCaret Then
        Set scope = fullRange
        caretUtf16 = selectionText.Start - fullRange.Start
    End If
    Dim text As String, matches As Collection, enclosing As Long, baseStart As Long
    text = scope.Text
    If InStr(1, text, "\begin{tikzpicture", vbBinaryCompare) = 0 Then Exit Sub
    baseStart = scope.Start - fullRange.Start + 1
    Set source = CapturePptSource(shp)
    AnalyzeTikz text, caretUtf16, matches, enclosing
    ValidatePptSource source, slide

    Dim first As Long, last As Long
    first = 1
    last = matches.Count
    If atCaret Then
        If enclosing < 0 Then Exit Sub
        first = enclosing + 1
        last = first
    End If

    Dim match As Object, target As Object, equation As Object, picture As Object, idx As Long
    Dim raw As String, startAt As Long, diagram As TikzRenderResult, anyConverted As Boolean
    On Error GoTo Failed
    For idx = last To first Step -1
        found = found + 1
        Set match = matches(idx)
        raw = CStr(match("Raw"))
        startAt = baseStart + CLng(match("Start"))
        Set fullRange = shp.TextFrame.TextRange
        Set target = fullRange.Characters(startAt, Len(raw))
        If target.Text <> raw Then Err.Raise NATIVE_SOURCE_CONFLICT, , "PowerPoint could not locate the analyzed TikZ source."
        Set equation = FindMathZoneAtTextRange(shp, target)
        If equation Is Nothing Then
            If CompileTikz(CStr(match("Code")), actionId & "-" & CStr(found), diagram, detail) Then
                ValidatePptSource source, slide
                Set target = shp.TextFrame.TextRange.Characters(startAt, Len(raw))
                Set picture = InsertPptTikzPicture(slide, diagram, shp, target)
                Set source = CapturePptSource(shp)
                converted = converted + 1
                anyConverted = True
            End If
            DeleteTempFileQuietly diagram.PngPath
            diagram.PngPath = ""
        Else
            detail = "A TikZ block overlaps a native equation."
        End If
    Next idx
    If anyConverted And shp.Type = msoTextBox Then
        If Len(Trim$(Replace$(Replace$(shp.TextFrame.TextRange.Text, vbCr, ""), vbLf, ""))) = 0 Then DeleteShapeIfEmptyText shp
    End If
    Exit Sub
Failed:
    Dim errorNumber As Long, errorText As String
    errorNumber = Err.Number
    errorText = Err.Description
    DeleteTempFileQuietly diagram.PngPath
    Err.Raise errorNumber, , errorText
End Sub

Private Function PostTikzJson(ByVal endpoint As String, ByRef payload As String, ByRef response As String, _
    ByRef detail As String) As Long
    Dim errorKind As Long
    If SendBridgePostJson(endpoint, payload, False, False, response, errorKind, detail) Then
        PostTikzJson = 200
    ElseIf errorKind = BRIDGE_ERR_HTTP Then
        PostTikzJson = m_SnippetHttp.Status
        response = m_SnippetHttp.responseText
    End If
    ValidateNativeActionOwner
End Function

' BEGIN GENERATED SHARED VBA
' Generated by scripts/sync_addin_shared.py; do not edit.
Private Sub EnsureAppEvents()
    On Error Resume Next
    If m_AppEvents Is Nothing Then Set m_AppEvents = New EqnTideEvents
    If m_AppEvents.App Is Nothing Then Set m_AppEvents.App = Application
    On Error GoTo 0
End Sub

Private Function ActiveRibbonLanguage() As String
    If Len(m_RibbonLang) = 0 Then m_RibbonLang = ReadUiLanguage()
    ActiveRibbonLanguage = m_RibbonLang
End Function

Public Sub RibbonGetLabel(control As IRibbonControl, ByRef returnedVal)
    returnedVal = LookupAddinText(ActiveRibbonLanguage(), "ribbon." & control.ID & ".label")
End Sub

Public Sub RibbonGetScreentip(control As IRibbonControl, ByRef returnedVal)
    returnedVal = LookupAddinText(ActiveRibbonLanguage(), "ribbon." & control.ID & ".screentip")
End Sub

Public Sub RibbonGetSupertip(control As IRibbonControl, ByRef returnedVal)
    returnedVal = LookupAddinText(ActiveRibbonLanguage(), "ribbon." & control.ID & ".supertip")
End Sub

Public Sub RibbonInsertEquation(control As IRibbonControl)
    EnsureAppEvents
    InsertEquationMacro
End Sub

Public Sub RibbonEditEquation(control As IRibbonControl)
    EnsureAppEvents
    EditEquationMacro
End Sub

Public Sub RibbonToggleLatex(control As IRibbonControl)
    EnsureAppEvents
    ToggleLatexMacro
End Sub

Public Sub RibbonBatchConverter(control As IRibbonControl)
    EnsureAppEvents
    BatchConverterMacro
End Sub

Public Sub InsertEquationMacro()
    EditInNativeDesktop False
End Sub

Public Sub EditEquationMacro()
    EditInNativeDesktop True
End Sub

Public Sub BatchConverterMacro()
    On Error GoTo LaunchError
    CreateObject("WScript.Shell").Run "eqntide://open?tab=batch", 1, False
    Exit Sub
LaunchError:
    NotifyEqnTide "uri_handler_missing", "error", "Please install EqnTide desktop and register its URI handler.", allowBridge:=False
End Sub

Private Sub AcknowledgeBridgeSession(ByVal sessionId As String)
    If Len(sessionId) = 0 Then Exit Sub
    On Error Resume Next
    Dim ackHttp As Object
    Set ackHttp = CreateObject("MSXML2.ServerXMLHTTP.6.0")
    ackHttp.setTimeouts 500, 500, 1000, 1500
    ackHttp.Open "POST", BRIDGE_ROOT & "/session/" & sessionId & "/ack", False
    ackHttp.setRequestHeader "Content-Type", "application/json"
    SetBridgeTokenHeader ackHttp
    ackHttp.send "{}"
    On Error GoTo 0
End Sub

' Only send text with a possible LaTeX delimiter to /analyze/latex.
Private Function HasDelimitedLatexCue(ByRef text As String) As Boolean
    Dim pos As Long
    pos = InStr(1, text, "$", vbBinaryCompare)
    If pos > 0 Then
        If InStr(pos + 1, text, "$", vbBinaryCompare) > 0 Then
            HasDelimitedLatexCue = True
            Exit Function
        End If
    End If
    If InStr(1, text, "\[", vbBinaryCompare) > 0 Then
        HasDelimitedLatexCue = True
    ElseIf InStr(1, text, "\(", vbBinaryCompare) > 0 Then
        HasDelimitedLatexCue = True
    End If
End Function

Private Sub SetBridgeTokenHeader(ByVal http As Object)
    Dim token As String
    token = ReadBridgeToken()
    If Len(token) > 0 Then
        http.setRequestHeader "X-EqnTide-Token", token
    End If
End Sub

Private Function NewActionId(ByVal prefix As String) As String
    m_ActionSeq = m_ActionSeq + 1
    Randomize
    Dim tickMs As Long, randA As Long, randB As Long
    tickMs = CLng(Timer * 1000)
    randA = CLng(Rnd() * 65535)
    randB = CLng(Rnd() * 65535)
    NewActionId = prefix & "-" & Format$(Now, "yyyymmddhhnnss") & "-" & CStr(tickMs) & "-" & CStr(m_ActionSeq) & "-" & Right$("0000" & Hex$(randA), 4) & Right$("0000" & Hex$(randB), 4)
End Function

Private Function FormatSingleInvariant(ByVal num As Single) As String
    FormatSingleInvariant = Replace$(CStr(num), ",", ".")
End Function

Private Function ParseSingleInvariant(ByVal strVal As String, ByVal fallback As Single) As Single
    ParseSingleInvariant = fallback
    Dim clean As String
    clean = Trim$(strVal)
    If Len(clean) = 0 Then Exit Function
    On Error Resume Next
    ParseSingleInvariant = CSng(Val(Replace$(clean, ",", ".")))
    If Err.Number <> 0 Then ParseSingleInvariant = fallback
    On Error GoTo 0
End Function

Private Sub ReportClientError( _
    ByVal actionId As String, _
    ByVal sessionId As String, _
    ByVal operation As String, _
    ByVal stage As String, _
    ByVal message As String, _
    Optional ByVal contextPreview As String = "" _
)
    On Error Resume Next
    Dim cleanMsg As String
    cleanMsg = Left$(Trim$(message), 2000)
    If Len(cleanMsg) = 0 Then cleanMsg = "Unknown VBA error"
    Dim cleanOp As String
    cleanOp = Trim$(operation)
    If Len(cleanOp) = 0 Then cleanOp = "unknown"
    Dim cleanStage As String
    cleanStage = Trim$(stage)
    If Len(cleanStage) = 0 Then cleanStage = "unknown"

    Dim payload As String
    payload = "{"
    If Len(actionId) > 0 Then payload = payload & """action_id"":" & JsonEscape(actionId) & ","
    If Len(sessionId) > 0 Then payload = payload & """session_id"":" & JsonEscape(sessionId) & ","
    payload = payload & """source_app"":" & JsonEscape(SOURCE_APP) & _
              ",""operation"":" & JsonEscape(cleanOp) & _
              ",""stage"":" & JsonEscape(cleanStage) & _
              ",""message"":" & JsonEscape(cleanMsg)
    If Len(contextPreview) > 0 Then
        payload = payload & ",""context_preview"":" & JsonEscape(Left$(contextPreview, 500))
    End If
    payload = payload & "}"

    Dim http As Object
    Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
    http.setTimeouts 500, 500, 1000, 1500
    http.Open "POST", BRIDGE_ROOT & "/diagnostics/client-error", False
    http.setRequestHeader "Content-Type", "application/json"
    SetBridgeTokenHeader http
    http.send payload
    On Error GoTo 0
End Sub

Private Function OrderBatchResults(ByRef sent() As String, ByVal count As Long, ByRef results() As BatchSnippetResultItem, ByVal resultCount As Long) As Boolean
    If resultCount <> count Then Exit Function
    Dim expected As Object, seen As Object, identifier As String
    Set expected = CreateObject("Scripting.Dictionary")
    Set seen = CreateObject("Scripting.Dictionary")
    Dim index As Long, found As Long, swap As BatchSnippetResultItem
    For index = 0 To count - 1
        identifier = ExtractJsonField(sent(index), "id")
        If Len(identifier) = 0 Or expected.Exists(identifier) Then Exit Function
        expected.Add identifier, True
    Next index
    For index = 0 To resultCount - 1
        identifier = results(index).ItemId
        If Not expected.Exists(identifier) Or seen.Exists(identifier) Then Exit Function
        seen.Add identifier, True
    Next index
    For index = 0 To count - 1
        identifier = ExtractJsonField(sent(index), "id")
        For found = index To count - 1
            If results(found).ItemId = identifier Then Exit For
        Next found
        If found >= count Then Exit Function
        swap = results(index)
        results(index) = results(found)
        results(found) = swap
    Next index
    OrderBatchResults = True
End Function

Private Function JsonEscape(ByRef s As String) As String
    If Len(s) = 0 Then
        JsonEscape = """"""
        Exit Function
    End If
    Dim out As String
    out = s
    If InStr(1, out, "\", vbBinaryCompare) > 0 Then out = Replace$(out, "\", "\\", 1, -1, vbBinaryCompare)
    If InStr(1, out, """", vbBinaryCompare) > 0 Then out = Replace$(out, """", "\""", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbCr, vbBinaryCompare) > 0 Then out = Replace$(out, vbCr, "\r", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbLf, vbBinaryCompare) > 0 Then out = Replace$(out, vbLf, "\n", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbTab, vbBinaryCompare) > 0 Then out = Replace$(out, vbTab, "\t", 1, -1, vbBinaryCompare)
    If InStr(1, out, ChrW$(8), vbBinaryCompare) > 0 Then out = Replace$(out, ChrW$(8), "\b", 1, -1, vbBinaryCompare)
    If InStr(1, out, ChrW$(12), vbBinaryCompare) > 0 Then out = Replace$(out, ChrW$(12), "\f", 1, -1, vbBinaryCompare)
    ' One linear scan decides whether any remaining control character needs \u escaping.
    If InStr(1, out, ChrW$(0), vbBinaryCompare) > 0 Or out Like "*[" & ChrW$(1) & "-" & ChrW$(31) & "]*" Then
        Dim c As Long
        For c = 0 To 31
            If c <> 8 And c <> 9 And c <> 10 And c <> 12 And c <> 13 Then
                If InStr(1, out, ChrW$(c), vbBinaryCompare) > 0 Then
                    out = Replace$(out, ChrW$(c), "\u" & Right$("0000" & Hex$(c), 4), 1, -1, vbBinaryCompare)
                End If
            End If
        Next c
    End If
    JsonEscape = """" & out & """"
End Function

Private Sub JsonSkipWs(ByRef json As String, ByRef pos As Long)
    Dim nLen As Long, ch As String
    nLen = Len(json)
    Do While pos <= nLen
        ch = Mid$(json, pos, 1)
        If ch <> " " And ch <> vbTab And ch <> vbCr And ch <> vbLf Then Exit Do
        pos = pos + 1
    Loop
End Sub

Private Function TryParseHex4(ByVal hexText As String, ByRef outCode As Long) As Boolean
    If Len(hexText) <> 4 Then Exit Function
    Dim idx As Long, ch As String, digit As Long, acc As Long
    acc = 0
    For idx = 1 To 4
        ch = Mid$(hexText, idx, 1)
        Select Case ch
            Case "0" To "9": digit = Asc(ch) - 48
            Case "A" To "F": digit = Asc(ch) - 55
            Case "a" To "f": digit = Asc(ch) - 87
            Case Else: Exit Function
        End Select
        acc = acc * 16 + digit
    Next idx
    outCode = acc
    TryParseHex4 = True
End Function

Private Function JsonParseString(ByRef json As String, ByRef pos As Long, ByRef outStr As String) As Boolean
    outStr = ""
    Dim nLen As Long
    nLen = Len(json)
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> """" Then Exit Function

    Dim i As Long
    i = pos + 1
    Dim chunks() As String
    Dim cap As Long, cnt As Long
    cap = 16
    cnt = 0
    ReDim chunks(0 To cap - 1)

    Dim nextQuote As Long, nextSlash As Long, escChar As String, decoded As String, hexCode As Long
    Do While i <= nLen
        nextQuote = InStr(i, json, """", vbBinaryCompare)
        If nextQuote = 0 Then Exit Function
        nextSlash = InStr(i, json, "\", vbBinaryCompare)
        If nextSlash = 0 Or nextQuote < nextSlash Then
            If cnt = 0 Then
                outStr = Mid$(json, i, nextQuote - i)
            Else
                If nextQuote > i Then
                    If cnt >= cap Then
                        cap = cap * 2
                        ReDim Preserve chunks(0 To cap - 1)
                    End If
                    chunks(cnt) = Mid$(json, i, nextQuote - i)
                    cnt = cnt + 1
                End If
                ReDim Preserve chunks(0 To cnt - 1)
                outStr = Join(chunks, "")
            End If
            pos = nextQuote + 1
            JsonParseString = True
            Exit Function
        End If

        If nextSlash > i Then
            If cnt >= cap Then
                cap = cap * 2
                ReDim Preserve chunks(0 To cap - 1)
            End If
            chunks(cnt) = Mid$(json, i, nextSlash - i)
            cnt = cnt + 1
        End If

        If nextSlash + 1 > nLen Then Exit Function
        escChar = Mid$(json, nextSlash + 1, 1)
        Select Case escChar
            Case """": decoded = """": i = nextSlash + 2
            Case "\": decoded = "\": i = nextSlash + 2
            Case "/": decoded = "/": i = nextSlash + 2
            Case "n": decoded = vbLf: i = nextSlash + 2
            Case "r": decoded = vbCr: i = nextSlash + 2
            Case "t": decoded = vbTab: i = nextSlash + 2
            Case "b": decoded = ChrW$(8): i = nextSlash + 2
            Case "f": decoded = ChrW$(12): i = nextSlash + 2
            Case "u"
                If nextSlash + 5 > nLen Then Exit Function
                If Not TryParseHex4(Mid$(json, nextSlash + 2, 4), hexCode) Then Exit Function
                decoded = ChrW$(hexCode)
                i = nextSlash + 6
            Case Else
                decoded = escChar
                i = nextSlash + 2
        End Select
        If cnt >= cap Then
            cap = cap * 2
            ReDim Preserve chunks(0 To cap - 1)
        End If
        chunks(cnt) = decoded
        cnt = cnt + 1
    Loop
End Function

Private Function JsonSkipString(ByRef json As String, ByRef pos As Long) As Boolean
    Dim nLen As Long
    nLen = Len(json)
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> """" Then Exit Function
    Dim i As Long, nextQuote As Long, nextSlash As Long
    i = pos + 1
    Do While i <= nLen
        nextQuote = InStr(i, json, """", vbBinaryCompare)
        If nextQuote = 0 Then Exit Function
        nextSlash = InStr(i, json, "\", vbBinaryCompare)
        If nextSlash = 0 Or nextQuote < nextSlash Then
            pos = nextQuote + 1
            JsonSkipString = True
            Exit Function
        End If
        If nextSlash + 1 > nLen Then Exit Function
        i = nextSlash + 2
    Loop
End Function

Private Function JsonSkipValue(ByRef json As String, ByRef pos As Long) As Boolean
    JsonSkipWs json, pos
    Dim nLen As Long
    nLen = Len(json)
    If pos > nLen Then Exit Function

    Dim ch As String
    ch = Mid$(json, pos, 1)
    If ch = """" Then
        JsonSkipValue = JsonSkipString(json, pos)
        Exit Function
    End If
    If ch = "{" Or ch = "[" Then
        Dim depth As Long
        depth = 1
        pos = pos + 1
        Do While pos <= nLen And depth > 0
            ch = Mid$(json, pos, 1)
            If ch = """" Then
                If Not JsonSkipString(json, pos) Then Exit Function
            ElseIf ch = "{" Or ch = "[" Then
                depth = depth + 1
                pos = pos + 1
            ElseIf ch = "}" Or ch = "]" Then
                depth = depth - 1
                pos = pos + 1
            Else
                pos = pos + 1
            End If
        Loop
        JsonSkipValue = (depth = 0)
        Exit Function
    End If

    Dim startPos As Long
    startPos = pos
    Do While pos <= nLen
        ch = Mid$(json, pos, 1)
        If ch = " " Or ch = vbTab Or ch = vbCr Or ch = vbLf Or ch = "," Or ch = "}" Or ch = "]" Then Exit Do
        pos = pos + 1
    Loop
    JsonSkipValue = (pos > startPos)
End Function

Private Function JsonReadPrimitive(ByRef json As String, ByRef pos As Long, ByRef outVal As String, ByRef outKind As Long) As Boolean
    outVal = ""
    outKind = JSON_NONE
    Dim nLen As Long, startPos As Long, ch As String
    nLen = Len(json)
    startPos = pos
    Do While pos <= nLen
        ch = Mid$(json, pos, 1)
        If ch = " " Or ch = vbTab Or ch = vbCr Or ch = vbLf Or ch = "," Or ch = "}" Or ch = "]" Then Exit Do
        pos = pos + 1
    Loop
    If pos <= startPos Then Exit Function

    Dim token As String
    token = Mid$(json, startPos, pos - startPos)
    If token = "null" Then
        outKind = JSON_NULL
        outVal = ""
    ElseIf token = "true" Or token = "false" Then
        outKind = JSON_BOOL
        outVal = token
    Else
        outKind = JSON_NUMBER
        outVal = token
    End If
    JsonReadPrimitive = True
End Function

' Reads the next "key": prefix of an object and leaves pos at the start of the value.
' Returns False at the closing brace (consumed) or on malformed input.
Private Function JsonNextKey(ByRef json As String, ByRef pos As Long, ByRef outKey As String) As Boolean
    outKey = ""
    JsonSkipWs json, pos
    Dim nLen As Long
    nLen = Len(json)
    If pos > nLen Then Exit Function

    Dim ch As String
    ch = Mid$(json, pos, 1)
    If ch = "}" Then
        pos = pos + 1
        Exit Function
    End If
    If ch = "," Then
        pos = pos + 1
        JsonSkipWs json, pos
    End If
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> """" Then Exit Function
    If Not JsonParseString(json, pos, outKey) Then Exit Function

    JsonSkipWs json, pos
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> ":" Then Exit Function
    pos = pos + 1
    JsonSkipWs json, pos
    If pos > nLen Then Exit Function
    JsonNextKey = True
End Function

' Reads a scalar value, or skips an object/array value without decoding it.
Private Function JsonReadValue(ByRef json As String, ByRef pos As Long, ByRef outVal As String, ByRef outKind As Long) As Boolean
    outVal = ""
    outKind = JSON_NONE
    If pos > Len(json) Then Exit Function

    Dim ch As String
    ch = Mid$(json, pos, 1)
    If ch = """" Then
        outKind = JSON_STRING
        JsonReadValue = JsonParseString(json, pos, outVal)
    ElseIf ch = "{" Then
        outKind = JSON_OBJECT
        JsonReadValue = JsonSkipValue(json, pos)
    ElseIf ch = "[" Then
        outKind = JSON_ARRAY
        JsonReadValue = JsonSkipValue(json, pos)
    Else
        JsonReadValue = JsonReadPrimitive(json, pos, outVal, outKind)
    End If
End Function

Private Function JsonNextMember( _
    ByRef json As String, _
    ByRef pos As Long, _
    ByRef outKey As String, _
    ByRef outVal As String, _
    ByRef outKind As Long, _
    ByRef outValPos As Long _
) As Boolean
    outVal = ""
    outKind = JSON_NONE
    outValPos = 0
    If Not JsonNextKey(json, pos, outKey) Then Exit Function
    outValPos = pos
    JsonNextMember = JsonReadValue(json, pos, outVal, outKind)
End Function

' Advances to the next object element of an array whose "[" was already consumed.
' Leaves pos on the element's "{". Sets arrayEnded when the closing "]" was consumed.
Private Function JsonNextObjectElement(ByRef json As String, ByRef pos As Long, ByRef arrayEnded As Boolean) As Boolean
    arrayEnded = False
    Dim nLen As Long, ch As String
    nLen = Len(json)
    Do
        JsonSkipWs json, pos
        If pos > nLen Then Exit Function
        ch = Mid$(json, pos, 1)
        If ch = "]" Then
            pos = pos + 1
            arrayEnded = True
            Exit Function
        End If
        If ch = "," Then
            pos = pos + 1
            JsonSkipWs json, pos
            If pos > nLen Then Exit Function
            ch = Mid$(json, pos, 1)
        End If
        If ch = "{" Then
            JsonNextObjectElement = True
            Exit Function
        End If
        If ch = "]" Then
            pos = pos + 1
            arrayEnded = True
            Exit Function
        End If
        If Not JsonSkipValue(json, pos) Then Exit Function
    Loop
End Function

' Single forward pass: array elements are parsed in place and never pre-skipped.
Private Function ParseAnalyzeLatexResponse( _
    ByRef json As String, _
    ByRef matches() As LatexMatchSpan, _
    ByRef matchCount As Long, _
    ByRef enclosingIndex As Long, _
    ByRef isBareLatex As Boolean _
) As Boolean
    matchCount = 0
    enclosingIndex = -1
    isBareLatex = False

    Dim pos As Long, nLen As Long
    nLen = Len(json)
    pos = 1
    JsonSkipWs json, pos
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> "{" Then Exit Function
    pos = pos + 1

    Dim hasMatches As Boolean, key As String, valText As String, valKind As Long
    Dim arrayEnded As Boolean, cap As Long
    Dim mKey As String, mVal As String, mKind As Long, mValPos As Long
    Do While JsonNextKey(json, pos, key)
        If key = "matches" And pos <= nLen And Mid$(json, pos, 1) = "[" Then
            hasMatches = True
            pos = pos + 1
            cap = 16
            ReDim matches(0 To cap - 1)
            Do While JsonNextObjectElement(json, pos, arrayEnded)
                If matchCount >= cap Then
                    cap = cap * 2
                    ReDim Preserve matches(0 To cap - 1)
                End If
                pos = pos + 1
                Do While JsonNextMember(json, pos, mKey, mVal, mKind, mValPos)
                    Select Case mKey
                        Case "utf16_start": If mKind = JSON_NUMBER Then matches(matchCount).Utf16Start = CLng(mVal)
                        Case "utf16_end": If mKind = JSON_NUMBER Then matches(matchCount).Utf16End = CLng(mVal)
                        Case "raw": If mKind = JSON_STRING Then matches(matchCount).RawText = mVal
                        Case "latex": If mKind = JSON_STRING Then matches(matchCount).LatexText = mVal
                        Case "delimiter": If mKind = JSON_STRING Then matches(matchCount).Delimiter = mVal
                    End Select
                Loop
                matchCount = matchCount + 1
            Loop
            If Not arrayEnded Then Exit Function
        ElseIf JsonReadValue(json, pos, valText, valKind) Then
            If key = "enclosing_index" And valKind = JSON_NUMBER Then
                enclosingIndex = CLng(valText)
            ElseIf key = "is_bare_latex" And valKind = JSON_BOOL Then
                isBareLatex = (valText = "true")
            End If
        Else
            Exit Function
        End If
    Loop
    If hasMatches And pos > 1 And pos <= nLen + 1 Then
        If Mid$(json, pos - 1, 1) = "}" Then ParseAnalyzeLatexResponse = True
    End If
End Function

' Single forward pass: result objects are parsed in place and never pre-skipped.
Private Function ParseBatchConvertResponse( _
    ByRef json As String, _
    ByRef results() As BatchSnippetResultItem, _
    ByRef resultCount As Long _
) As Boolean
    resultCount = 0
    Dim pos As Long, nLen As Long
    nLen = Len(json)
    pos = 1
    JsonSkipWs json, pos
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> "{" Then Exit Function
    pos = pos + 1

    Dim hasResults As Boolean, key As String, valText As String, valKind As Long
    Dim arrayEnded As Boolean, cap As Long
    Dim rKey As String, rVal As String, rKind As Long, rValPos As Long
    Do While JsonNextKey(json, pos, key)
        If key = "results" And pos <= nLen And Mid$(json, pos, 1) = "[" Then
            hasResults = True
            pos = pos + 1
            cap = 16
            ReDim results(0 To cap - 1)
            Do While JsonNextObjectElement(json, pos, arrayEnded)
                If resultCount >= cap Then
                    cap = cap * 2
                    ReDim Preserve results(0 To cap - 1)
                End If
                pos = pos + 1
                Do While JsonNextMember(json, pos, rKey, rVal, rKind, rValPos)
                    Select Case rKey
                        Case "id": If rKind = JSON_STRING Then results(resultCount).ItemId = rVal
                        Case "ok": If rKind = JSON_BOOL Then results(resultCount).Ok = (rVal = "true")
                        Case "status": If rKind = JSON_NUMBER Then results(resultCount).StatusCode = CLng(rVal)
                        Case "result": If rKind = JSON_STRING Then results(resultCount).ResultText = rVal
                        Case "target_mode": If rKind = JSON_STRING Then results(resultCount).TargetMode = rVal
                        Case "emf_path": If rKind = JSON_STRING Then results(resultCount).EmfPath = rVal
                        Case "png_path": If rKind = JSON_STRING Then results(resultCount).PngPath = rVal
                        Case "pptx_path": If rKind = JSON_STRING Then results(resultCount).PptxPath = rVal
                        Case "omml": If rKind = JSON_STRING Then results(resultCount).Omml = rVal
                        Case "mathml": If rKind = JSON_STRING Then results(resultCount).Mathml = rVal
                        Case "latex": If rKind = JSON_STRING Then results(resultCount).Latex = rVal
                        Case "width_pt": If rKind = JSON_NUMBER Then results(resultCount).WidthPt = ParseSingleInvariant(rVal, 0)
                        Case "height_pt": If rKind = JSON_NUMBER Then results(resultCount).HeightPt = ParseSingleInvariant(rVal, 0)
                        Case "depth_pt": If rKind = JSON_NUMBER Then results(resultCount).DepthPt = ParseSingleInvariant(rVal, 0)
                        Case "error": If rKind = JSON_STRING Then results(resultCount).ErrorText = rVal
                    End Select
                Loop
                resultCount = resultCount + 1
            Loop
            If Not arrayEnded Then Exit Function
        ElseIf Not JsonReadValue(json, pos, valText, valKind) Then
            Exit Function
        End If
    Loop
    If hasResults And pos > 1 And pos <= nLen + 1 Then
        If Mid$(json, pos - 1, 1) = "}" Then ParseBatchConvertResponse = True
    End If
End Function

Private Function ExtractJsonField(ByRef json As String, ByVal field As String) As String
    Dim pos As Long
    pos = 1
    JsonSkipWs json, pos
    If pos > Len(json) Then Exit Function
    If Mid$(json, pos, 1) <> "{" Then Exit Function
    pos = pos + 1

    Dim key As String, valText As String, valKind As Long
    Do While JsonNextKey(json, pos, key)
        If Not JsonReadValue(json, pos, valText, valKind) Then Exit Function
        If key = field Then
            If valKind = JSON_STRING Or valKind = JSON_NUMBER Or valKind = JSON_BOOL Then
                ExtractJsonField = valText
            End If
            Exit Function
        End If
    Loop
End Function

Public Sub RibbonInsertTikz(control As IRibbonControl)
    EnsureAppEvents
    InsertTikzMacro
End Sub

Public Sub RibbonEditTikz(control As IRibbonControl)
    EnsureAppEvents
    EditTikzMacro
End Sub

Public Sub RibbonToggleTikz(control As IRibbonControl)
    EnsureAppEvents
    ToggleTikzMacro
End Sub

Private Function IsTikzTag(ByVal tag As String) As Boolean
    IsTikzTag = (Left$(tag, 12) = "EqnTideTikZ:")
End Function

Private Function OpenTikzSession(ByVal operation As String, ByRef data As String, ByVal inputFormat As String, _
    ByVal actionId As String, ByVal widthPt As Single, Optional ByVal fallbackTag As String = "") As String
    Dim payload As String, response As String, detail As String, statusCode As Long
    payload = "{""source_app"":" & JsonEscape(SOURCE_APP) & ",""action_id"":" & JsonEscape(actionId) & _
        ",""operation"":" & JsonEscape(operation) & ",""kind"":""tikz"",""data"":" & JsonEscape(data) & _
        ",""format"":" & JsonEscape(inputFormat) & ",""target_mode"":""tikz"""
    If widthPt > 0 Then payload = payload & ",""width_pt"":" & FormatSingleInvariant(widthPt)
    payload = payload & "}"
    statusCode = PostTikzJson("/session/open", payload, response, detail)
    If statusCode = 200 Then
        OpenTikzSession = ExtractJsonField(response, "session_id")
        If Len(OpenTikzSession) > 0 Then Exit Function
    ElseIf inputFormat = "flat_opc" And Len(fallbackTag) > 0 And IsTikzInputRejected(statusCode) Then
        OpenTikzSession = OpenTikzSession(operation, fallbackTag, "tikz_tag", actionId, widthPt)
        Exit Function
    End If
    Err.Raise TIKZ_ERROR, , "The TikZ editing session could not be opened. " & Left$(detail, 600)
End Function

Private Function IsTikzInputRejected(ByVal statusCode As Long) As Boolean
    IsTikzInputRejected = (statusCode = 400 Or statusCode = 413 Or statusCode = 422)
End Function

Private Function WaitForTikzResult(ByVal sessionId As String, ByRef diagram As TikzRenderResult) As Boolean
    Dim http As Object, response As String, state As String, timeoutCount As Long
    Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
    http.setTimeouts 1000, 1000, 2000, 3000
    Do
        http.Open "GET", BRIDGE_ROOT & "/session/" & sessionId & "/wait?timeout=1", False
        SetBridgeTokenHeader http
        http.send
        If http.Status <> 200 Then Err.Raise TIKZ_ERROR, , "The TikZ editing session is no longer available."
        response = http.responseText
        state = ExtractJsonField(response, "status")
        Select Case state
            Case "cancelled": Exit Function
            Case "ready"
                ReadTikzRenderResult response, "tikz_code", "tikz_tag", diagram
                WaitForTikzResult = True
                Exit Function
            Case "waiting", "timeout"
                timeoutCount = timeoutCount + 1
            Case Else
                Err.Raise TIKZ_ERROR, , "The TikZ editing session returned an invalid status."
        End Select
        If timeoutCount >= 30 Then
            timeoutCount = 0
            http.Open "GET", BRIDGE_ROOT & "/session/" & sessionId, False
            SetBridgeTokenHeader http
            http.send
            If http.Status <> 200 Then Err.Raise TIKZ_ERROR, , "The TikZ editing session expired."
            state = ExtractJsonField(http.responseText, "state")
            If state = "cancelled" Then Exit Function
            If state <> "waiting" And state <> "ready" Then Err.Raise TIKZ_ERROR, , "The TikZ session state is invalid."
        End If
        DoEvents
        ValidateNativeActionOwner
    Loop
End Function

Private Sub CancelTikzSession(ByVal sessionId As String)
    If Len(sessionId) = 0 Then Exit Sub
    On Error Resume Next
    Dim http As Object
    Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
    http.setTimeouts 500, 500, 1000, 1500
    http.Open "POST", BRIDGE_ROOT & "/session/" & sessionId & "/cancel", False
    http.setRequestHeader "Content-Type", "application/json"
    SetBridgeTokenHeader http
    http.send "{}"
End Sub

Private Function ExtractTikzCode(ByRef data As String, ByVal inputFormat As String) As String
    Dim payload As String, response As String, detail As String, statusCode As Long
    payload = "{""data"":" & JsonEscape(data) & ",""format"":" & JsonEscape(inputFormat) & "}"
    statusCode = PostTikzJson("/tikz/extract", payload, response, detail)
    If statusCode <> 200 Then
        If inputFormat = "flat_opc" And IsTikzInputRejected(statusCode) Then Exit Function
        Err.Raise TIKZ_ERROR, , "The TikZ source could not be extracted. " & Left$(detail, 600)
    End If
    If ExtractJsonField(response, "status") <> "ok" Then Err.Raise TIKZ_ERROR, , "The TikZ extract response is invalid."
    If ExtractJsonField(response, "is_tikz") = "true" Then ExtractTikzCode = ExtractJsonField(response, "code")
End Function

Private Function CompileTikz(ByVal code As String, ByVal actionId As String, ByRef diagram As TikzRenderResult, _
    ByRef compileError As String) As Boolean
    Dim payload As String, response As String, detail As String, statusCode As Long
    payload = "{""code"":" & JsonEscape(code) & ",""action_id"":" & JsonEscape(actionId) & _
        ",""source_app"":" & JsonEscape(SOURCE_APP) & ",""operation"":""toggle_tikz""}"
    statusCode = PostTikzJson("/tikz/compile", payload, response, detail)
    If statusCode = 422 Then
        compileError = ExtractJsonField(response, "error")
        If Len(compileError) = 0 Then compileError = "The TikZ block did not compile."
        Dim logText As String
        logText = ExtractJsonField(response, "log")
        If Len(logText) > 0 Then compileError = compileError & vbCrLf & Left$(logText, 600)
        Exit Function
    End If
    If statusCode <> 200 Or ExtractJsonField(response, "status") <> "ok" Then
        Err.Raise TIKZ_ERROR, , "The TikZ compile request failed. " & Left$(detail, 600)
    End If
    ReadTikzRenderResult response, "code", "tag", diagram
    CompileTikz = True
End Function

Private Sub ReadTikzRenderResult(ByRef response As String, ByVal codeField As String, ByVal tagField As String, _
    ByRef diagram As TikzRenderResult)
    diagram.PngPath = ExtractJsonField(response, "png_path")
    diagram.WidthPt = ParseSingleInvariant(ExtractJsonField(response, "width_pt"), 0)
    diagram.HeightPt = ParseSingleInvariant(ExtractJsonField(response, "height_pt"), 0)
    diagram.Code = ExtractJsonField(response, codeField)
    diagram.Tag = ExtractJsonField(response, tagField)
    If Len(diagram.PngPath) = 0 Or diagram.WidthPt <= 0 Or diagram.HeightPt <= 0 Or _
        Len(diagram.Code) = 0 Or Not IsTikzTag(diagram.Tag) Then
        Err.Raise TIKZ_ERROR, , "The bridge returned an incomplete TikZ picture."
    End If
End Sub

Private Sub AnalyzeTikz(ByRef text As String, ByVal caretUtf16 As Long, ByRef matches As Collection, ByRef enclosingIndex As Long)
    Set matches = New Collection
    enclosingIndex = -1
    If InStr(1, text, "\begin{tikzpicture", vbBinaryCompare) = 0 Then Exit Sub

    Dim payload As String, response As String, detail As String, scanText As String
    ' Office soft breaks are one UTF-16 unit, just like the line feeds TeX expects.
    scanText = Replace$(text, Chr$(11), vbLf)
    payload = "{""text"":" & JsonEscape(scanText)
    If caretUtf16 >= 0 Then payload = payload & ",""caret_utf16"":" & CStr(caretUtf16)
    payload = payload & "}"
    If PostTikzJson("/analyze/tikz", payload, response, detail) <> 200 Then
        Err.Raise TIKZ_ERROR, , "TikZ source could not be analyzed. " & Left$(detail, 600)
    End If

    Dim pos As Long, key As String, value As String, kind As Long, state As String, hasMatches As Boolean
    Dim arrayEnded As Boolean, memberPos As Long, match As Object
    Dim first As Long, last As Long, previousEnd As Long, raw As String, code As String
    pos = 1
    JsonSkipWs response, pos
    If Mid$(response, pos, 1) <> "{" Then GoTo InvalidResponse
    pos = pos + 1
    Do While JsonNextKey(response, pos, key)
        If key = "matches" And Mid$(response, pos, 1) = "[" And Not hasMatches Then
            pos = pos + 1
            Do While JsonNextObjectElement(response, pos, arrayEnded)
                pos = pos + 1
                first = -1
                last = -1
                raw = ""
                code = ""
                Do While JsonNextMember(response, pos, key, value, kind, memberPos)
                    Select Case key
                        Case "utf16_start": If kind = JSON_NUMBER Then first = CLng(value)
                        Case "utf16_end": If kind = JSON_NUMBER Then last = CLng(value)
                        Case "raw": If kind = JSON_STRING Then raw = value
                        Case "code": If kind = JSON_STRING Then code = value
                    End Select
                Loop
                If first < previousEnd Or last <= first Or last > Len(text) Then GoTo InvalidResponse
                If Len(code) = 0 Or StrComp(Mid$(scanText, first + 1, last - first), raw, vbBinaryCompare) <> 0 Then GoTo InvalidResponse
                Set match = CreateObject("Scripting.Dictionary")
                match("Start") = first
                match("Raw") = Mid$(text, first + 1, last - first)
                match("Code") = code
                matches.Add match
                previousEnd = last
            Loop
            If Not arrayEnded Then GoTo InvalidResponse
            hasMatches = True
        ElseIf JsonReadValue(response, pos, value, kind) Then
            If key = "status" Then state = value
            If key = "enclosing_index" And kind = JSON_NUMBER Then enclosingIndex = CLng(value)
        Else
            GoTo InvalidResponse
        End If
    Loop
    If state = "ok" And hasMatches And enclosingIndex >= -1 And enclosingIndex < matches.Count Then Exit Sub
InvalidResponse:
    Err.Raise TIKZ_ERROR, , "The TikZ analyzer returned an invalid response."
End Sub

Private Sub ReportTikzToggle(ByVal actionId As String, ByVal found As Long, ByVal converted As Long, ByVal detail As String)
    If found = 0 Then
        NotifyEqnTide "tikz_nothing_found", "info", "Select a TikZ picture or TikZ source, or place the cursor inside a TikZ block."
    ElseIf converted < found Then
        NotifyEqnTide "tikz_toggle_partial", "warning", "Some TikZ items could not be converted.", detail, _
            found, converted, found - converted, "toggle_tikz", actionId
    End If
End Sub
' END GENERATED SHARED VBA

' BEGIN GENERATED ADDIN I18N
' Generated by scripts/sync_addin_locales.py; do not edit.
Private Function LookupAddinText(ByVal lang As String, ByVal key As String) As String
    Select Case lang
        Case "vi"
            LookupAddinText = LookupAddinText_vi(key)
        Case "ru"
            LookupAddinText = LookupAddinText_ru(key)
        Case Else
            LookupAddinText = LookupAddinText_en(key)
    End Select
End Function

Private Function LookupAddinText_en(ByVal key As String) As String
    Dim res As String
    Select Case key
        Case "dialog.action_busy"
            res = ""
            res = res & "An equation conversion is already running. Wait fo" & "r it to finish."
        Case "dialog.bridge_request_failed"
            res = ""
            res = res & "EqnTide bridge request failed."
        Case "dialog.bridge_unavailable"
            res = ""
            res = res & "EqnTide desktop is not running or could not be rea" & "ched. Launch EqnTide and try again."
        Case "dialog.converted"
            res = ""
            res = res & "Converted"
        Case "dialog.edit_failed"
            res = ""
            res = res & "Failed to edit equation."
        Case "dialog.edit_invalid_picture_metadata"
            res = ""
            res = res & "The selected picture does not contain EqnTide equa" & "tion metadata."
        Case "dialog.edit_multiple_selected"
            res = ""
            res = res & "Multiple objects are selected. Select a single Eqn" & "Tide equation picture to edit."
        Case "dialog.edit_select_single_equation"
            res = ""
            res = res & "Select a single EqnTide equation picture to edit. " & "To convert LaTeX text, use Toggle LaTeX."
        Case "dialog.edit_select_single_tikz"
            res = ""
            res = res & "Select a single TikZ image to edit. To convert Tik" & "Z source text, use Toggle TikZ."
        Case "dialog.found"
            res = ""
            res = res & "Found"
        Case "dialog.insert_failed"
            res = ""
            res = res & "Failed to insert equation."
        Case "dialog.no_active_slide"
            res = ""
            res = res & "Open a presentation slide before editing equations" & "."
        Case "dialog.omml_unsupported_in_slides"
            res = ""
            res = res & "Native OMML equations are not supported in PowerPo" & "int."
        Case "dialog.skipped"
            res = ""
            res = res & "Skipped / Errors"
        Case "dialog.toggle_error"
            res = ""
            res = res & "Toggle LaTeX failed."
        Case "dialog.toggle_failed"
            res = ""
            res = res & "Toggle LaTeX could not convert any formulas."
        Case "dialog.toggle_nothing_found"
            res = ""
            res = res & "Place the cursor inside a delimited LaTeX formula " & "or select an EqnTide equation."
        Case "dialog.toggle_partial"
            res = ""
            res = res & "Toggle LaTeX completed with skipped items or error" & "s."
        Case "dialog.toggle_recovery_stopped"
            res = ""
            res = res & "Toggle LaTeX stopped because the slide changed or " & "host recovery was required."
        Case "dialog.toggle_unsupported_formula"
            res = ""
            res = res & "Skipped an unsupported formula or equation."
        Case "dialog.uri_handler_missing"
            res = ""
            res = res & "Please install EqnTide desktop and register its UR" & "I handler."
        Case "ribbon.EqnTideEqGroup.label"
            res = ""
            res = res & "Equations"
        Case "ribbon.EqnTideTikzGroup.label"
            res = ""
            res = res & "TikZ"
        Case "ribbon.EqnTideToolsGroup.label"
            res = ""
            res = res & "Tools"
        Case "ribbon.btnBatchConverter.label"
            res = ""
            res = res & "Batch Converter"
        Case "ribbon.btnBatchConverter.screentip"
            res = ""
            res = res & "Batch Converter"
        Case "ribbon.btnBatchConverter.supertip"
            res = ""
            res = res & "Launches the desktop batch document converter."
        Case "ribbon.btnEditEquation.label"
            res = ""
            res = res & "Edit Equation"
        Case "ribbon.btnEditEquation.screentip"
            res = ""
            res = res & "Edit Equation"
        Case "ribbon.btnEditEquation.supertip"
            res = ""
            res = res & "Opens the selected EqnTide equation picture in the" & " editor. Native OMML editing is unavailable."
        Case "ribbon.btnEditTikz.label"
            res = ""
            res = res & "Edit TikZ Image"
        Case "ribbon.btnEditTikz.screentip"
            res = ""
            res = res & "Edit TikZ Image"
        Case "ribbon.btnEditTikz.supertip"
            res = ""
            res = res & "Opens the selected TikZ image in the EqnTide edito" & "r and replaces it on the slide when you save."
        Case "ribbon.btnInsertEquation.label"
            res = ""
            res = res & "Insert Equation"
        Case "ribbon.btnInsertEquation.screentip"
            res = ""
            res = res & "Insert Equation"
        Case "ribbon.btnInsertEquation.supertip"
            res = ""
            res = res & "Opens EqnTide desktop to insert a new equation ont" & "o the slide."
        Case "ribbon.btnInsertTikz.label"
            res = ""
            res = res & "Insert TikZ Image"
        Case "ribbon.btnInsertTikz.screentip"
            res = ""
            res = res & "Insert TikZ Image"
        Case "ribbon.btnInsertTikz.supertip"
            res = ""
            res = res & "Opens the EqnTide TikZ editor to create a diagram " & "and insert it on the current slide."
        Case "ribbon.btnToggleLatex.label"
            res = ""
            res = res & "Toggle LaTeX"
        Case "ribbon.btnToggleLatex.screentip"
            res = ""
            res = res & "Toggle LaTeX"
        Case "ribbon.btnToggleLatex.supertip"
            res = ""
            res = res & "Converts delimited $...$ or \[...\] text into slid" & "e equations, or selected equations back to LaTeX t" & "ext."
        Case "ribbon.btnToggleTikz.label"
            res = ""
            res = res & "Toggle TikZ"
        Case "ribbon.btnToggleTikz.screentip"
            res = ""
            res = res & "Toggle TikZ"
        Case "ribbon.btnToggleTikz.supertip"
            res = ""
            res = res & "Converts selected TikZ code into slide diagrams, o" & "r replaces selected TikZ images with their source " & "code."
    End Select
    LookupAddinText_en = res
End Function

Private Function LookupAddinText_vi(ByVal key As String) As String
    Dim res As String
    Select Case key
        Case "dialog.action_busy"
            res = ""
            res = res & ChrW$(&H0110) & "ang chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c. H" & ChrW$(&H00E3) & "y " & ChrW$(&H0111)
            res = res & ChrW$(&H1EE3) & "i qu" & ChrW$(&H00E1) & " tr" & ChrW$(&H00EC) & "nh ho" & ChrW$(&H00E0) & "n t" & ChrW$(&H1EA5) & "t."
        Case "dialog.bridge_request_failed"
            res = ""
            res = res & "Y" & ChrW$(&H00EA) & "u c" & ChrW$(&H1EA7) & "u " & ChrW$(&H0111) & ChrW$(&H1EBF) & "n c" & ChrW$(&H1EA7) & "u n" & ChrW$(&H1ED1) & "i EqnTide th" & ChrW$(&H1EA5) & "t b"
            res = res & ChrW$(&H1EA1) & "i."
        Case "dialog.bridge_unavailable"
            res = ""
            res = res & "EqnTide desktop ch" & ChrW$(&H01B0) & "a ch" & ChrW$(&H1EA1) & "y ho" & ChrW$(&H1EB7) & "c kh" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EC3) & " k" & ChrW$(&H1EBF) & "t n"
            res = res & ChrW$(&H1ED1) & "i. Kh" & ChrW$(&H1EDF) & "i " & ChrW$(&H0111) & ChrW$(&H1ED9) & "ng EqnTide r" & ChrW$(&H1ED3) & "i th" & ChrW$(&H1EED) & " l" & ChrW$(&H1EA1) & "i."
        Case "dialog.converted"
            res = ""
            res = res & ChrW$(&H0110) & ChrW$(&H00E3) & " chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i"
        Case "dialog.edit_failed"
            res = ""
            res = res & "Kh" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EC3) & " ch" & ChrW$(&H1EC9) & "nh s" & ChrW$(&H1EED) & "a c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c."
        Case "dialog.edit_invalid_picture_metadata"
            res = ""
            res = res & ChrW$(&H1EA2) & "nh " & ChrW$(&H0111) & ChrW$(&H00E3) & " ch" & ChrW$(&H1ECD) & "n kh" & ChrW$(&H00F4) & "ng ch" & ChrW$(&H1EE9) & "a si" & ChrW$(&H00EA) & "u d" & ChrW$(&H1EEF)
            res = res & " li" & ChrW$(&H1EC7) & "u c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c EqnTide."
        Case "dialog.edit_multiple_selected"
            res = ""
            res = res & ChrW$(&H0110) & "ang ch" & ChrW$(&H1ECD) & "n nhi" & ChrW$(&H1EC1) & "u " & ChrW$(&H0111) & ChrW$(&H1ED1) & "i t" & ChrW$(&H01B0) & ChrW$(&H1EE3) & "ng. Ch" & ChrW$(&H1ECD) & "n m"
            res = res & ChrW$(&H1ED9) & "t " & ChrW$(&H1EA3) & "nh c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c EqnTide " & ChrW$(&H0111) & ChrW$(&H1EC3) & " ch" & ChrW$(&H1EC9) & "nh s"
            res = res & ChrW$(&H1EED) & "a."
        Case "dialog.edit_select_single_equation"
            res = ""
            res = res & "Ch" & ChrW$(&H1ECD) & "n m" & ChrW$(&H1ED9) & "t " & ChrW$(&H1EA3) & "nh c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c EqnTide " & ChrW$(&H0111) & ChrW$(&H1EC3) & " ch"
            res = res & ChrW$(&H1EC9) & "nh s" & ChrW$(&H1EED) & "a. " & ChrW$(&H0110) & ChrW$(&H1EC3) & " chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i v" & ChrW$(&H0103) & "n b"
            res = res & ChrW$(&H1EA3) & "n LaTeX, d" & ChrW$(&H00F9) & "ng n" & ChrW$(&H00FA) & "t Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX."
        Case "dialog.edit_select_single_tikz"
            res = ""
            res = res & "Ch" & ChrW$(&H1ECD) & "n m" & ChrW$(&H1ED9) & "t h" & ChrW$(&H00EC) & "nh TikZ " & ChrW$(&H0111) & ChrW$(&H1EC3) & " s" & ChrW$(&H1EED) & "a. " & ChrW$(&H0110) & ChrW$(&H1EC3)
            res = res & " chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i m" & ChrW$(&H00E3) & " ngu" & ChrW$(&H1ED3) & "n TikZ, h" & ChrW$(&H00E3) & "y d" & ChrW$(&H00F9) & "ng Chuy"
            res = res & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i TikZ."
        Case "dialog.found"
            res = ""
            res = res & "T" & ChrW$(&H00EC) & "m th" & ChrW$(&H1EA5) & "y"
        Case "dialog.insert_failed"
            res = ""
            res = res & "Kh" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EC3) & " ch" & ChrW$(&H00E8) & "n c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c."
        Case "dialog.no_active_slide"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " trang chi" & ChrW$(&H1EBF) & "u tr" & ChrW$(&H01B0) & ChrW$(&H1EDB) & "c khi ch" & ChrW$(&H1EC9) & "nh s" & ChrW$(&H1EED) & "a c" & ChrW$(&H00F4) & "ng th"
            res = res & ChrW$(&H1EE9) & "c."
        Case "dialog.omml_unsupported_in_slides"
            res = ""
            res = res & "PowerPoint kh" & ChrW$(&H00F4) & "ng h" & ChrW$(&H1ED7) & " tr" & ChrW$(&H1EE3) & " c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c OMML g" & ChrW$(&H1ED1) & "c."
        Case "dialog.skipped"
            res = ""
            res = res & "B" & ChrW$(&H1ECF) & " qua / L" & ChrW$(&H1ED7) & "i"
        Case "dialog.toggle_error"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX th" & ChrW$(&H1EA5) & "t b" & ChrW$(&H1EA1) & "i."
        Case "dialog.toggle_failed"
            res = ""
            res = res & "Kh" & ChrW$(&H00F4) & "ng chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i " & ChrW$(&H0111) & ChrW$(&H01B0) & ChrW$(&H1EE3) & "c c" & ChrW$(&H00F4) & "ng th"
            res = res & ChrW$(&H1EE9) & "c n" & ChrW$(&H00E0) & "o."
        Case "dialog.toggle_nothing_found"
            res = ""
            res = res & ChrW$(&H0110) & ChrW$(&H1EB7) & "t con tr" & ChrW$(&H1ECF) & " trong c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c LaTeX c" & ChrW$(&H00F3) & " d" & ChrW$(&H1EA5) & "u ph"
            res = res & ChrW$(&H00E2) & "n c" & ChrW$(&H00E1) & "ch ho" & ChrW$(&H1EB7) & "c ch" & ChrW$(&H1ECD) & "n m" & ChrW$(&H1ED9) & "t c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c EqnTide."
        Case "dialog.toggle_partial"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX ho" & ChrW$(&H00E0) & "n t" & ChrW$(&H1EA5) & "t nh" & ChrW$(&H01B0) & "ng c" & ChrW$(&H00F3) & " m"
            res = res & ChrW$(&H1EE5) & "c b" & ChrW$(&H1ECB) & " b" & ChrW$(&H1ECF) & " qua ho" & ChrW$(&H1EB7) & "c l" & ChrW$(&H1ED7) & "i."
        Case "dialog.toggle_recovery_stopped"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX " & ChrW$(&H0111) & ChrW$(&H00E3) & " d" & ChrW$(&H1EEB) & "ng v" & ChrW$(&H00EC) & " trang chi"
            res = res & ChrW$(&H1EBF) & "u thay " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i ho" & ChrW$(&H1EB7) & "c " & ChrW$(&H1EE9) & "ng d" & ChrW$(&H1EE5) & "ng ch" & ChrW$(&H1EE7) & " c" & ChrW$(&H1EA7)
            res = res & "n kh" & ChrW$(&H00F4) & "i ph" & ChrW$(&H1EE5) & "c."
        Case "dialog.toggle_unsupported_formula"
            res = ""
            res = res & ChrW$(&H0110) & ChrW$(&H00E3) & " b" & ChrW$(&H1ECF) & " qua m" & ChrW$(&H1ED9) & "t c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c kh" & ChrW$(&H00F4) & "ng " & ChrW$(&H0111)
            res = res & ChrW$(&H01B0) & ChrW$(&H1EE3) & "c h" & ChrW$(&H1ED7) & " tr" & ChrW$(&H1EE3) & "."
        Case "dialog.uri_handler_missing"
            res = ""
            res = res & "Vui l" & ChrW$(&H00F2) & "ng c" & ChrW$(&H00E0) & "i " & ChrW$(&H0111) & ChrW$(&H1EB7) & "t EqnTide desktop v" & ChrW$(&H00E0) & " " & ChrW$(&H0111) & ChrW$(&H0103) & "ng k"
            res = res & ChrW$(&H00FD) & " tr" & ChrW$(&H00EC) & "nh x" & ChrW$(&H1EED) & " l" & ChrW$(&H00FD) & " URI."
        Case "ribbon.EqnTideEqGroup.label"
            res = ""
            res = res & "C" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c"
        Case "ribbon.EqnTideTikzGroup.label"
            res = ""
            res = res & "TikZ"
        Case "ribbon.EqnTideToolsGroup.label"
            res = ""
            res = res & "C" & ChrW$(&H00F4) & "ng c" & ChrW$(&H1EE5)
        Case "ribbon.btnBatchConverter.label"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i h" & ChrW$(&H00E0) & "ng lo" & ChrW$(&H1EA1) & "t"
        Case "ribbon.btnBatchConverter.screentip"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i h" & ChrW$(&H00E0) & "ng lo" & ChrW$(&H1EA1) & "t"
        Case "ribbon.btnBatchConverter.supertip"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " tr" & ChrW$(&H00EC) & "nh chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i t" & ChrW$(&H00E0) & "i li" & ChrW$(&H1EC7) & "u h"
            res = res & ChrW$(&H00E0) & "ng lo" & ChrW$(&H1EA1) & "t tr" & ChrW$(&H00EA) & "n m" & ChrW$(&H00E1) & "y t" & ChrW$(&H00ED) & "nh."
        Case "ribbon.btnEditEquation.label"
            res = ""
            res = res & "S" & ChrW$(&H1EED) & "a c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c"
        Case "ribbon.btnEditEquation.screentip"
            res = ""
            res = res & "S" & ChrW$(&H1EED) & "a c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c"
        Case "ribbon.btnEditEquation.supertip"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " " & ChrW$(&H1EA3) & "nh c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c EqnTide " & ChrW$(&H0111) & ChrW$(&H00E3) & " ch" & ChrW$(&H1ECD) & "n trong tr"
            res = res & ChrW$(&H00EC) & "nh ch" & ChrW$(&H1EC9) & "nh s" & ChrW$(&H1EED) & "a. Kh" & ChrW$(&H00F4) & "ng h" & ChrW$(&H1ED7) & " tr" & ChrW$(&H1EE3) & " s" & ChrW$(&H1EED) & "a c"
            res = res & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c OMML g" & ChrW$(&H1ED1) & "c."
        Case "ribbon.btnEditTikz.label"
            res = ""
            res = res & "S" & ChrW$(&H1EED) & "a h" & ChrW$(&H00EC) & "nh TikZ"
        Case "ribbon.btnEditTikz.screentip"
            res = ""
            res = res & "S" & ChrW$(&H1EED) & "a h" & ChrW$(&H00EC) & "nh TikZ"
        Case "ribbon.btnEditTikz.supertip"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " h" & ChrW$(&H00EC) & "nh TikZ " & ChrW$(&H0111) & ChrW$(&H00E3) & " ch" & ChrW$(&H1ECD) & "n trong tr" & ChrW$(&H00EC) & "nh ch" & ChrW$(&H1EC9) & "nh s"
            res = res & ChrW$(&H1EED) & "a EqnTide v" & ChrW$(&H00E0) & " thay th" & ChrW$(&H1EBF) & " h" & ChrW$(&H00EC) & "nh " & ChrW$(&H0111) & ChrW$(&H00F3) & " tr" & ChrW$(&H00EA) & "n trang chi"
            res = res & ChrW$(&H1EBF) & "u khi b" & ChrW$(&H1EA1) & "n l" & ChrW$(&H01B0) & "u."
        Case "ribbon.btnInsertEquation.label"
            res = ""
            res = res & "Ch" & ChrW$(&H00E8) & "n c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c"
        Case "ribbon.btnInsertEquation.screentip"
            res = ""
            res = res & "Ch" & ChrW$(&H00E8) & "n c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c"
        Case "ribbon.btnInsertEquation.supertip"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " EqnTide desktop " & ChrW$(&H0111) & ChrW$(&H1EC3) & " ch" & ChrW$(&H00E8) & "n c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c m" & ChrW$(&H1EDB) & "i v"
            res = res & ChrW$(&H00E0) & "o trang chi" & ChrW$(&H1EBF) & "u."
        Case "ribbon.btnInsertTikz.label"
            res = ""
            res = res & "Ch" & ChrW$(&H00E8) & "n h" & ChrW$(&H00EC) & "nh TikZ"
        Case "ribbon.btnInsertTikz.screentip"
            res = ""
            res = res & "Ch" & ChrW$(&H00E8) & "n h" & ChrW$(&H00EC) & "nh TikZ"
        Case "ribbon.btnInsertTikz.supertip"
            res = ""
            res = res & "M" & ChrW$(&H1EDF) & " tr" & ChrW$(&H00EC) & "nh so" & ChrW$(&H1EA1) & "n th" & ChrW$(&H1EA3) & "o TikZ c" & ChrW$(&H1EE7) & "a EqnTide " & ChrW$(&H0111) & ChrW$(&H1EC3) & " t"
            res = res & ChrW$(&H1EA1) & "o h" & ChrW$(&H00EC) & "nh v" & ChrW$(&H00E0) & " ch" & ChrW$(&H00E8) & "n v" & ChrW$(&H00E0) & "o trang chi" & ChrW$(&H1EBF) & "u hi" & ChrW$(&H1EC7) & "n t"
            res = res & ChrW$(&H1EA1) & "i."
        Case "ribbon.btnToggleLatex.label"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX"
        Case "ribbon.btnToggleLatex.screentip"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i LaTeX"
        Case "ribbon.btnToggleLatex.supertip"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n v" & ChrW$(&H0103) & "n b" & ChrW$(&H1EA3) & "n trong d" & ChrW$(&H1EA5) & "u $...$ ho" & ChrW$(&H1EB7) & "c \[...\] th" & ChrW$(&H00E0) & "nh c"
            res = res & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c tr" & ChrW$(&H00EA) & "n trang chi" & ChrW$(&H1EBF) & "u, ho" & ChrW$(&H1EB7) & "c c" & ChrW$(&H00F4) & "ng th" & ChrW$(&H1EE9) & "c "
            res = res & ChrW$(&H0111) & ChrW$(&H00E3) & " ch" & ChrW$(&H1ECD) & "n tr" & ChrW$(&H1EDF) & " l" & ChrW$(&H1EA1) & "i v" & ChrW$(&H0103) & "n b" & ChrW$(&H1EA3) & "n LaTeX."
        Case "ribbon.btnToggleTikz.label"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i TikZ"
        Case "ribbon.btnToggleTikz.screentip"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n " & ChrW$(&H0111) & ChrW$(&H1ED5) & "i TikZ"
        Case "ribbon.btnToggleTikz.supertip"
            res = ""
            res = res & "Chuy" & ChrW$(&H1EC3) & "n m" & ChrW$(&H00E3) & " TikZ " & ChrW$(&H0111) & ChrW$(&H00E3) & " ch" & ChrW$(&H1ECD) & "n th" & ChrW$(&H00E0) & "nh h" & ChrW$(&H00EC) & "nh tr"
            res = res & ChrW$(&H00EA) & "n trang chi" & ChrW$(&H1EBF) & "u, ho" & ChrW$(&H1EB7) & "c thay c" & ChrW$(&H00E1) & "c h" & ChrW$(&H00EC) & "nh TikZ " & ChrW$(&H0111) & ChrW$(&H00E3) & " ch"
            res = res & ChrW$(&H1ECD) & "n b" & ChrW$(&H1EB1) & "ng m" & ChrW$(&H00E3) & " ngu" & ChrW$(&H1ED3) & "n."
    End Select
    LookupAddinText_vi = res
End Function

Private Function LookupAddinText_ru(ByVal key As String) As String
    Dim res As String
    Select Case key
        Case "dialog.action_busy"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & " " & ChrW$(&H0443)
            res = res & ChrW$(&H0436) & ChrW$(&H0435) & " " & ChrW$(&H0432) & ChrW$(&H044B) & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H043B) & ChrW$(&H043D) & ChrW$(&H044F) & ChrW$(&H0435) & ChrW$(&H0442)
            res = res & ChrW$(&H0441) & ChrW$(&H044F) & ". " & ChrW$(&H0414) & ChrW$(&H043E) & ChrW$(&H0436) & ChrW$(&H0434) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H0441) & ChrW$(&H044C)
            res = res & " " & ChrW$(&H0435) & ChrW$(&H0433) & ChrW$(&H043E) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0448) & ChrW$(&H0435)
            res = res & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & "."
        Case "dialog.bridge_request_failed"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0448) & ChrW$(&H0438) & ChrW$(&H0431) & ChrW$(&H043A) & ChrW$(&H0430) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H043E)
            res = res & ChrW$(&H0441) & ChrW$(&H0430) & " " & ChrW$(&H043A) & " " & ChrW$(&H043C) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0443) & " EqnTide."
        Case "dialog.bridge_unavailable"
            res = ""
            res = res & "EqnTide desktop " & ChrW$(&H043D) & ChrW$(&H0435) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0449) & ChrW$(&H0435) & ChrW$(&H043D) & " "
            res = res & ChrW$(&H0438) & ChrW$(&H043B) & ChrW$(&H0438) & " " & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0443) & ChrW$(&H043F)
            res = res & ChrW$(&H0435) & ChrW$(&H043D) & ". " & ChrW$(&H0417) & ChrW$(&H0430) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435)
            res = res & " EqnTide " & ChrW$(&H0438) & " " & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0442) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435)
            res = res & " " & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H043F) & ChrW$(&H044B) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0443) & "."
        Case "dialog.converted"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H043D) & ChrW$(&H043E)
        Case "dialog.edit_failed"
            res = ""
            res = res & ChrW$(&H041D) & ChrW$(&H0435) & " " & ChrW$(&H0443) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043B) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H044C) & " " & ChrW$(&H043E)
            res = res & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0432)
            res = res & ChrW$(&H0430) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443) & "."
        Case "dialog.edit_invalid_picture_metadata"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0435) & " " & ChrW$(&H0438) & ChrW$(&H0437)
            res = res & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0436) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " " & ChrW$(&H043D) & ChrW$(&H0435)
            res = res & " " & ChrW$(&H0441) & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0436) & ChrW$(&H0438) & ChrW$(&H0442) & " " & ChrW$(&H043C) & ChrW$(&H0435)
            res = res & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0445) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " EqnTide."
        Case "dialog.edit_multiple_selected"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043E) & " " & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H0441) & ChrW$(&H043A)
            res = res & ChrW$(&H043E) & ChrW$(&H043B) & ChrW$(&H044C) & ChrW$(&H043A) & ChrW$(&H043E) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H044A) & ChrW$(&H0435) & ChrW$(&H043A) & ChrW$(&H0442)
            res = res & ChrW$(&H043E) & ChrW$(&H0432) & ". " & ChrW$(&H0414) & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A)
            res = res & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " " & ChrW$(&H0432) & ChrW$(&H044B)
            res = res & ChrW$(&H0431) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H043D) & ChrW$(&H043E) & " "
            res = res & ChrW$(&H0438) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0436) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " "
            res = res & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " EqnTide."
        Case "dialog.edit_select_single_equation"
            res = ""
            res = res & ChrW$(&H0414) & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440)
            res = res & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " " & ChrW$(&H0432) & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0435) & ChrW$(&H0440)
            res = res & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H043D) & ChrW$(&H043E) & " " & ChrW$(&H0438) & ChrW$(&H0437) & ChrW$(&H043E)
            res = res & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0436) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " EqnTide. " & ChrW$(&H0414) & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H0435)
            res = res & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " "
            res = res & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043A) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & " LaTeX " & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H043F) & ChrW$(&H043E)
            res = res & ChrW$(&H043B) & ChrW$(&H044C) & ChrW$(&H0437) & ChrW$(&H0443) & ChrW$(&H0439) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H00AB) & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435)
            res = res & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0442) & ChrW$(&H044C) & " LaTeX"
            res = res & ChrW$(&H00BB) & "."
        Case "dialog.edit_select_single_tikz"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0438)
            res = res & ChrW$(&H043D) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0443) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H043A) & " TikZ " & ChrW$(&H0434) & ChrW$(&H043B)
            res = res & ChrW$(&H044F) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0432)
            res = res & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & ". " & ChrW$(&H0414) & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H0435)
            res = res & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " "
            res = res & ChrW$(&H043A) & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0430) & " TikZ " & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H043B) & ChrW$(&H044C)
            res = res & ChrW$(&H0437) & ChrW$(&H0443) & ChrW$(&H0439) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H00AB) & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431)
            res = res & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0442) & ChrW$(&H044C) & " TikZ" & ChrW$(&H00BB) & "."
        Case "dialog.found"
            res = ""
            res = res & ChrW$(&H041D) & ChrW$(&H0430) & ChrW$(&H0439) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H043E)
        Case "dialog.insert_failed"
            res = ""
            res = res & ChrW$(&H041D) & ChrW$(&H0435) & " " & ChrW$(&H0443) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043B) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H044C) & " " & ChrW$(&H0432)
            res = res & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C)
            res = res & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443) & "."
        Case "dialog.no_active_slide"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0439) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430)
            res = res & ChrW$(&H0439) & ChrW$(&H0434) & " " & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0437) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0446)
            res = res & ChrW$(&H0438) & ChrW$(&H0438) & " " & ChrW$(&H043F) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434)
            res = res & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435)
            res = res & ChrW$(&H043C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & "."
        Case "dialog.omml_unsupported_in_slides"
            res = ""
            res = res & ChrW$(&H0412) & " PowerPoint " & ChrW$(&H0432) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B)
            res = res & ChrW$(&H0435) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " OMML " & ChrW$(&H043D) & ChrW$(&H0435) & " "
            res = res & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0436) & ChrW$(&H0438) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H044E)
            res = res & ChrW$(&H0442) & ChrW$(&H0441) & ChrW$(&H044F) & "."
        Case "dialog.skipped"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0441) & ChrW$(&H043A) & ChrW$(&H0438) & " / " & ChrW$(&H041E) & ChrW$(&H0448)
            res = res & ChrW$(&H0438) & ChrW$(&H0431) & ChrW$(&H043A) & ChrW$(&H0438)
        Case "dialog.toggle_error"
            res = ""
            res = res & ChrW$(&H041D) & ChrW$(&H0435) & " " & ChrW$(&H0443) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043B) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H044C) & " " & ChrW$(&H043F)
            res = res & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0442)
            res = res & ChrW$(&H044C) & " LaTeX."
        Case "dialog.toggle_failed"
            res = ""
            res = res & ChrW$(&H041D) & ChrW$(&H0435) & " " & ChrW$(&H0443) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043B) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H044C) & " " & ChrW$(&H043F)
            res = res & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0442)
            res = res & ChrW$(&H044C) & " " & ChrW$(&H043D) & ChrW$(&H0438) & " " & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0439) & " " & ChrW$(&H0444) & ChrW$(&H043E)
            res = res & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & "."
        Case "dialog.toggle_nothing_found"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H043E) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H043A) & ChrW$(&H0443)
            res = res & ChrW$(&H0440) & ChrW$(&H0441) & ChrW$(&H043E) & ChrW$(&H0440) & " " & ChrW$(&H0432) & ChrW$(&H043D) & ChrW$(&H0443) & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H044C) & " "
            res = res & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " LaTeX " & ChrW$(&H0441) & " " & ChrW$(&H0440) & ChrW$(&H0430)
            res = res & ChrW$(&H0437) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H043B) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043B) & ChrW$(&H044F) & ChrW$(&H043C) & ChrW$(&H0438) & " "
            res = res & ChrW$(&H0438) & ChrW$(&H043B) & ChrW$(&H0438) & " " & ChrW$(&H0432) & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435)
            res = res & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443) & " EqnTide."
        Case "dialog.toggle_partial"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " LaTeX " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0448) & ChrW$(&H0435)
            res = res & ChrW$(&H043D) & ChrW$(&H043E) & " " & ChrW$(&H0441) & " " & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0441) & ChrW$(&H043A)
            res = res & ChrW$(&H0430) & ChrW$(&H043C) & ChrW$(&H0438) & " " & ChrW$(&H0438) & ChrW$(&H043B) & ChrW$(&H0438) & " " & ChrW$(&H043E) & ChrW$(&H0448) & ChrW$(&H0438) & ChrW$(&H0431)
            res = res & ChrW$(&H043A) & ChrW$(&H0430) & ChrW$(&H043C) & ChrW$(&H0438) & "."
        Case "dialog.toggle_recovery_stopped"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " LaTeX " & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0432)
            res = res & ChrW$(&H043B) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H043E) & " " & ChrW$(&H0438) & ChrW$(&H0437) & "-" & ChrW$(&H0437) & ChrW$(&H0430) & " " & ChrW$(&H0438) & ChrW$(&H0437)
            res = res & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430) & ChrW$(&H0439)
            res = res & ChrW$(&H0434) & ChrW$(&H0430) & " " & ChrW$(&H0438) & ChrW$(&H043B) & ChrW$(&H0438) & " " & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0445)
            res = res & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0438) & ChrW$(&H043C) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0438) & " " & ChrW$(&H0432) & ChrW$(&H043E) & ChrW$(&H0441)
            res = res & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H043B) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " "
            res = res & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H043B) & ChrW$(&H043E) & ChrW$(&H0436) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & "."
        Case "dialog.toggle_unsupported_formula"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H043E) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0449) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H043D) & ChrW$(&H0435)
            res = res & ChrW$(&H043F) & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0436) & ChrW$(&H0438) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0435)
            res = res & ChrW$(&H043C) & ChrW$(&H0430) & ChrW$(&H044F) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0430) & "."
        Case "dialog.uri_handler_missing"
            res = ""
            res = res & ChrW$(&H0423) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & " EqnTide desktop "
            res = res & ChrW$(&H0438) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0433) & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H0438)
            res = res & ChrW$(&H0440) & ChrW$(&H0443) & ChrW$(&H0439) & ChrW$(&H0442) & ChrW$(&H0435) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0431) & ChrW$(&H043E)
            res = res & ChrW$(&H0442) & ChrW$(&H0447) & ChrW$(&H0438) & ChrW$(&H043A) & " URI."
        Case "ribbon.EqnTideEqGroup.label"
            res = ""
            res = res & ChrW$(&H0424) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B)
        Case "ribbon.EqnTideTikzGroup.label"
            res = ""
            res = res & "TikZ"
        Case "ribbon.EqnTideToolsGroup.label"
            res = ""
            res = res & ChrW$(&H0418) & ChrW$(&H043D) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H0443) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0442) & ChrW$(&H044B)
        Case "ribbon.btnBatchConverter.label"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0435) & ChrW$(&H0442) & ChrW$(&H043D) & ChrW$(&H0430) & ChrW$(&H044F) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440)
            res = res & ChrW$(&H0430) & ChrW$(&H0431) & ChrW$(&H043E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0430)
        Case "ribbon.btnBatchConverter.screentip"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0435) & ChrW$(&H0442) & ChrW$(&H043D) & ChrW$(&H0430) & ChrW$(&H044F) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440)
            res = res & ChrW$(&H0430) & ChrW$(&H0431) & ChrW$(&H043E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0430)
        Case "ribbon.btnBatchConverter.supertip"
            res = ""
            res = res & ChrW$(&H0417) & ChrW$(&H0430) & ChrW$(&H043F) & ChrW$(&H0443) & ChrW$(&H0441) & ChrW$(&H043A) & ChrW$(&H0430) & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H043D) & ChrW$(&H0430)
            res = res & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H043E) & ChrW$(&H043B) & ChrW$(&H044C) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0439) & " " & ChrW$(&H043A) & ChrW$(&H043E) & ChrW$(&H043D)
            res = res & ChrW$(&H0432) & ChrW$(&H0435) & ChrW$(&H0440) & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H0440) & " " & ChrW$(&H0434) & ChrW$(&H043E) & ChrW$(&H043A) & ChrW$(&H0443) & ChrW$(&H043C)
            res = res & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0442) & ChrW$(&H043E) & ChrW$(&H0432) & " " & ChrW$(&H0434) & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H043F) & ChrW$(&H0430)
            res = res & ChrW$(&H043A) & ChrW$(&H0435) & ChrW$(&H0442) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0439) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0431)
            res = res & ChrW$(&H043E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0438) & "."
        Case "ribbon.btnEditEquation.label"
            res = ""
            res = res & ChrW$(&H0418) & ChrW$(&H0437) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443)
        Case "ribbon.btnEditEquation.screentip"
            res = ""
            res = res & ChrW$(&H0418) & ChrW$(&H0437) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443)
        Case "ribbon.btnEditEquation.supertip"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0440) & ChrW$(&H044B) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H0432) & ChrW$(&H044B)
            res = res & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H0435) & " " & ChrW$(&H0438) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0431)
            res = res & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0436) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C)
            res = res & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " EqnTide " & ChrW$(&H0432) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442)
            res = res & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H0435) & ". " & ChrW$(&H0420) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H0438) & ChrW$(&H0440)
            res = res & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0435) & " " & ChrW$(&H0432) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0440) & ChrW$(&H043E)
            res = res & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0445) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B)
            res = res & " OMML " & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H043E) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0443) & ChrW$(&H043F) & ChrW$(&H043D) & ChrW$(&H043E) & "."
        Case "ribbon.btnEditTikz.label"
            res = ""
            res = res & ChrW$(&H0418) & ChrW$(&H0437) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " TikZ"
        Case "ribbon.btnEditTikz.screentip"
            res = ""
            res = res & ChrW$(&H0418) & ChrW$(&H0437) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " TikZ"
        Case "ribbon.btnEditTikz.supertip"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0440) & ChrW$(&H044B) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H0432) & ChrW$(&H044B)
            res = res & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0439) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0443)
            res = res & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H043A) & " TikZ " & ChrW$(&H0432) & " " & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442)
            res = res & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H0435) & " EqnTide " & ChrW$(&H0438) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H044F)
            res = res & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H0435) & ChrW$(&H0433) & ChrW$(&H043E) & " " & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430)
            res = res & ChrW$(&H0439) & ChrW$(&H0434) & ChrW$(&H0435) & " " & ChrW$(&H043F) & ChrW$(&H0440) & ChrW$(&H0438) & " " & ChrW$(&H0441) & ChrW$(&H043E) & ChrW$(&H0445) & ChrW$(&H0440)
            res = res & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H0438) & "."
        Case "ribbon.btnInsertEquation.label"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443)
        Case "ribbon.btnInsertEquation.screentip"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H0443)
        Case "ribbon.btnInsertEquation.supertip"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0440) & ChrW$(&H044B) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0435) & ChrW$(&H0442) & " EqnTide desktop " & ChrW$(&H0434)
            res = res & ChrW$(&H043B) & ChrW$(&H044F) & " " & ChrW$(&H0432) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H043A) & ChrW$(&H0438) & " " & ChrW$(&H043D)
            res = res & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H043E) & ChrW$(&H0439) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B)
            res = res & " " & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430) & ChrW$(&H0439) & ChrW$(&H0434) & "."
        Case "ribbon.btnInsertTikz.label"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441)
            res = res & ChrW$(&H0443) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H043A) & " TikZ"
        Case "ribbon.btnInsertTikz.screentip"
            res = ""
            res = res & ChrW$(&H0412) & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H044C) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441)
            res = res & ChrW$(&H0443) & ChrW$(&H043D) & ChrW$(&H043E) & ChrW$(&H043A) & " TikZ"
        Case "ribbon.btnInsertTikz.supertip"
            res = ""
            res = res & ChrW$(&H041E) & ChrW$(&H0442) & ChrW$(&H043A) & ChrW$(&H0440) & ChrW$(&H044B) & ChrW$(&H0432) & ChrW$(&H0430) & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H0440) & ChrW$(&H0435)
            res = res & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043A) & ChrW$(&H0442) & ChrW$(&H043E) & ChrW$(&H0440) & " TikZ EqnTide " & ChrW$(&H0434) & ChrW$(&H043B) & ChrW$(&H044F) & " "
            res = res & ChrW$(&H0441) & ChrW$(&H043E) & ChrW$(&H0437) & ChrW$(&H0434) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H0438) & ChrW$(&H044F) & " " & ChrW$(&H0438) & " " & ChrW$(&H0432)
            res = res & ChrW$(&H0441) & ChrW$(&H0442) & ChrW$(&H0430) & ChrW$(&H0432) & ChrW$(&H043A) & ChrW$(&H0438) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0443) & ChrW$(&H043D)
            res = res & ChrW$(&H043A) & ChrW$(&H0430) & " " & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043A) & ChrW$(&H0443) & ChrW$(&H0449) & ChrW$(&H0438)
            res = res & ChrW$(&H0439) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430) & ChrW$(&H0439) & ChrW$(&H0434) & "."
        Case "ribbon.btnToggleLatex.label"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H0442) & ChrW$(&H044C) & " LaTeX"
        Case "ribbon.btnToggleLatex.screentip"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H0442) & ChrW$(&H044C) & " LaTeX"
        Case "ribbon.btnToggleLatex.supertip"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H0443) & ChrW$(&H0435) & ChrW$(&H0442) & " "
            res = res & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043A) & ChrW$(&H0441) & ChrW$(&H0442) & " " & ChrW$(&H0432) & " " & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H0434)
            res = res & ChrW$(&H0435) & ChrW$(&H043B) & ChrW$(&H0438) & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043B) & ChrW$(&H044F) & ChrW$(&H0445) & " $...$ " & ChrW$(&H0438) & ChrW$(&H043B)
            res = res & ChrW$(&H0438) & " \[...\] " & ChrW$(&H0432) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440) & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " "
            res = res & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430) & ChrW$(&H0439) & ChrW$(&H0434) & ChrW$(&H0435) & ", " & ChrW$(&H0430) & " " & ChrW$(&H0432)
            res = res & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0435) & " " & ChrW$(&H0444) & ChrW$(&H043E) & ChrW$(&H0440)
            res = res & ChrW$(&H043C) & ChrW$(&H0443) & ChrW$(&H043B) & ChrW$(&H044B) & " " & ChrW$(&H2014) & " " & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0442)
            res = res & ChrW$(&H043D) & ChrW$(&H043E) & " " & ChrW$(&H0432) & " " & ChrW$(&H0442) & ChrW$(&H0435) & ChrW$(&H043A) & ChrW$(&H0441) & ChrW$(&H0442) & " LaTeX."
        Case "ribbon.btnToggleTikz.label"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H0442) & ChrW$(&H044C) & " TikZ"
        Case "ribbon.btnToggleTikz.screentip"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H043E) & ChrW$(&H0432) & ChrW$(&H0430)
            res = res & ChrW$(&H0442) & ChrW$(&H044C) & " TikZ"
        Case "ribbon.btnToggleTikz.supertip"
            res = ""
            res = res & ChrW$(&H041F) & ChrW$(&H0440) & ChrW$(&H0435) & ChrW$(&H043E) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H0437) & ChrW$(&H0443) & ChrW$(&H0435) & ChrW$(&H0442) & " "
            res = res & ChrW$(&H0432) & ChrW$(&H044B) & ChrW$(&H0434) & ChrW$(&H0435) & ChrW$(&H043B) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0439) & " " & ChrW$(&H043A)
            res = res & ChrW$(&H043E) & ChrW$(&H0434) & " TikZ " & ChrW$(&H0432) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0443) & ChrW$(&H043D) & ChrW$(&H043A) & ChrW$(&H0438) & " "
            res = res & ChrW$(&H043D) & ChrW$(&H0430) & " " & ChrW$(&H0441) & ChrW$(&H043B) & ChrW$(&H0430) & ChrW$(&H0439) & ChrW$(&H0434) & ChrW$(&H0435) & " " & ChrW$(&H0438) & ChrW$(&H043B)
            res = res & ChrW$(&H0438) & " " & ChrW$(&H0437) & ChrW$(&H0430) & ChrW$(&H043C) & ChrW$(&H0435) & ChrW$(&H043D) & ChrW$(&H044F) & ChrW$(&H0435) & ChrW$(&H0442) & " " & ChrW$(&H0432)
            res = res & ChrW$(&H044B) & ChrW$(&H0431) & ChrW$(&H0440) & ChrW$(&H0430) & ChrW$(&H043D) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H0435) & " " & ChrW$(&H0440) & ChrW$(&H0438) & ChrW$(&H0441)
            res = res & ChrW$(&H0443) & ChrW$(&H043D) & ChrW$(&H043A) & ChrW$(&H0438) & " TikZ " & ChrW$(&H0438) & ChrW$(&H0445) & " " & ChrW$(&H0438) & ChrW$(&H0441) & ChrW$(&H0445) & ChrW$(&H043E)
            res = res & ChrW$(&H0434) & ChrW$(&H043D) & ChrW$(&H044B) & ChrW$(&H043C) & " " & ChrW$(&H043A) & ChrW$(&H043E) & ChrW$(&H0434) & ChrW$(&H043E) & ChrW$(&H043C) & "."
    End Select
    LookupAddinText_ru = res
End Function
' END GENERATED ADDIN I18N
