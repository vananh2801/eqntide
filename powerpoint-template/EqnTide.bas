Attribute VB_Name = "EqnTideMacros"
Option Explicit

Private Const BRIDGE_ROOT As String = "http://127.0.0.1:17890"
Private Const BRIDGE_URL As String = "http://127.0.0.1:17890/convert/snippet"
Private Const SOURCE_APP As String = "powerpoint"
Private Const MAX_SNIPPET_CHUNK_ITEMS As Long = 64
Private Const MAX_SNIPPET_CHUNK_BYTES As Long = 4194304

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

Private Const JSON_NONE As Long = 0
Private Const JSON_STRING As Long = 1
Private Const JSON_NUMBER As Long = 2
Private Const JSON_BOOL As Long = 3
Private Const JSON_NULL As Long = 4
Private Const JSON_OBJECT As Long = 5
Private Const JSON_ARRAY As Long = 6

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

#If VBA7 Then
Private Declare PtrSafe Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
#Else
Private Declare Sub SleepMs Lib "kernel32" Alias "Sleep" (ByVal dwMilliseconds As Long)
#End If

Private m_CachedBridgeToken As String
Private m_SnippetHttp As Object
Private m_ActionSeq As Long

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
    Dim actionId As String
    actionId = NewActionId("ppt")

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
        ToggleSelectionText slide, sel, actionId, batchFound, batchConverted, bridgeAborted, lastHttpErr
    ElseIf selType = ppSelectionShapes Then
        ToggleSelectedShapes slide, sel, actionId, batchFound, batchConverted, bridgeAborted, lastHttpErr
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
    Dim errDesc As String, errNum As Long
    errNum = Err.Number
    errDesc = Err.Description
    If Len(errDesc) = 0 Then errDesc = "VBA Error " & CStr(errNum)
    ReportClientError actionId, "", "toggle_tex", "toggle_latex_macro", errDesc, ""
    MsgBox "Error in Toggle LaTeX: " & errDesc, vbExclamation, "EqnTide"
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
        slide, parentShape, fullTr, scopeTr, atCaret, caretPos, actionId, _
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

    ' If non-empty selection without delimiters and without MathZones, check bare formula via bridge
    If Not atCaret Then
        Dim selText As String
        selText = selTr.Text
        If Len(Trim$(selText)) > 0 Then
            Dim bareMatches() As LatexMatchSpan
            Dim bareMatchCount As Long, bareEnclosing As Long, isBareLatex As Boolean, errKind As Long
            If Not CallAnalyzeLatex(selText, "bare_check", -1, bareMatches, bareMatchCount, bareEnclosing, isBareLatex, errKind, lastHttpErr) Then
                If errKind = BRIDGE_ERR_CONNECT Then
                    bridgeAborted = True
                ElseIf Len(lastHttpErr) > 0 Then
                    ReportClientError actionId, "", "toggle_tex", "analyze_latex_bare", lastHttpErr, Left$(selText, 200)
                    MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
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
                    If Len(targetMode) = 0 Then targetMode = QueryBridgeTargetMode()
                    ConvertSingleLatexSlice slide, parentShape, selTr, rawSel, targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr, actionId
                    If Not bridgeAborted And batchConverted > 0 And targetMode = "mathtype" Then
                        DeleteShapeIfEmptyText parentShape
                    End If
                    Exit Sub
                End If
            End If
        End If
    End If

    MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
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
        MsgBox "Select an equation shape or delimited LaTeX textbox.", vbInformation, "EqnTide"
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
    Dim ltxChunkLatexes() As String, ltxChunkItems() As String
    ReDim ltxChunkShapes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkFullTrs(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkLens(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkFonts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkLatexes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim ltxChunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    Dim ltxChunkCount As Long, ltxChunkBytes As Long
    ltxChunkCount = 0
    ltxChunkBytes = 0

    Dim shapeHasLatex() As Boolean
    ReDim shapeHasLatex(1 To shpCount)

    Dim targetMode As String
    Dim anyHandled As Boolean
    Dim shp As Object
    For idx = 1 To shpCount
        Set shp = shapes(idx)
        If shp.Type = msoPicture Or shp.Type = msoLinkedPicture Then
            Dim mml As String, ltx As String, fontPt As Single, depthPt As Single, eqMode As String
            If TryReadEqnTidePictureMetadata(shp, mml, ltx, fontPt, depthPt, eqMode) Then
                anyHandled = True
                batchFound = batchFound + 1
                If Len(ltx) > 0 Then
                    ReplacePictureShapeWithLatexTextbox slide, shp, ltx, fontPt
                    batchConverted = batchConverted + 1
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
                End If
            End If
        ElseIf ShapeHasTextFrame(shp) Then
            Dim fullTr As Object
            Set fullTr = shp.TextFrame.TextRange
            Dim hadTextMatch As Boolean
            hadTextMatch = QueueDelimitedLatexInTextRange( _
                slide, shp, fullTr, fullTr, False, 1, actionId, _
                targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr, _
                ltxChunkShapes, ltxChunkFullTrs, ltxChunkStarts, ltxChunkLens, ltxChunkFonts, ltxChunkLatexes, ltxChunkItems, ltxChunkCount, ltxChunkBytes _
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

    If picChunkCount > 0 And Not bridgeAborted Then
        FlushPptPictureBatch slide, actionId, picChunkShapes, picChunkFonts, picChunkItems, picChunkCount, batchConverted, bridgeAborted, lastHttpErr
    End If
    If ltxChunkCount > 0 And Not bridgeAborted Then
        FlushPptLatexBatch slide, actionId, ltxChunkShapes, ltxChunkFullTrs, ltxChunkStarts, ltxChunkLens, ltxChunkFonts, ltxChunkLatexes, ltxChunkItems, ltxChunkCount, batchConverted, bridgeAborted, lastHttpErr
    End If
    If targetMode = "mathtype" And batchConverted > 0 Then
        For idx = 1 To shpCount
            If shapeHasLatex(idx) Then DeleteShapeIfEmptyText shapes(idx)
        Next idx
    End If
    If bridgeAborted Then Exit Sub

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
    ByVal actionId As String, _
    ByRef targetMode As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
) As Boolean
    Dim chunkShapes() As Object, chunkFullTrs() As Object
    Dim chunkStarts() As Long, chunkLens() As Long, chunkFonts() As Single
    Dim chunkLatexes() As String, chunkItems() As String
    ReDim chunkShapes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkFullTrs(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkLens(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkFonts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkLatexes(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    ReDim chunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
    Dim chunkCount As Long, chunkBytes As Long
    chunkCount = 0
    chunkBytes = 0

    ConvertDelimitedLatexInTextRange = QueueDelimitedLatexInTextRange( _
        slide, parentShape, fullTr, scopeTr, atCaret, caretPos, actionId, _
        targetMode, batchFound, batchConverted, bridgeAborted, lastHttpErr, _
        chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkLatexes, chunkItems, chunkCount, chunkBytes _
    )
    If bridgeAborted Then Exit Function

    If chunkCount > 0 Then
        FlushPptLatexBatch slide, actionId, chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkLatexes, chunkItems, chunkCount, batchConverted, bridgeAborted, lastHttpErr
        If bridgeAborted Then Exit Function
    End If

    If targetMode = "mathtype" And batchConverted > 0 Then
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
    ByRef targetMode As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String, _
    ByRef chunkShapes() As Object, _
    ByRef chunkFullTrs() As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkLens() As Long, _
    ByRef chunkFonts() As Single, _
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
    If Not CallAnalyzeLatex(scopeText, analyzeMode, caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr) Then
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
        ElseIf Len(lastHttpErr) > 0 Then
            ReportClientError actionId, "", "toggle_tex", "analyze_latex", lastHttpErr, Left$(scopeText, 200)
            MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
            bridgeAborted = True
        End If
        Exit Function
    End If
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
    Dim matchLatexes() As String
    ReDim matchStarts(0 To resolveLimit)
    ReDim matchLengths(0 To resolveLimit)
    ReDim matchFonts(0 To resolveLimit)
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
            matchLatexes(idx) = matches(idx).LatexText
            minSearch = subTr.Start + subTr.Length
        End If
    Next idx

    If Len(targetMode) = 0 Then targetMode = QueryBridgeTargetMode()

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
                FlushPptLatexBatch slide, actionId, chunkShapes, chunkFullTrs, chunkStarts, chunkLens, chunkFonts, chunkLatexes, chunkItems, chunkCount, batchConverted, bridgeAborted, lastHttpErr
                chunkCount = 0
                chunkBytes = 0
                If bridgeAborted Then Exit Function
            End If
            Set chunkShapes(chunkCount) = parentShape
            Set chunkFullTrs(chunkCount) = fullTr
            chunkStarts(chunkCount) = matchStarts(idx)
            chunkLens(chunkCount) = matchLengths(idx)
            chunkFonts(chunkCount) = matchFonts(idx)
            chunkLatexes(chunkCount) = matchLatexes(idx)
            chunkItems(chunkCount) = itemJson
            chunkCount = chunkCount + 1
            chunkBytes = chunkBytes + Len(itemJson)
        End If
    Next idx
End Function

Private Sub FlushPptLatexBatch( _
    ByVal slide As Object, _
    ByVal actionId As String, _
    ByRef chunkShapes() As Object, _
    ByRef chunkFullTrs() As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkLens() As Long, _
    ByRef chunkFonts() As Single, _
    ByRef chunkLatexes() As String, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String _
)
    If chunkCount <= 0 Then Exit Sub
    Dim results() As BatchSnippetResultItem
    Dim resultCount As Long, errKind As Long, errMsg As String
    If Not CallBridgeSnippets(actionId, "toggle_tex", chunkItems, chunkCount, results, resultCount, errKind, errMsg) Then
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
    For idx = 0 To applyCount - 1
        If results(idx).Ok And (Len(results(idx).EmfPath) > 0 Or Len(results(idx).PngPath) > 0) Then
            Set subTr = chunkFullTrs(idx).Characters(chunkStarts(idx), chunkLens(idx))
            ResolveTextRangeCoords subTr, chunkShapes(idx), leftPt, topPt
            latexVal = results(idx).Latex
            If Len(latexVal) = 0 Then latexVal = chunkLatexes(idx)
            InsertPictureEquation slide, leftPt, topPt, results(idx).EmfPath, results(idx).PngPath, results(idx).WidthPt, results(idx).HeightPt, results(idx).Mathml, latexVal, chunkFonts(idx), results(idx).DepthPt
            subTr.Delete
            batchConverted = batchConverted + 1
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
        Set chunkShapes(idx) = Nothing
        Set chunkFullTrs(idx) = Nothing
    Next idx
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
    Dim results() As BatchSnippetResultItem
    Dim resultCount As Long, errKind As Long, errMsg As String
    If Not CallBridgeSnippets(actionId, "toggle_tex", chunkItems, chunkCount, results, resultCount, errKind, errMsg) Then
        If errKind = BRIDGE_ERR_CONNECT Then
            bridgeAborted = True
        ElseIf Len(errMsg) > 0 Then
            lastHttpErr = errMsg
            ReportClientError actionId, "", "toggle_tex", "convert_snippets_picture", errMsg, ""
        End If
        Exit Sub
    End If

    Dim applyCount As Long, idx As Long
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    For idx = 0 To applyCount - 1
        If results(idx).Ok And Len(results(idx).ResultText) > 0 Then
            ReplacePictureShapeWithLatexTextbox slide, chunkShapes(idx), results(idx).ResultText, chunkFonts(idx)
            batchConverted = batchConverted + 1
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
    Next idx
End Sub

Private Sub ConvertSingleLatexSlice( _
    ByVal slide As Object, _
    ByVal parentShape As Object, _
    ByVal subTr As Object, _
    ByVal rawLatex As String, _
    ByVal targetMode As String, _
    ByRef batchFound As Long, _
    ByRef batchConverted As Long, _
    ByRef bridgeAborted As Boolean, _
    ByRef lastHttpErr As String, _
    Optional ByVal actionId As String = "" _
)
    batchFound = batchFound + 1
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

    Dim leftPt As Single, topPt As Single
    ResolveTextRangeCoords subTr, parentShape, leftPt, topPt
    InsertPictureEquation slide, leftPt, topPt, emfPath, pngPath, widthPt, heightPt, mathmlVal, latexVal, fontPt, depthPt
    subTr.Delete
    batchConverted = batchConverted + 1
End Sub

Private Sub ReplacePictureShapeWithLatexTextbox( _
    ByVal slide As Object, _
    ByVal shp As Object, _
    ByVal latexText As String, _
    ByVal fontPt As Single _
)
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
    tb.TextFrame.TextRange.Text = "$" & latexText & "$"
    tb.TextFrame.TextRange.Font.Size = fontPt
    On Error GoTo 0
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
    Dim bridgeLaunched As Boolean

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
                Dim picDepth As Single, picMode As String, picLatex As String, picMathml As String
                If Not TryReadEqnTidePictureMetadata(targetShape, picMathml, picLatex, fontPt, picDepth, picMode) Then
                    MsgBox "Selected shape is not an EqnTide equation.", vbInformation, "EqnTide"
                    Exit Sub
                End If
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
                    Dim shpMatches() As LatexMatchSpan
                    Dim shpMatchCount As Long, shpEnclosing As Long, shpBare As Boolean
                    Dim shpErrKind As Long, shpErrMsg As String
                    Dim shpAnalyzed As Boolean
                    shpAnalyzed = CallAnalyzeLatex(shpText, "delimited", -1, shpMatches, shpMatchCount, shpEnclosing, shpBare, shpErrKind, shpErrMsg, False)
                    If Not shpAnalyzed And shpErrKind = BRIDGE_ERR_CONNECT Then
                        CreateObject("WScript.Shell").Run "eqntide://open", 1, False
                        bridgeLaunched = True
                        initialMode = WaitForBridgeTargetMode(20)
                        shpAnalyzed = CallAnalyzeLatex(shpText, "delimited", -1, shpMatches, shpMatchCount, shpEnclosing, shpBare, shpErrKind, shpErrMsg, True)
                    End If
                    Dim isSingleDelimited As Boolean
                    If shpAnalyzed And shpMatchCount = 1 Then
                        If Trim$(shpMatches(0).RawText) = shpText Then isSingleDelimited = True
                    End If
                    If isSingleDelimited Then
                        inputData = shpMatches(0).LatexText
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
                Dim caretErrKind As Long
                Set targetSubRange = FindDelimitedLatexAtCaret(parentShape.TextFrame.TextRange, selTr.Start, caretErrKind)
                If targetSubRange Is Nothing And caretErrKind = BRIDGE_ERR_CONNECT Then
                    CreateObject("WScript.Shell").Run "eqntide://open", 1, False
                    bridgeLaunched = True
                    initialMode = WaitForBridgeTargetMode(20)
                    Set targetSubRange = FindDelimitedLatexAtCaret(parentShape.TextFrame.TextRange, selTr.Start, caretErrKind)
                End If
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
    If Not bridgeLaunched Then
        CreateObject("WScript.Shell").Run "eqntide://open", 1, False
    End If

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
        http.send "{""action_id"":" & JsonEscape(actionId) & ",""source_app"":" & JsonEscape(SOURCE_APP) & ",""operation"":" & JsonEscape(opName) & ",""data"":" & JsonEscape(inputData) & ",""format"":" & JsonEscape(inputFormat) & ",""target_mode"":" & JsonEscape(initialMode) & ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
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
    Dim message As String, errNum As Long
    errNum = Err.Number
    message = Err.Description
    If Len(message) = 0 Then message = "VBA Error " & CStr(errNum)
    On Error Resume Next
    If Len(sessionId) > 0 Then
        http.Open "POST", BRIDGE_ROOT & "/session/" & sessionId & "/cancel", False
        http.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader http
        http.send "{}"
    End If
    On Error GoTo 0
    ReportClientError actionId, sessionId, opName, "native_edit", message, Left$(inputData, 200)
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

Private Function FindDelimitedLatexAtCaret(ByVal fullTr As Object, ByVal caretPos As Long, Optional ByRef outErrKind As Long = 0) As Object
    outErrKind = BRIDGE_ERR_NONE
    Dim fullText As String
    fullText = fullTr.Text
    If Len(fullText) = 0 Then Exit Function
    If Not HasDelimitedLatexCue(fullText) Then Exit Function

    Dim caretUtf16 As Long
    caretUtf16 = caretPos - fullTr.Start
    If caretUtf16 < 0 Then caretUtf16 = 0

    Dim matches() As LatexMatchSpan
    Dim matchCount As Long, enclosingIndex As Long, isBareLatex As Boolean, errMsg As String
    If Not CallAnalyzeLatex(fullText, "caret", caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, outErrKind, errMsg, False) Then
        Exit Function
    End If
    If enclosingIndex < 0 Or enclosingIndex >= matchCount Then Exit Function

    Dim idx As Long, subTr As Object, minSearch As Long
    minSearch = fullTr.Start
    For idx = 0 To enclosingIndex
        Set subTr = ResolvePptMatchRange(fullTr, matches(idx).RawText, fullTr.Start + matches(idx).Utf16Start, minSearch)
        If Not subTr Is Nothing Then
            minSearch = subTr.Start + subTr.Length
            If idx = enclosingIndex Then
                Set FindDelimitedLatexAtCaret = subTr
                Exit Function
            End If
        End If
    Next idx
End Function

' Delimited LaTeX needs at least two "$", or "\[" or "\("; skip /analyze/latex otherwise.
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

Private Function NewActionId(ByVal prefix As String) As String
    m_ActionSeq = m_ActionSeq + 1
    Randomize
    Dim tickMs As Long, randA As Long, randB As Long
    tickMs = CLng(Timer * 1000)
    randA = CLng(Rnd() * 65535)
    randB = CLng(Rnd() * 65535)
    NewActionId = prefix & "-" & Format$(Now, "yyyymmddhhnnss") & "-" & CStr(tickMs) & "-" & CStr(m_ActionSeq) & "-" & Right$("0000" & Hex$(randA), 4) & Right$("0000" & Hex$(randB), 4)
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
    Dim attempt As Long
    For attempt = 1 To 2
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
        Else
            errKind = BRIDGE_ERR_HTTP
            errMsg = "Bridge Server returned HTTP " & m_SnippetHttp.Status & ": " & m_SnippetHttp.responseText
            If showHttpErrors Then
                MsgBox errMsg, vbExclamation, "EqnTide Bridge"
            End If
        End If
        Exit Function

HttpError:
        Set m_SnippetHttp = Nothing
        Resume RetryNext
RetryNext:
    Next attempt

    errKind = BRIDGE_ERR_CONNECT
    errMsg = "Cannot connect to Bridge Server at " & targetUrl
    If showConnectErrors Then
        MsgBox errMsg & vbCrLf & _
               "Please ensure eqntide-desktop.exe (or start-server.bat) is running!", vbCritical, "EqnTide"
    End If
End Function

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
    Optional ByVal showConnectErrors As Boolean = True _
) As Boolean
    matchCount = 0
    enclosingIndex = -1
    isBareLatex = False

    Dim payload As String
    payload = "{""text"":" & JsonEscape(text) & ",""mode"":" & JsonEscape(mode)
    If caretUtf16 >= 0 Then
        payload = payload & ",""caret_utf16"":" & CStr(caretUtf16)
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
    CallBridgeSnippets = True
End Function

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

' Fast escape for WordOpenXML-style payloads, which never contain control characters
' other than CR, LF and TAB.
Private Function JsonEscapeXml(ByRef s As String) As String
    If Len(s) = 0 Then
        JsonEscapeXml = """"""
        Exit Function
    End If
    Dim out As String
    out = s
    If InStr(1, out, "\", vbBinaryCompare) > 0 Then out = Replace$(out, "\", "\\", 1, -1, vbBinaryCompare)
    If InStr(1, out, """", vbBinaryCompare) > 0 Then out = Replace$(out, """", "\""", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbCr, vbBinaryCompare) > 0 Then out = Replace$(out, vbCr, "\r", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbLf, vbBinaryCompare) > 0 Then out = Replace$(out, vbLf, "\n", 1, -1, vbBinaryCompare)
    If InStr(1, out, vbTab, vbBinaryCompare) > 0 Then out = Replace$(out, vbTab, "\t", 1, -1, vbBinaryCompare)
    JsonEscapeXml = """" & out & """"
End Function

' Picks the XML fast path for flat_opc payloads and the general escaper otherwise.
Private Function JsonEscapeForFormat(ByRef dataStr As String, ByRef fmt As String) As String
    If fmt = "flat_opc" Then
        JsonEscapeForFormat = JsonEscapeXml(dataStr)
    Else
        JsonEscapeForFormat = JsonEscape(dataStr)
    End If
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
