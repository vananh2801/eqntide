Attribute VB_Name = "EqnTideMacros"
Option Explicit

Private Const BRIDGE_ROOT As String = "http://127.0.0.1:17890"
Private Const BRIDGE_URL As String = "http://127.0.0.1:17890/convert/snippet"

' PowerPoint & Office Constants (late-bound; no PowerPoint TypeLib dependency)
Private Const ppSelectionNone As Long = 0
Private Const ppSelectionSlides As Long = 1
Private Const ppSelectionShapes As Long = 2
Private Const ppSelectionText As Long = 3

Private Const msoFalse As Long = 0
Private Const msoTrue As Long = -1
Private Const msoGroup As Long = 6
Private Const msoLinkedPicture As Long = 11
Private Const msoPicture As Long = 13
Private Const msoTextOrientationHorizontal As Long = 1
Private Const ppAutoSizeShapeToFitText As Long = 1

Private Const BRIDGE_ERR_NONE As Long = 0
Private Const BRIDGE_ERR_HTTP As Long = 1
Private Const BRIDGE_ERR_CONNECT As Long = 2

#If VBA7 Then
Private Declare PtrSafe Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
#Else
Private Declare Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
#End If

Private m_CachedBridgeToken As String
Private m_SnippetHttp As Object

' =========================================================================
' Ribbon Callbacks & Add-in Entry Point
' =========================================================================

Public Sub RibbonInsertEquation(control As IRibbonControl)
    InsertEquationMacro
End Sub

Public Sub RibbonEditEquation(control As IRibbonControl)
    EditEquationMacro
End Sub

Public Sub RibbonToggleLatex(control As IRibbonControl)
    ToggleLatexMacro
End Sub

Public Sub RibbonBatchConverter(control As IRibbonControl)
    BatchConverterMacro
End Sub

Public Sub Auto_Open()
    ' PowerPoint loads the global .ppam add-in and customUI14 ribbon automatically.
End Sub

' =========================================================================
' Core Macros: Insert, Edit, Toggle LaTeX, Batch Converter
' =========================================================================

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
    MsgBox "Please install EqnTide desktop and register its URI handler.", vbExclamation, "EqnTide"
End Sub

Public Sub ToggleLatexMacro()
    On Error GoTo ToggleError

    Dim slide As Object
    Set slide = GetActiveSlide()
    If slide Is Nothing Then
        MsgBox "Open a presentation slide before toggling equations.", vbInformation, "EqnTide"
        Exit Sub
    End If

    Dim sel As Object
    Set sel = ActiveWindow.Selection
    Dim selType As Long
    selType = sel.Type

    Dim batchFound As Long, batchConverted As Long
    Dim bridgeAborted As Boolean, lastHttpErr As String

    If selType = ppSelectionText Then
        ToggleSelectionText slide, sel, batchFound, batchConverted, bridgeAborted, lastHttpErr
    ElseIf selType = ppSelectionShapes Then
        ToggleSelectedShapes slide, sel, batchFound, batchConverted, bridgeAborted, lastHttpErr
    Else
        MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
        Exit Sub
    End If

    If Not bridgeAborted Then
        If batchFound > 1 Then
            MsgBox "Toggle LaTeX Succeeded!" & vbCrLf & vbCrLf & _
                   "Found: " & batchFound & vbCrLf & _
                   "Converted: " & batchConverted & vbCrLf & _
                   "Errors: " & (batchFound - batchConverted), vbInformation, "EqnTide"
        ElseIf batchFound = 1 And batchConverted = 0 And Len(lastHttpErr) > 0 Then
            MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
        End If
    End If
    Exit Sub

ToggleError:
    MsgBox "Error in Toggle LaTeX: " & Err.Description, vbExclamation, "EqnTide"
End Sub

' =========================================================================
' Toggle LaTeX Handlers (Text Selection & Shape Selection)
' =========================================================================

Private Sub ToggleSelectionText( _
    ByVal slide As Object, _
    ByVal sel As Object, _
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
        MsgBox "Place the cursor inside a textbox formula or select an equation.", vbInformation, "EqnTide"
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

    Dim targetMode As String
    Dim handled As Boolean
    handled = ConvertDelimitedLatexInTextRange( _
        slide, parentShape, fullTr, scopeTr, atCaret, caretPos, _
        targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr _
    )
    If bridgeAborted Or handled Then Exit Sub

    ' Check for inline OMML MathZones overlapping the selection or cursor
    Dim mathZones As Object
    On Error Resume Next
    Set mathZones = parentShape.TextFrame2.TextRange.MathZones
    On Error GoTo 0
    If Not mathZones Is Nothing Then
        If mathZones.Count > 0 Then
            Dim selStart As Long, selEnd As Long
            selStart = selTr.Start
            selEnd = selTr.Start + selTr.Length
            Dim mzList() As Object
            ReDim mzList(1 To mathZones.Count)
            Dim mzCount As Long, idx As Long, mz As Object
            Dim mzStart As Long, mzEnd As Long
            mzCount = 0
            For idx = 1 To mathZones.Count
                Set mz = parentShape.TextFrame2.TextRange.MathZones(idx, 1)
                mzStart = mz.Start
                mzEnd = mzStart + mz.Length
                If atCaret Then
                    If caretPos >= mzStart And caretPos <= mzEnd Then
                        mzCount = mzCount + 1
                        Set mzList(mzCount) = mz
                    End If
                Else
                    If mzEnd > selStart And mzStart < selEnd Then
                        mzCount = mzCount + 1
                        Set mzList(mzCount) = mz
                    End If
                End If
            Next idx

            If mzCount > 0 Then
                For idx = mzCount To 1 Step -1
                    ConvertMathZoneToLatex parentShape, mzList(idx), batchFound, batchConverted, bridgeAborted, lastHttpErr
                    If bridgeAborted Then Exit Sub
                Next idx
                Exit Sub
            End If
        End If
    End If

    ' If non-empty selection without delimiters and without MathZones, treat as raw LaTeX
    If Not atCaret Then
        Dim rawSel As String
        rawSel = Trim$(selTr.Text)
        Do While Len(rawSel) > 0 And (Right$(rawSel, 1) = vbCr Or Right$(rawSel, 1) = vbLf)
            rawSel = Left$(rawSel, Len(rawSel) - 1)
        Loop
        rawSel = Trim$(rawSel)
        If Len(rawSel) > 0 And Len(rawSel) <= 2000 Then
            If Len(targetMode) = 0 Then targetMode = QueryBridgeTargetMode()
            ConvertSingleLatexSlice slide, parentShape, selTr, rawSel, targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr
            If Not bridgeAborted And batchConverted > 0 And targetMode = "mathtype" Then
                DeleteShapeIfEmptyText parentShape
            End If
            Exit Sub
        End If
    End If

    MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
End Sub

Private Sub ToggleSelectedShapes( _
    ByVal slide As Object, _
    ByVal sel As Object, _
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
        MsgBox "Select an equation shape or delimited LaTeX textbox.", vbInformation, "EqnTide"
        Exit Sub
    End If

    Dim shapes() As Object
    ReDim shapes(1 To shpCount)
    Dim idx As Long
    For idx = 1 To shpCount
        Set shapes(idx) = shpRange.Item(idx)
    Next idx

    Dim targetMode As String
    Dim anyHandled As Boolean
    Dim shp As Object
    For idx = 1 To shpCount
        Set shp = shapes(idx)
        If shp.Type = msoPicture Or shp.Type = msoLinkedPicture Then
            If IsEqnTidePictureShape(shp) Then
                anyHandled = True
                ConvertPictureShapeToLatex slide, shp, batchFound, batchConverted, bridgeAborted, lastHttpErr
                If bridgeAborted Then Exit Sub
            End If
        ElseIf ShapeHasTextFrame(shp) Then
            Dim fullTr As Object
            Set fullTr = shp.TextFrame.TextRange
            Dim hadTextMatch As Boolean
            hadTextMatch = ConvertDelimitedLatexInTextRange( _
                slide, shp, fullTr, fullTr, False, 1, _
                targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr _
            )
            If bridgeAborted Then Exit Sub
            If hadTextMatch Then
                anyHandled = True
            Else
                Dim mathZones As Object
                Set mathZones = Nothing
                On Error Resume Next
                Set mathZones = shp.TextFrame2.TextRange.MathZones
                On Error GoTo 0
                If Not mathZones Is Nothing Then
                    If mathZones.Count > 0 Then
                        anyHandled = True
                        Dim mzList() As Object
                        ReDim mzList(1 To mathZones.Count)
                        Dim mzIdx As Long
                        For mzIdx = 1 To mathZones.Count
                            Set mzList(mzIdx) = shp.TextFrame2.TextRange.MathZones(mzIdx, 1)
                        Next mzIdx
                        For mzIdx = mathZones.Count To 1 Step -1
                            ConvertMathZoneToLatex shp, mzList(mzIdx), batchFound, batchConverted, bridgeAborted, lastHttpErr
                            If bridgeAborted Then Exit Sub
                        Next mzIdx
                    End If
                End If
            End If
        End If
    Next idx

    If Not anyHandled Then
        MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
    End If
End Sub

Private Function ConvertDelimitedLatexInTextRange( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal fullTr As Object, _
    ByVal scopeTr As Object, _
    ByVal atCaret As Boolean, _
    ByVal caretPos As Long, _
    ByRef targetMode As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
) As Boolean
    Dim scopeText As String
    scopeText = scopeTr.Text
    If Len(scopeText) = 0 Then Exit Function

    Dim reg As Object
    Set reg = CreateObject("VBScript.RegExp")
    reg.Global = True
    reg.IgnoreCase = True
    reg.MultiLine = True
    reg.Pattern = "(\$\$[\s\S]+?\$\$|\\\[[\s\S]+?\\\]|\\\([^\r\n\x0B]+?\\\)|\$(?!\$)(?:\\.|[^$\\\r\n])+\$)"

    Dim matches As Object
    Set matches = reg.Execute(MaskEscapedLatexDollars(scopeText))
    If matches.Count = 0 Then Exit Function

    Dim matchValues() As String
    Dim matchStarts() As Long
    Dim matchLengths() As Long
    ReDim matchValues(0 To matches.Count - 1)
    ReDim matchStarts(0 To matches.Count - 1)
    ReDim matchLengths(0 To matches.Count - 1)

    Dim validCount As Long
    validCount = 0
    Dim scopeBaseStart As Long
    scopeBaseStart = scopeTr.Start

    Dim m As Object, rawMatch As String, subTr As Object
    Dim minSearch As Long
    minSearch = scopeBaseStart
    For Each m In matches
        rawMatch = Mid$(scopeText, m.FirstIndex + 1, m.Length)
        If IsValidLatexMatch(rawMatch) Then
            Set subTr = ResolvePptMatchRange(fullTr, rawMatch, scopeBaseStart + m.FirstIndex, minSearch)
            If Not subTr Is Nothing Then
                matchValues(validCount) = rawMatch
                matchStarts(validCount) = subTr.Start
                matchLengths(validCount) = subTr.Length
                minSearch = subTr.Start + subTr.Length
                validCount = validCount + 1
            End If
        End If
    Next m

    If validCount = 0 Then Exit Function

    If Len(targetMode) = 0 Then targetMode = QueryBridgeTargetMode()

    Dim idx As Long, mStart As Long, mEnd As Long, cleanLatex As String
    For idx = validCount - 1 To 0 Step -1
        mStart = matchStarts(idx)
        mEnd = mStart + matchLengths(idx)
        If Not atCaret Or (caretPos >= mStart And caretPos <= mEnd) Then
            Set subTr = fullTr.Characters(mStart, matchLengths(idx))
            If subTr.Text = matchValues(idx) Then
                cleanLatex = StripDelimiters(matchValues(idx))
                ConvertSingleLatexSlice slide, parentShape, subTr, cleanLatex, targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr
                ConvertDelimitedLatexInTextRange = True
                If bridgeAborted Then Exit Function
                If atCaret Then Exit For
            End If
        End If
    Next idx

    If targetMode = "mathtype" And batchConverted > 0 Then
        DeleteShapeIfEmptyText parentShape
    End If
End Function

Private Sub ConvertSingleLatexSlice( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal subTr As Object, _
    ByVal rawLatex As String, _
    ByVal targetMode As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    batchFound = batchFound + 1
    Dim fontPt As Single
    fontPt = ResolveTextRangeFontSize(subTr, parentShape)

    Dim errKind As Long, respJson As String
    respJson = CallBridgeSnippet(rawLatex, "latex", "picture", fontPt, False, errKind, lastHttpErr)
    If errKind = BRIDGE_ERR_CONNECT Then
        bridgeAborted = True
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

    Dim leftPt As Single, topPt As Single
    ResolveTextRangeCoords subTr, parentShape, leftPt, topPt
    InsertPictureEquation slide, leftPt, topPt, emfPath, pngPath, widthPt, heightPt, mathmlVal, latexVal, fontPt, depthPt
    subTr.Delete
    batchConverted = batchConverted + 1
End Sub

Private Sub ConvertPictureShapeToLatex( _
    ByVal slide As Object, _
    ByVal shp As Object, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    batchFound = batchFound + 1
    Dim mml As String, ltx As String, fontPt As Single, depthPt As Single, eqMode As String
    ReadShapeMetadata shp, mml, ltx, fontPt, depthPt, eqMode

    If Len(ltx) = 0 And Len(mml) > 0 Then
        Dim errKind As Long, respJson As String
        respJson = CallBridgeSnippet(mml, "mathml", "latex", fontPt, False, errKind, lastHttpErr)
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
            Exit Sub
        End If
        If Len(respJson) > 0 Then
            ltx = ExtractJsonField(respJson, "result")
        End If
    End If
    If Len(ltx) = 0 Then Exit Sub

    Dim leftPt As Single, topPt As Single, boxW As Single, boxH As Single
    leftPt = shp.Left
    topPt = shp.Top
    boxW = shp.Width + 24
    If boxW < 140 Then boxW = 140
    boxH = shp.Height + 12
    If boxH < 36 Then boxH = 36
    shp.Delete

    Dim tb As Object
    Set tb = slide.Shapes.AddTextbox(msoTextOrientationHorizontal, leftPt, topPt, boxW, boxH)
    On Error Resume Next
    tb.TextFrame.WordWrap = msoTrue
    tb.TextFrame.AutoSize = ppAutoSizeShapeToFitText
    tb.TextFrame.TextRange.Text = "$" & ltx & "$"
    tb.TextFrame.TextRange.Font.Size = fontPt
    On Error GoTo 0
    batchConverted = batchConverted + 1
End Sub

Private Sub ConvertMathZoneToLatex( _
    ByVal parentShape As Object, _
    ByVal mz As Object, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    MsgBox "Editing native OMML equations is not supported in PowerPoint.", vbInformation, "EqnTide"
    bridgeAborted = True

End Sub

' =========================================================================
' Native Desktop Editor Session Flow (Insert & Edit)
' =========================================================================

Private Sub EditInNativeDesktop(ByVal editExisting As Boolean)
    On Error GoTo EditError

    Dim slide As Object
    Set slide = GetActiveSlide()
    If slide Is Nothing Then
        MsgBox "Open a presentation slide before editing equations.", vbInformation, "EqnTide"
        Exit Sub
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
    Dim insertLeft As Single, insertTop As Single
    Dim hasSavedTextCursor As Boolean

    inputFormat = "mathml"
    editKind = "insert"

    If editExisting Then
        If selType = ppSelectionShapes Then
            If sel.ShapeRange.Count <> 1 Then
                MsgBox "Select a single EqnTide equation or place the cursor inside a formula.", vbInformation, "EqnTide"
                Exit Sub
            End If
            Set targetShape = sel.ShapeRange.Item(1)
            If targetShape.Type = msoPicture Or targetShape.Type = msoLinkedPicture Then
                If Not IsEqnTidePictureShape(targetShape) Then
                    MsgBox "Selected shape is not an EqnTide equation.", vbInformation, "EqnTide"
                    Exit Sub
                End If
                Dim picDepth As Single, picMode As String, picLatex As String, picMathml As String
                ReadShapeMetadata targetShape, picMathml, picLatex, fontPt, picDepth, picMode
                If Len(picMathml) > 0 Then
                    inputData = picMathml
                    inputFormat = "mathml"
                ElseIf Len(picLatex) > 0 Then
                    inputData = picLatex
                    inputFormat = "latex"
                Else
                    MsgBox "Selected picture does not contain EqnTide equation metadata.", vbInformation, "EqnTide"
                    Exit Sub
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
                        MsgBox "Editing native OMML equations is not supported in PowerPoint.", vbInformation, "EqnTide"
                        Exit Sub
                    End If
                End If
                If editKind <> "mathzone" Then
                    Dim shpText As String
                    shpText = Trim$(parentShape.TextFrame.TextRange.Text)
                    If HasLatexDelimiters(shpText) And IsValidLatexMatch(shpText) Then
                        inputData = StripDelimiters(shpText)
                        inputFormat = "latex"
                        initialMode = QueryBridgeTargetMode()
                        editKind = "shape_text"
                        Set targetSubRange = parentShape.TextFrame.TextRange
                        fontPt = ResolveTextRangeFontSize(targetSubRange, parentShape)
                        insertLeft = parentShape.Left
                        insertTop = parentShape.Top
                    Else
                        MsgBox "Selected shape does not contain an EqnTide equation or delimited LaTeX formula.", vbInformation, "EqnTide"
                        Exit Sub
                    End If
                End If
            Else
                MsgBox "Selected shape is not an EqnTide equation.", vbInformation, "EqnTide"
                Exit Sub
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
            If parentShape Is Nothing Or selTr Is Nothing Then
                MsgBox "Place the cursor inside an equation or LaTeX formula to edit.", vbInformation, "EqnTide"
                Exit Sub
            End If
            fontPt = ResolveTextRangeFontSize(selTr, parentShape)
            If Not selTr2 Is Nothing Then Set targetMz = FindMathZoneAtTextRange(parentShape, selTr2)
            If targetMz Is Nothing Then Set targetMz = FindMathZoneAtTextRange(parentShape, selTr)
            If Not targetMz Is Nothing Then
                MsgBox "Editing native OMML equations is not supported in PowerPoint.", vbInformation, "EqnTide"
                Exit Sub
            ElseIf selTr.Length > 0 Then
                Dim selRaw As String
                selRaw = Trim$(selTr.Text)
                If Len(selRaw) = 0 Or Len(selRaw) > 2000 Then
                    MsgBox "Select a valid LaTeX formula or place the cursor in an equation.", vbInformation, "EqnTide"
                    Exit Sub
                End If
                inputData = StripDelimiters(selRaw)
                inputFormat = "latex"
                initialMode = QueryBridgeTargetMode()
                editKind = "text_range"
                Set targetSubRange = selTr
                ResolveTextRangeCoords selTr, parentShape, insertLeft, insertTop
            Else
                Set targetSubRange = FindDelimitedLatexAtCaret(parentShape.TextFrame.TextRange, selTr.Start)
                If targetSubRange Is Nothing Then
                    MsgBox "Place the cursor inside an equation or delimited LaTeX formula to edit, or use Insert Equation.", vbInformation, "EqnTide"
                    Exit Sub
                End If
                inputData = StripDelimiters(targetSubRange.Text)
                inputFormat = "latex"
                initialMode = QueryBridgeTargetMode()
                editKind = "text_range"
                ResolveTextRangeCoords targetSubRange, parentShape, insertLeft, insertTop
            End If
        Else
            MsgBox "Select an EqnTide equation or place the cursor inside an equation or LaTeX formula.", vbInformation, "EqnTide"
            Exit Sub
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

    ' Launch/focus EqnTide desktop editor via URI handler
    CreateObject("WScript.Shell").Run "eqntide://open", 1, False

    ' Resolve target mode synced with Desktop (wait for cold start if needed)
    Dim http As Object, response As String, sessionId As String
    Dim attempts As Long
    If Len(initialMode) = 0 Then
        initialMode = WaitForBridgeTargetMode(20)
    End If

    initialMode = "mathtype"
    For attempts = 1 To 20
        On Error Resume Next
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "POST", BRIDGE_ROOT & "/session/open", False
        http.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader http
        http.send "{""source_app"":""powerpoint"",""data"":" & JsonEscape(inputData) & ",""format"":" & JsonEscape(inputFormat) & ",""target_mode"":" & JsonEscape(initialMode) & ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
        response = ""
        If Err.Number = 0 Then
            If http.Status = 200 Then response = http.responseText
        End If
        Err.Clear
        On Error GoTo EditError
        sessionId = ExtractJsonField(response, "session_id")
        If Len(sessionId) > 0 Then Exit For
        DoEvents
        SleepMs 150
    Next attempts
    If Len(sessionId) = 0 Then Err.Raise vbObjectError + 101, , "The local bridge did not start."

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
        If state = "cancelled" Then Exit Sub
        If state = "ready" Then
            ApplySessionReadyResult slide, response, editKind, targetShape, parentShape, targetSubRange, insertLeft, insertTop, fontPt
            Exit Sub
        End If
        DoEvents
    Loop

EditError:
    Dim message As String
    message = Err.Description
    On Error Resume Next
    If Len(sessionId) > 0 Then
        http.Open "POST", BRIDGE_ROOT & "/session/" & sessionId & "/cancel", False
        http.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader http
        http.send "{}"
    End If
    MsgBox "Cannot complete native editing: " & message, vbExclamation, "EqnTide"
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

        If editKind = "picture" Then
            insertLeft = targetShape.Left
            insertTop = targetShape.Top
            targetShape.Delete
        ElseIf editKind = "text_range" Or editKind = "shape_text" Then
            targetSubRange.Delete
            If IsShapeTextEmpty(parentShape) Then
                insertLeft = parentShape.Left
                insertTop = parentShape.Top
                parentShape.Delete
            End If
        End If

        InsertPictureEquation slide, insertLeft, insertTop, emfPath, pngPath, widthPt, heightPt, mathmlVal, latexVal, outFontPt, depthPt
    Else
        DeleteTempFileQuietly emfPath
        DeleteTempFileQuietly pngPath
        DeleteTempFileQuietly pptxPath
        MsgBox "OMML insertion is not supported in PowerPoint.", vbInformation, "EqnTide"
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

Private Sub InsertPictureEquation( _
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
    ByVal depthPt As Single _
)
    Dim fso As Object
    Set fso = CreateObject("Scripting.FileSystemObject")

    Dim wArg As Single, hArg As Single
    If widthPt > 0 And heightPt > 0 Then
        wArg = widthPt
        hArg = heightPt
    Else
        wArg = -1
        hArg = -1
    End If

    Dim picShape As Object
    If Len(emfPath) > 0 Then
        If fso.FileExists(emfPath) Then
            On Error Resume Next
            Set picShape = slide.Shapes.AddPicture(emfPath, msoFalse, msoTrue, leftPt, topPt, wArg, hArg)
            On Error GoTo 0
        End If
    End If

    If picShape Is Nothing And Len(pngPath) > 0 Then
        If fso.FileExists(pngPath) Then
            Set picShape = slide.Shapes.AddPicture(pngPath, msoFalse, msoTrue, leftPt, topPt, wArg, hArg)
        End If
    End If

    If picShape Is Nothing Then
        DeleteTempFileQuietly emfPath
        DeleteTempFileQuietly pngPath
        Err.Raise vbObjectError + 105, , "Failed to insert equation picture onto slide."
    End If

    On Error Resume Next
    picShape.LockAspectRatio = msoTrue
    If widthPt > 0 And heightPt > 0 Then
        picShape.Width = widthPt
        picShape.Height = heightPt
    End If
    TagShapeMetadata picShape, "mathtype", mathmlVal, latexVal, fontPt, depthPt
    picShape.Select
    On Error GoTo 0

    DeleteTempFileQuietly emfPath
    DeleteTempFileQuietly pngPath
End Sub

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

Private Function IsEqnTidePictureShape(ByVal shp As Object) As Boolean
    On Error Resume Next
    If shp.Tags("EQNTIDE_FLAG") = "1" Then
        IsEqnTidePictureShape = True
        Exit Function
    End If
    If Len(shp.Tags("EQNTIDE_MATHML")) > 0 Or Len(shp.Tags("EQNTIDE_LATEX")) > 0 Then
        IsEqnTidePictureShape = True
        Exit Function
    End If
    Dim alt As String
    alt = shp.AlternativeText
    If Left$(alt, 8) = "EqnTide:" Or Left$(alt, 8) = "EQNTIDE:" Or alt = "EqnTide equation" Then
        IsEqnTidePictureShape = True
    End If
    On Error GoTo 0
End Function

Private Sub ReadShapeMetadata( _
    ByVal shp As Object, _
    ByRef outMathml As String, _
    ByRef outLatex As String, _
    ByRef outFontPt As Single, _
    ByRef outDepthPt As Single, _
    ByRef outMode As String _
)
    outMathml = ""
    outLatex = ""
    outFontPt = 18
    outDepthPt = 0
    outMode = ""

    On Error Resume Next
    outMathml = shp.Tags("EQNTIDE_MATHML")
    outLatex = shp.Tags("EQNTIDE_LATEX")
    outMode = shp.Tags("EQNTIDE_MODE")
    outFontPt = ParseSingleInvariant(shp.Tags("EQNTIDE_FONT_PT"), 18)
    outDepthPt = ParseSingleInvariant(shp.Tags("EQNTIDE_DEPTH_PT"), 0)

    Dim alt As String
    alt = shp.AlternativeText
    If Left$(alt, 8) = "EqnTide:" Or Left$(alt, 8) = "EQNTIDE:" Then
        Dim jsonPart As String
        jsonPart = Mid$(alt, 9)
        If Len(outMathml) = 0 Then outMathml = ExtractJsonField(jsonPart, "mathml")
        If Len(outLatex) = 0 Then outLatex = ExtractJsonField(jsonPart, "latex")
        If Len(outMode) = 0 Then outMode = ExtractJsonField(jsonPart, "mode")
        If outFontPt <= 0 Then outFontPt = ParseSingleInvariant(ExtractJsonField(jsonPart, "font_pt"), 18)
        If outDepthPt = 0 Then outDepthPt = ParseSingleInvariant(ExtractJsonField(jsonPart, "depth_pt"), 0)
    End If
    On Error GoTo 0
    If outFontPt < 6 Or outFontPt > 200 Then outFontPt = 18
End Sub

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

Private Function MaskEscapedLatexDollars(ByVal text As String) As String
    ' Keep character offsets intact while masking escaped \$ delimiters.
    Dim maskedText As String
    maskedText = text
    Dim escapePos As Long, backslashStart As Long
    escapePos = InStr(1, text, "\$", vbBinaryCompare)
    Do While escapePos > 0
        backslashStart = escapePos
        Do While backslashStart > 1
            If Mid$(text, backslashStart - 1, 1) <> "\" Then Exit Do
            backslashStart = backslashStart - 1
        Loop
        If (escapePos - backslashStart) Mod 2 = 0 Then
            Mid$(maskedText, escapePos + 1, 1) = "x"
        End If
        escapePos = InStr(escapePos + 2, text, "\$", vbBinaryCompare)
    Loop
    MaskEscapedLatexDollars = maskedText
End Function

Private Function IsValidLatexMatch(ByVal rawMatch As String) As Boolean
    If Len(rawMatch) = 0 Or Len(rawMatch) > 2000 Then Exit Function
    If InStr(1, rawMatch, vbCr & vbCr, vbBinaryCompare) > 0 Then Exit Function
    If InStr(1, rawMatch, vbLf & vbLf, vbBinaryCompare) > 0 Then Exit Function
    If Len(Trim$(StripDelimiters(rawMatch))) = 0 Then Exit Function
    IsValidLatexMatch = True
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

Private Function FindDelimitedLatexAtCaret(ByVal fullTr As Object, ByVal caretPos As Long) As Object
    Dim fullText As String
    fullText = fullTr.Text
    If Len(fullText) = 0 Then Exit Function

    Dim reg As Object
    Set reg = CreateObject("VBScript.RegExp")
    reg.Global = True
    reg.IgnoreCase = True
    reg.MultiLine = True
    reg.Pattern = "(\$\$[\s\S]+?\$\$|\\\[[\s\S]+?\\\]|\\\([^\r\n\x0B]+?\\\)|\$(?!\$)(?:\\.|[^$\\\r\n])+\$)"

    Dim matches As Object
    Set matches = reg.Execute(MaskEscapedLatexDollars(fullText))
    Dim m As Object, rawMatch As String, subTr As Object
    Dim minSearch As Long
    minSearch = 1
    For Each m In matches
        rawMatch = Mid$(fullText, m.FirstIndex + 1, m.Length)
        If IsValidLatexMatch(rawMatch) Then
            Set subTr = ResolvePptMatchRange(fullTr, rawMatch, m.FirstIndex + 1, minSearch)
            If Not subTr Is Nothing Then
                minSearch = subTr.Start + subTr.Length
                If caretPos >= subTr.Start And caretPos <= subTr.Start + subTr.Length Then
                    Set FindDelimitedLatexAtCaret = subTr
                    Exit Function
                End If
            End If
        End If
    Next m
End Function

Private Function HasLatexDelimiters(ByVal s As String) As Boolean
    s = Trim$(s)
    If Len(s) < 2 Then Exit Function
    If Left$(s, 2) = "$$" And Right$(s, 2) = "$$" And Len(s) >= 4 Then
        HasLatexDelimiters = True
    ElseIf Left$(s, 2) = "\[" And Right$(s, 2) = "\]" And Len(s) >= 4 Then
        HasLatexDelimiters = True
    ElseIf Left$(s, 2) = "\(" And Right$(s, 2) = "\)" And Len(s) >= 4 Then
        HasLatexDelimiters = True
    ElseIf Left$(s, 1) = "$" And Right$(s, 1) = "$" And Len(s) >= 2 Then
        HasLatexDelimiters = True
    End If
End Function

Private Function StripDelimiters(ByVal s As String) As String
    s = Trim$(s)
    If Left$(s, 2) = "$$" And Right$(s, 2) = "$$" And Len(s) >= 4 Then
        StripDelimiters = Mid$(s, 3, Len(s) - 4)
    ElseIf Left$(s, 2) = "\[" And Right$(s, 2) = "\]" And Len(s) >= 4 Then
        StripDelimiters = Mid$(s, 3, Len(s) - 4)
    ElseIf Left$(s, 2) = "\(" And Right$(s, 2) = "\)" And Len(s) >= 4 Then
        StripDelimiters = Mid$(s, 3, Len(s) - 4)
    ElseIf Left$(s, 1) = "$" And Right$(s, 1) = "$" And Len(s) >= 2 Then
        StripDelimiters = Mid$(s, 2, Len(s) - 2)
    Else
        StripDelimiters = s
    End If
End Function

' =========================================================================
' Bridge Token Auth, Target Sync, HTTP Client & JSON Helpers
' =========================================================================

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

Private Sub SetBridgeTokenHeader(ByVal http As Object)
    Dim token As String
    token = ReadBridgeToken()
    If Len(token) > 0 Then
        http.setRequestHeader "X-EqnTide-Token", token
    End If
End Sub

Private Function QueryBridgeTargetMode() As String
    QueryBridgeTargetMode = "mathtype"
End Function

Private Function WaitForBridgeTargetMode(ByVal maxAttempts As Long) As String
    WaitForBridgeTargetMode = "mathtype"
    Dim attempt As Long, http As Object, resp As String, modeVal As String
    For attempt = 1 To maxAttempts
        On Error Resume Next
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "GET", BRIDGE_ROOT & "/target", False
        SetBridgeTokenHeader http
        http.send
        resp = ""
        If Err.Number = 0 And http.Status = 200 Then
            resp = http.responseText
        End If
        Err.Clear
        On Error GoTo 0
        If Len(resp) > 0 Then
            modeVal = LCase$(ExtractJsonField(resp, "target_mode"))
            If Len(modeVal) = 0 Then modeVal = LCase$(ExtractJsonField(resp, "target"))
            If modeVal = "mathtype" Or modeVal = "omml" Then
                WaitForBridgeTargetMode = "mathtype"
            End If
            Exit Function
        End If
        DoEvents
        SleepMs 150
    Next attempt
End Function

Private Function CallBridgeSnippet( _
    ByVal dataStr As String, _
    ByVal fromFmt As String, _
    ByVal toFmt As String, _
    ByVal fontPt As Single, _
    ByVal showHttpErrors As Boolean, _
    ByRef errKind As Long, _
    ByRef errMsg As String _
) As String
    errKind = BRIDGE_ERR_NONE
    errMsg = ""
    Dim payload As String
    payload = "{""data"":" & JsonEscape(dataStr) & _
              ",""from"":" & JsonEscape(fromFmt) & _
              ",""to"":" & JsonEscape(toFmt) & _
              ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"

    Dim attempt As Long
    For attempt = 1 To 2
        On Error GoTo HttpError
        If m_SnippetHttp Is Nothing Then
            Set m_SnippetHttp = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        End If
        m_SnippetHttp.setTimeouts 2000, 2000, 5000, 15000
        m_SnippetHttp.Open "POST", BRIDGE_URL, False
        m_SnippetHttp.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader m_SnippetHttp
        m_SnippetHttp.send payload

        If m_SnippetHttp.Status = 200 Then
            CallBridgeSnippet = m_SnippetHttp.responseText
        Else
            errKind = BRIDGE_ERR_HTTP
            errMsg = "Bridge Server returned HTTP " & m_SnippetHttp.Status & ": " & m_SnippetHttp.responseText
            If showHttpErrors Then
                MsgBox errMsg, vbExclamation, "EqnTide Bridge"
            End If
            CallBridgeSnippet = ""
        End If
        Exit Function

HttpError:
        Set m_SnippetHttp = Nothing
        Resume RetryNext
RetryNext:
    Next attempt

    errKind = BRIDGE_ERR_CONNECT
    errMsg = "Cannot connect to Bridge Server at " & BRIDGE_URL
    MsgBox errMsg & vbCrLf & _
           "Please ensure eqntide-desktop.exe (or start-server.bat) is running!", vbCritical, "EqnTide"
    CallBridgeSnippet = ""
End Function

Private Sub DeleteTempFileQuietly(ByVal filePath As String)
    If Len(filePath) = 0 Then Exit Sub
    On Error Resume Next
    Dim fso As Object
    Set fso = CreateObject("Scripting.FileSystemObject")
    If fso.FileExists(filePath) Then fso.DeleteFile filePath, True
    On Error GoTo 0
End Sub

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

Private Function JsonEscape(ByVal s As String) As String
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
    Dim c As Long
    For c = 0 To 31
        If c <> 8 And c <> 9 And c <> 10 And c <> 12 And c <> 13 Then
            If InStr(1, out, ChrW$(c), vbBinaryCompare) > 0 Then
                out = Replace$(out, ChrW$(c), "\u" & Right$("0000" & Hex$(c), 4), 1, -1, vbBinaryCompare)
            End If
        End If
    Next c
    JsonEscape = """" & out & """"
End Function

Private Function ExtractJsonField(ByVal json As String, ByVal field As String) As String
    Dim pos As Long, i As Long, ch As String, keyToken As String
    keyToken = """" & field & """"
    pos = 1
    Do
        pos = InStr(pos, json, keyToken, vbBinaryCompare)
        If pos = 0 Then Exit Function
        i = pos + Len(keyToken)
        Do While i <= Len(json)
            ch = Mid$(json, i, 1)
            If ch <> " " And ch <> vbTab And ch <> vbCr And ch <> vbLf Then Exit Do
            i = i + 1
        Loop
        If i <= Len(json) And Mid$(json, i, 1) = ":" Then
            pos = i + 1
            Exit Do
        End If
        pos = pos + Len(keyToken)
    Loop
    Do While pos <= Len(json)
        ch = Mid$(json, pos, 1)
        If ch <> " " And ch <> vbTab And ch <> vbCr And ch <> vbLf Then Exit Do
        pos = pos + 1
    Loop
    If pos > Len(json) Then Exit Function
    ch = Mid$(json, pos, 1)
    If (ch Like "#") Or ch = "-" Then
        i = pos + 1
        Do While i <= Len(json)
            ch = Mid$(json, i, 1)
            If Not ((ch Like "#") Or ch = ".") Then Exit Do
            i = i + 1
        Loop
        ExtractJsonField = Mid$(json, pos, i - pos)
        Exit Function
    End If
    If Mid$(json, pos, 1) <> """" Then Exit Function

    i = pos + 1
    Dim chunks() As String
    Dim cap As Long, cnt As Long
    cap = 16
    cnt = 0
    ReDim chunks(0 To cap - 1)

    Dim nextQuote As Long, nextSlash As Long, escChar As String, decoded As String
    Do While i <= Len(json)
        nextQuote = InStr(i, json, """", vbBinaryCompare)
        If nextQuote = 0 Then Exit Function
        nextSlash = InStr(i, json, "\", vbBinaryCompare)
        If nextSlash = 0 Or nextQuote < nextSlash Then
            If cnt = 0 Then
                ExtractJsonField = Mid$(json, i, nextQuote - i)
                Exit Function
            End If
            If nextQuote > i Then
                If cnt >= cap Then
                    cap = cap * 2
                    ReDim Preserve chunks(0 To cap - 1)
                End If
                chunks(cnt) = Mid$(json, i, nextQuote - i)
                cnt = cnt + 1
            End If
            ReDim Preserve chunks(0 To cnt - 1)
            ExtractJsonField = Join(chunks, "")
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

        If nextSlash + 1 > Len(json) Then Exit Function
        escChar = Mid$(json, nextSlash + 1, 1)
        Select Case escChar
            Case "n": decoded = vbLf: i = nextSlash + 2
            Case "r": decoded = vbCr: i = nextSlash + 2
            Case "t": decoded = vbTab: i = nextSlash + 2
            Case "b": decoded = ChrW$(8): i = nextSlash + 2
            Case "f": decoded = ChrW$(12): i = nextSlash + 2
            Case "u"
                If nextSlash + 5 > Len(json) Then Exit Function
                decoded = ChrW$(CLng("&H" & Mid$(json, nextSlash + 2, 4)))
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
