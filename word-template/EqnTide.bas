Attribute VB_Name = "EqnTideMacros"
Option Explicit

Private Const BRIDGE_ROOT As String = "http://127.0.0.1:17890"
Private Const BRIDGE_URL As String = "http://127.0.0.1:17890/convert/snippet"
Private Const SOURCE_APP As String = "word"
Private Const MAX_SNIPPET_CHUNK_ITEMS As Long = 64
Private Const MAX_SNIPPET_CHUNK_BYTES As Long = 4194304
Private Const MAX_FLAT_OPC_BATCH_BYTES As Long = 6291456

' Word Key and Category Constants
Private Const wdKeyAlt As Long = 1024
Private Const wdKeyBackslash As Long = 220
Private Const wdKeyCategoryMacro As Long = 1
Private Const wdCollapseEnd As Long = 0
Private Const wdInlineShapeEmbeddedOLEObject As Long = 1
Private Const wdInlineShapeLinkedOLEObject As Long = 2
Private Const wdInlineShapePicture As Long = 3
Private Const wdInlineShapeLinkedPicture As Long = 4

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

Private Type FlatOpcBatchItem
    IsEquation As Boolean
    Ok As Boolean
    LatexText As String
    ErrorText As String
End Type

Private m_CachedBridgeToken As String
Private m_SnippetHttp As Object
Private m_LastYield As Double
Private m_LastStatus As Double
Private m_ActionSeq As Long

' =========================================================================
' Ribbon Callbacks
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

Public Sub RibbonUpgradeMathType(control As IRibbonControl)
    UpgradeMathTypeMacro
End Sub

Public Sub RibbonBatchConverter(control As IRibbonControl)
    BatchConverterMacro
End Sub

' =========================================================================
' AutoExec / Setup Shortcuts (Alt + \)
' =========================================================================

Public Sub AutoExec()
    ' Word loads the global template add-in and ribbon tab automatically from STARTUP.
End Sub

' =========================================================================
' Core Macro: Toggle LaTeX <-> Equation (Alt + \)
' =========================================================================

Public Sub ToggleLatexMacro()
    Dim prevScreenUpdating As Boolean
    Dim prevPagination As Boolean
    Dim hasUndoRecord As Boolean
    prevScreenUpdating = True
    prevPagination = True
    On Error Resume Next
    prevScreenUpdating = Application.ScreenUpdating
    Application.ScreenUpdating = False
    prevPagination = Application.Options.Pagination
    Application.Options.Pagination = False
    Application.UndoRecord.StartCustomRecord "EqnTide Toggle LaTeX"
    If Err.Number = 0 Then hasUndoRecord = True
    Err.Clear
    On Error GoTo ErrorHandler

    m_LastYield = Timer
    m_LastStatus = m_LastYield

    Dim actionId As String
    actionId = NewActionId("word")

    Dim sel As Object
    Set sel = Selection
    Dim toggleContinuation As Variant
    toggleContinuation = CaptureContinuationFont(sel.Range.Duplicate, _
        sel.InlineShapes.Count > 0 Or sel.OMaths.Count > 0)

    Dim scope As Object
    Set scope = sel.Range.Duplicate
    Dim atCaret As Boolean
    atCaret = (scope.Start = scope.End)
    Dim caretPos As Long
    caretPos = scope.Start
    If atCaret Then Set scope = scope.Paragraphs(1).Range.Duplicate
    Dim txt As String
    txt = scope.Text

    Dim i As Long, handled As Boolean, stepCount As Long
    Dim batchFound As Long, batchConverted As Long
    Dim bridgeAborted As Boolean, lastHttpErr As String, errKind As Long
    Dim subRng As Object

    If Len(txt) > 0 Then
        If HasDelimitedLatexCue(txt) Then
            Dim analyzeMode As String, caretUtf16 As Long
            If atCaret Then
                analyzeMode = "caret"
                If caretPos > scope.Start Then
                    Dim prefixRng As Object
                    Set prefixRng = scope.Duplicate
                    prefixRng.SetRange scope.Start, caretPos
                    caretUtf16 = Len(prefixRng.Text)
                Else
                    caretUtf16 = 0
                End If
            Else
                analyzeMode = "delimited"
                caretUtf16 = -1
            End If

            Dim matches() As LatexMatchSpan
            Dim matchCount As Long, enclosingIndex As Long, isBareLatex As Boolean
            If CallAnalyzeLatex(txt, analyzeMode, caretUtf16, matches, matchCount, enclosingIndex, isBareLatex, errKind, lastHttpErr) Then
                If matchCount > 0 Then
                    Dim matchStarts() As Long, matchEnds() As Long, matchFonts() As Single
                    ReDim matchStarts(0 To matchCount - 1)
                    ReDim matchEnds(0 To matchCount - 1)
                    ReDim matchFonts(0 To matchCount - 1)
                    Dim scanMin As Long, cumShift As Long, resolveLimit As Long
                    scanMin = scope.Start
                    cumShift = 0
                    If atCaret Then
                        If enclosingIndex >= 0 And enclosingIndex < matchCount Then
                            resolveLimit = enclosingIndex
                        Else
                            resolveLimit = -1
                        End If
                    Else
                        resolveLimit = matchCount - 1
                    End If

                    For i = 0 To resolveLimit
                        Set subRng = ResolveMatchRange(scope, matches(i).RawText, scope.Start + matches(i).Utf16Start + cumShift, scanMin, scope.End)
                        If Not subRng Is Nothing Then
                            matchStarts(i) = subRng.Start
                            matchEnds(i) = subRng.End
                            If Not atCaret Or i = resolveLimit Then
                                matchFonts(i) = EquationFontSize(subRng)
                            End If
                            scanMin = subRng.End
                            cumShift = subRng.End - (scope.Start + matches(i).Utf16End)
                        Else
                            If Not atCaret Then
                                Err.Raise vbObjectError + 112, , "Word's text range differs from the selected formula. Select the formula alone."
                            End If
                            matchStarts(i) = -1
                            matchEnds(i) = -1
                        End If
                        If (i And 31) = 0 Then UpdateProgressStatus m_LastStatus, i, 0
                        YieldIfNeeded m_LastYield
                    Next i

                    If atCaret Then
                        If resolveLimit >= 0 Then
                            If matchStarts(resolveLimit) >= 0 Then
                                batchFound = 1
                                Dim singleStarts(0 To 0) As Long, singleEnds(0 To 0) As Long, singleItems(0 To 0) As String
                                singleStarts(0) = matchStarts(resolveLimit)
                                singleEnds(0) = matchEnds(resolveLimit)
                                singleItems(0) = BuildBatchItemJson("0", matches(resolveLimit).LatexText, "latex", "flat_opc_mathtype", matchFonts(resolveLimit))
                                FlushWordLatexBatch actionId, scope, singleStarts, singleEnds, singleItems, 1, True, 1, stepCount, batchConverted, bridgeAborted, lastHttpErr
                                handled = True
                            End If
                        End If
                    Else
                        batchFound = matchCount
                        Dim chunkStarts() As Long, chunkEnds() As Long, chunkItems() As String
                        ReDim chunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
                        ReDim chunkEnds(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
                        ReDim chunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
                        Dim chunkCount As Long, chunkBytes As Long, itemJson As String
                        chunkCount = 0
                        chunkBytes = 0

                        For i = matchCount - 1 To 0 Step -1
                            itemJson = BuildBatchItemJson(CStr(i), matches(i).LatexText, "latex", "flat_opc_mathtype", matchFonts(i))
                            If chunkCount > 0 And (chunkCount >= MAX_SNIPPET_CHUNK_ITEMS Or chunkBytes + Len(itemJson) > MAX_SNIPPET_CHUNK_BYTES) Then
                                FlushWordLatexBatch actionId, scope, chunkStarts, chunkEnds, chunkItems, chunkCount, False, matchCount, stepCount, batchConverted, bridgeAborted, lastHttpErr
                                chunkCount = 0
                                chunkBytes = 0
                                If bridgeAborted Then Exit For
                            End If
                            chunkStarts(chunkCount) = matchStarts(i)
                            chunkEnds(chunkCount) = matchEnds(i)
                            chunkItems(chunkCount) = itemJson
                            chunkCount = chunkCount + 1
                            chunkBytes = chunkBytes + Len(itemJson)
                            YieldIfNeeded m_LastYield
                        Next i
                        If chunkCount > 0 And Not bridgeAborted Then
                            FlushWordLatexBatch actionId, scope, chunkStarts, chunkEnds, chunkItems, chunkCount, False, matchCount, stepCount, batchConverted, bridgeAborted, lastHttpErr
                        End If
                        handled = True
                    End If
                End If
            Else
                If errKind = BRIDGE_ERR_CONNECT Then
                    bridgeAborted = True
                ElseIf Len(lastHttpErr) > 0 Then
                    ReportClientError actionId, "", "toggle_tex", "analyze_latex", lastHttpErr, Left$(txt, 200)
                    MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
                    bridgeAborted = True
                End If
            End If
        End If
    End If
    If bridgeAborted Or handled Then GoTo Cleanup

    Set scope = sel.Range.Duplicate
    Dim omathsCol As Object, om As Object, mathRange As Object, omStart As Long
    Set omathsCol = scope.OMaths
    If omathsCol.Count = 0 And atCaret Then Set omathsCol = sel.OMaths
    Dim omCount As Long, omIdx As Long
    omCount = omathsCol.Count
    If omCount > 0 Then
        Dim omList() As Object
        ReDim omList(1 To omCount)
        omIdx = 0
        For Each om In omathsCol
            omIdx = omIdx + 1
            If omIdx > UBound(omList) Then ReDim Preserve omList(1 To omIdx + 64)
            Set omList(omIdx) = om
            YieldIfNeeded m_LastYield
        Next om

        Dim omChunkObjs() As Object, omChunkRanges() As Object, omChunkStarts() As Long, omChunkItems() As String
        ReDim omChunkObjs(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        ReDim omChunkRanges(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        ReDim omChunkStarts(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        ReDim omChunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        Dim omChunkCount As Long, omChunkBytes As Long, omItemJson As String
        omChunkCount = 0
        omChunkBytes = 0

        Dim omLastIdx As Long, omFirstIdx As Long, omSpanCount As Long
        Dim omBatchRange As Object, omBatchXml As String, omRangeReady As Boolean, omBulkHandled As Boolean
        Dim omStatus As String, omItems() As FlatOpcBatchItem, omItemCount As Long
        Dim omErrKind As Long, omErrMsg As String, omChunkIdx As Long

        omLastIdx = omIdx
        Do While omLastIdx >= 1 And Not bridgeAborted
            omFirstIdx = omLastIdx - MAX_SNIPPET_CHUNK_ITEMS + 1
            If omFirstIdx < 1 Then omFirstIdx = 1
            omSpanCount = omLastIdx - omFirstIdx + 1
            batchFound = batchFound + omSpanCount
            handled = True
            omBulkHandled = False

            If omSpanCount > 1 Then
                omRangeReady = False
                omBatchXml = ""
                On Error Resume Next
                Set omBatchRange = scope.Duplicate
                If omList(omFirstIdx).Range.Start < omList(omLastIdx).Range.Start Then
                    omBatchRange.SetRange omList(omFirstIdx).Range.Start, omList(omLastIdx).Range.End
                    If Err.Number = 0 Then
                        If omBatchRange.OMaths.Count = omSpanCount Then
                            omBatchXml = CompactFlatOpc(omBatchRange.WordOpenXML)
                            If Err.Number = 0 And Len(omBatchXml) > 0 And Len(omBatchXml) <= MAX_FLAT_OPC_BATCH_BYTES Then
                                omRangeReady = True
                            End If
                        End If
                    End If
                End If
                Err.Clear
                On Error GoTo ErrorHandler

                If omRangeReady Then
                    If CallConvertFlatOpcBatch(actionId, omBatchXml, "omaths", omSpanCount, omStatus, omItems, omItemCount, omErrKind, omErrMsg) Then
                        omBatchXml = ""
                        If omStatus = "ok" And omItemCount = omSpanCount Then
                            omBulkHandled = True
                            For omChunkIdx = omSpanCount - 1 To 0 Step -1
                                Set om = omList(omFirstIdx + omChunkIdx)
                                If omItems(omChunkIdx).Ok And Len(omItems(omChunkIdx).LatexText) > 0 Then
                                    Set mathRange = om.Range.Duplicate
                                    omStart = mathRange.Start
                                    om.Remove
                                    mathRange.SetRange omStart, omStart
                                    mathRange.Text = "$" & omItems(omChunkIdx).LatexText & "$"
                                    mathRange.Font.Position = 0
                                    mathRange.Font.Subscript = False
                                    mathRange.Font.Superscript = False
                                    batchConverted = batchConverted + 1
                                ElseIf Len(omItems(omChunkIdx).ErrorText) > 0 Then
                                    lastHttpErr = omItems(omChunkIdx).ErrorText
                                End If
                                stepCount = stepCount + 1
                                UpdateProgressStatus m_LastStatus, stepCount, omIdx
                                YieldIfNeeded m_LastYield
                            Next omChunkIdx
                        End If
                    Else
                        omBatchXml = ""
                        If omErrKind = BRIDGE_ERR_CONNECT Then
                            bridgeAborted = True
                            Exit Do
                        ElseIf Len(omErrMsg) > 0 Then
                            lastHttpErr = omErrMsg
                            ReportClientError actionId, "", "toggle_tex", "convert_flat_opc_omml", omErrMsg, ""
                            MsgBox omErrMsg, vbExclamation, "EqnTide Bridge"
                            bridgeAborted = True
                            Exit Do
                        End If
                    End If
                End If
                omBatchXml = ""
            End If

            If Not omBulkHandled And Not bridgeAborted Then
                For i = omLastIdx To omFirstIdx Step -1
                    Set om = omList(i)
                    Set mathRange = om.Range.Duplicate
                    omStart = mathRange.Start
                    omItemJson = BuildBatchItemJson(CStr(i), CompactFlatOpc(mathRange.WordOpenXML), "flat_opc", "latex", 12)
                    If omChunkCount > 0 And (omChunkCount >= MAX_SNIPPET_CHUNK_ITEMS Or omChunkBytes + Len(omItemJson) > MAX_SNIPPET_CHUNK_BYTES) Then
                        FlushWordOMathBatch actionId, omChunkObjs, omChunkRanges, omChunkStarts, omChunkItems, omChunkCount, omIdx, stepCount, batchConverted, bridgeAborted, lastHttpErr
                        omChunkCount = 0
                        omChunkBytes = 0
                        If bridgeAborted Then Exit For
                    End If
                    Set omChunkObjs(omChunkCount) = om
                    Set omChunkRanges(omChunkCount) = mathRange
                    omChunkStarts(omChunkCount) = omStart
                    omChunkItems(omChunkCount) = omItemJson
                    omChunkCount = omChunkCount + 1
                    omChunkBytes = omChunkBytes + Len(omItemJson)
                    YieldIfNeeded m_LastYield
                Next i
                If omChunkCount > 0 And Not bridgeAborted Then
                    FlushWordOMathBatch actionId, omChunkObjs, omChunkRanges, omChunkStarts, omChunkItems, omChunkCount, omIdx, stepCount, batchConverted, bridgeAborted, lastHttpErr
                    omChunkCount = 0
                    omChunkBytes = 0
                End If
            End If

            omLastIdx = omFirstIdx - 1
        Loop
    End If
    If bridgeAborted Then GoTo Cleanup

    Dim shapesCol As Object, shape As Object, shapeRange As Object, shapeXml As String
    Set shapesCol = scope.InlineShapes
    If shapesCol.Count = 0 Then Set shapesCol = sel.InlineShapes
    Dim rawShapeCount As Long
    rawShapeCount = shapesCol.Count
    If rawShapeCount > 0 Then
        Dim allShapes() As Object
        ReDim allShapes(1 To rawShapeCount)
        Dim scanIdx As Long, cls As Long
        scanIdx = 0
        For Each shape In shapesCol
            scanIdx = scanIdx + 1
            If scanIdx > UBound(allShapes) Then ReDim Preserve allShapes(1 To scanIdx + 64)
            Set allShapes(scanIdx) = shape
            If (scanIdx And 31) = 0 Then UpdateProgressStatus m_LastStatus, scanIdx, 0
            YieldIfNeeded m_LastYield
        Next shape

        Dim shpChunkRanges() As Object, shpChunkItems() As String
        ReDim shpChunkRanges(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        ReDim shpChunkItems(0 To MAX_SNIPPET_CHUNK_ITEMS - 1)
        Dim shpChunkCount As Long, shpChunkBytes As Long, shpItemJson As String
        shpChunkCount = 0
        shpChunkBytes = 0

        Dim shpLastIdx As Long, shpFirstIdx As Long, shpSpanCount As Long
        Dim hasCandidate As Boolean, shpScanPos As Long
        Dim shpBatchRange As Object, shpBatchXml As String, shpRangeReady As Boolean, shpBulkHandled As Boolean
        Dim shpStatus As String, shpItems() As FlatOpcBatchItem, shpItemCount As Long
        Dim shpErrKind As Long, shpErrMsg As String, shpChunkIdx As Long

        stepCount = 0
        shpLastIdx = scanIdx
        Do While shpLastIdx >= 1 And Not bridgeAborted
            shpFirstIdx = shpLastIdx - MAX_SNIPPET_CHUNK_ITEMS + 1
            If shpFirstIdx < 1 Then shpFirstIdx = 1
            shpSpanCount = shpLastIdx - shpFirstIdx + 1
            shpBulkHandled = False

            hasCandidate = False
            For shpScanPos = shpFirstIdx To shpLastIdx
                If QuickClassifyShape(allShapes(shpScanPos)) >= 0 Then
                    hasCandidate = True
                    Exit For
                End If
            Next shpScanPos

            If Not hasCandidate Then
                stepCount = stepCount + shpSpanCount
                UpdateProgressStatus m_LastStatus, stepCount, scanIdx
                YieldIfNeeded m_LastYield
            Else
                If shpSpanCount > 1 Then
                    shpRangeReady = False
                    shpBatchXml = ""
                    On Error Resume Next
                    Set shpBatchRange = scope.Duplicate
                    If allShapes(shpFirstIdx).Range.Start < allShapes(shpLastIdx).Range.Start Then
                        shpBatchRange.SetRange allShapes(shpFirstIdx).Range.Start, allShapes(shpLastIdx).Range.End
                        If Err.Number = 0 Then
                            If shpBatchRange.InlineShapes.Count = shpSpanCount Then
                                shpBatchXml = CompactFlatOpc(shpBatchRange.WordOpenXML)
                                If Err.Number = 0 And Len(shpBatchXml) > 0 And Len(shpBatchXml) <= MAX_FLAT_OPC_BATCH_BYTES Then
                                    shpRangeReady = True
                                End If
                            End If
                        End If
                    End If
                    Err.Clear
                    On Error GoTo ErrorHandler

                    If shpRangeReady Then
                        If CallConvertFlatOpcBatch(actionId, shpBatchXml, "inline_shapes", shpSpanCount, shpStatus, shpItems, shpItemCount, shpErrKind, shpErrMsg) Then
                            shpBatchXml = ""
                            If shpStatus = "ok" And shpItemCount = shpSpanCount Then
                                shpBulkHandled = True
                                For shpChunkIdx = shpSpanCount - 1 To 0 Step -1
                                    If shpItems(shpChunkIdx).IsEquation Then
                                        handled = True
                                        batchFound = batchFound + 1
                                        If shpItems(shpChunkIdx).Ok And Len(shpItems(shpChunkIdx).LatexText) > 0 Then
                                            Set shapeRange = allShapes(shpFirstIdx + shpChunkIdx).Range.Duplicate
                                            TrimTrailingRangeBreaks shapeRange
                                            shapeRange.Text = "$" & shpItems(shpChunkIdx).LatexText & "$"
                                            shapeRange.Font.Position = 0
                                            shapeRange.Font.Subscript = False
                                            shapeRange.Font.Superscript = False
                                            batchConverted = batchConverted + 1
                                        ElseIf Len(shpItems(shpChunkIdx).ErrorText) > 0 Then
                                            lastHttpErr = shpItems(shpChunkIdx).ErrorText
                                        End If
                                    End If
                                    stepCount = stepCount + 1
                                    UpdateProgressStatus m_LastStatus, stepCount, scanIdx
                                    YieldIfNeeded m_LastYield
                                Next shpChunkIdx
                            End If
                        Else
                            shpBatchXml = ""
                            If shpErrKind = BRIDGE_ERR_CONNECT Then
                                bridgeAborted = True
                                Exit Do
                            ElseIf Len(shpErrMsg) > 0 Then
                                lastHttpErr = shpErrMsg
                                ReportClientError actionId, "", "toggle_tex", "convert_flat_opc_shape", shpErrMsg, ""
                                MsgBox shpErrMsg, vbExclamation, "EqnTide Bridge"
                                bridgeAborted = True
                                Exit Do
                            End If
                        End If
                    End If
                    shpBatchXml = ""
                End If

                If Not shpBulkHandled And Not bridgeAborted Then
                    For i = shpLastIdx To shpFirstIdx Step -1
                        Set shape = allShapes(i)
                        Set shapeRange = shape.Range.Duplicate
                        cls = QuickClassifyShape(shape)
                        If cls >= 0 Then
                            shapeXml = ""
                            On Error Resume Next
                            shapeXml = shapeRange.WordOpenXML
                            On Error GoTo ErrorHandler
                            If cls = 1 Then
                                batchFound = batchFound + 1
                            ElseIf IsEquationShape(shape, shapeXml) Then
                                batchFound = batchFound + 1
                            Else
                                shapeXml = ""
                            End If
                            If Len(shapeXml) > 0 Then
                                shpItemJson = BuildBatchItemJson(CStr(i), CompactFlatOpc(shapeXml), "flat_opc", "latex", 12)
                                shapeXml = ""
                                If shpChunkCount > 0 And (shpChunkCount >= MAX_SNIPPET_CHUNK_ITEMS Or shpChunkBytes + Len(shpItemJson) > MAX_SNIPPET_CHUNK_BYTES) Then
                                    FlushWordShapeBatch actionId, shpChunkRanges, shpChunkItems, shpChunkCount, scanIdx, stepCount, batchConverted, bridgeAborted, lastHttpErr
                                    shpChunkCount = 0
                                    shpChunkBytes = 0
                                    If bridgeAborted Then Exit For
                                End If
                                Set shpChunkRanges(shpChunkCount) = shapeRange
                                shpChunkItems(shpChunkCount) = shpItemJson
                                shpChunkCount = shpChunkCount + 1
                                shpChunkBytes = shpChunkBytes + Len(shpItemJson)
                                handled = True
                            Else
                                stepCount = stepCount + 1
                                UpdateProgressStatus m_LastStatus, stepCount, scanIdx
                            End If
                        Else
                            stepCount = stepCount + 1
                            UpdateProgressStatus m_LastStatus, stepCount, scanIdx
                        End If
                        YieldIfNeeded m_LastYield
                    Next i
                    If shpChunkCount > 0 And Not bridgeAborted Then
                        FlushWordShapeBatch actionId, shpChunkRanges, shpChunkItems, shpChunkCount, scanIdx, stepCount, batchConverted, bridgeAborted, lastHttpErr
                        shpChunkCount = 0
                        shpChunkBytes = 0
                    End If
                End If
            End If

            shpLastIdx = shpFirstIdx - 1
        Loop
    End If
    If bridgeAborted Or handled Then GoTo Cleanup
    If atCaret Then
        MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
    Else
        If shapesCol.Count > 0 Or omathsCol.Count > 0 Or Len(Trim$(txt)) = 0 Then
            MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
            GoTo Cleanup
        End If
        Dim bareMatches() As LatexMatchSpan
        Dim bareMatchCount As Long, bareEnclosing As Long, bareOk As Boolean
        If Not CallAnalyzeLatex(txt, "bare_check", -1, bareMatches, bareMatchCount, bareEnclosing, bareOk, errKind, lastHttpErr) Then
            If errKind = BRIDGE_ERR_CONNECT Then
                bridgeAborted = True
            ElseIf Len(lastHttpErr) > 0 Then
                ReportClientError actionId, "", "toggle_tex", "analyze_latex_bare", lastHttpErr, Left$(txt, 200)
                MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
            End If
            GoTo Cleanup
        End If
        If Not bareOk Then
            MsgBox "Place the cursor inside a delimited LaTeX formula or select an equation.", vbInformation, "EqnTide"
            GoTo Cleanup
        End If
        Dim cleanLatex As String
        cleanLatex = Trim$(txt)
        Do While Len(cleanLatex) > 0 And (Right$(cleanLatex, 1) = vbCr Or Right$(cleanLatex, 1) = vbLf)
            cleanLatex = Left$(cleanLatex, Len(cleanLatex) - 1)
        Loop
        cleanLatex = Trim$(cleanLatex)
        If Len(cleanLatex) > 0 Then
            Dim opc As String
            opc = CallBridgeEx(cleanLatex, "latex", "flat_opc_mathtype", False, errKind, lastHttpErr, EquationFontSize(sel.Range), actionId, "toggle_tex")
            If errKind = BRIDGE_ERR_CONNECT Then
                bridgeAborted = True
            ElseIf errKind = BRIDGE_ERR_HTTP Then
                ReportClientError actionId, "", "toggle_tex", "convert_bare", lastHttpErr, Left$(cleanLatex, 200)
                MsgBox lastHttpErr, vbExclamation, "EqnTide Bridge"
            ElseIf Len(opc) > 0 Then
                InsertFlatOpcInline sel.Range.Duplicate, opc, True
            End If
        End If
    End If

Cleanup:
    On Error Resume Next
    If IsArray(toggleContinuation) Then RestoreContinuationFont toggleContinuation
    If hasUndoRecord Then Application.UndoRecord.EndCustomRecord
    Application.Options.Pagination = prevPagination
    Application.ScreenUpdating = prevScreenUpdating
    Application.StatusBar = False
    On Error GoTo 0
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

ErrorHandler:
    Dim errDesc As String, errNum As Long
    errNum = Err.Number
    errDesc = Err.Description
    If Len(errDesc) = 0 Then errDesc = "VBA Error " & CStr(errNum)
    On Error Resume Next
    If hasUndoRecord Then Application.UndoRecord.EndCustomRecord
    Application.Options.Pagination = prevPagination
    Application.ScreenUpdating = prevScreenUpdating
    Application.StatusBar = False
    On Error GoTo 0
    ReportClientError actionId, "", "toggle_tex", "toggle_latex_macro", errDesc, Left$(txt, 200)
    MsgBox "Error in Toggle LaTeX: " & errDesc, vbExclamation, "EqnTide"
End Sub

Private Sub FlushWordLatexBatch( _
    ByVal actionId As String, _
    ByVal scope As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkEnds() As Long, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByVal moveCursorAfter As Boolean, _
    ByVal totalCount As Long, _
    ByRef stepCount As Long, _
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

    Dim applyCount As Long, idx As Long, subRng As Object
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    Set subRng = scope.Duplicate
    For idx = 0 To applyCount - 1
        If results(idx).Ok And Len(results(idx).ResultText) > 0 Then
            subRng.SetRange chunkStarts(idx), chunkEnds(idx)
            InsertFlatOpcInline subRng, results(idx).ResultText, moveCursorAfter
            batchConverted = batchConverted + 1
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
        stepCount = stepCount + 1
        UpdateProgressStatus m_LastStatus, stepCount, totalCount
        YieldIfNeeded m_LastYield
    Next idx
End Sub

Private Sub FlushWordOMathBatch( _
    ByVal actionId As String, _
    ByRef chunkOms() As Object, _
    ByRef chunkRanges() As Object, _
    ByRef chunkStarts() As Long, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByVal totalCount As Long, _
    ByRef stepCount As Long, _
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
            ReportClientError actionId, "", "toggle_tex", "convert_snippets_omml", errMsg, ""
        End If
        Exit Sub
    End If

    Dim applyCount As Long, idx As Long, mathRange As Object
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    For idx = 0 To applyCount - 1
        If results(idx).Ok And Len(results(idx).ResultText) > 0 Then
            Set mathRange = chunkRanges(idx)
            chunkOms(idx).Remove
            mathRange.SetRange chunkStarts(idx), chunkStarts(idx)
            mathRange.Text = "$" & results(idx).ResultText & "$"
            mathRange.Font.Position = 0
            mathRange.Font.Subscript = False
            mathRange.Font.Superscript = False
            batchConverted = batchConverted + 1
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
        stepCount = stepCount + 1
        UpdateProgressStatus m_LastStatus, stepCount, totalCount
        YieldIfNeeded m_LastYield
    Next idx
End Sub

Private Sub FlushWordShapeBatch( _
    ByVal actionId As String, _
    ByRef chunkRanges() As Object, _
    ByRef chunkItems() As String, _
    ByVal chunkCount As Long, _
    ByVal totalCount As Long, _
    ByRef stepCount As Long, _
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
            ReportClientError actionId, "", "toggle_tex", "convert_snippets_shape", errMsg, ""
        End If
        Exit Sub
    End If

    Dim applyCount As Long, idx As Long, shapeRange As Object
    applyCount = chunkCount
    If resultCount < applyCount Then applyCount = resultCount
    For idx = 0 To applyCount - 1
        If results(idx).Ok And Len(results(idx).ResultText) > 0 Then
            Set shapeRange = chunkRanges(idx)
            TrimTrailingRangeBreaks shapeRange
            shapeRange.Text = "$" & results(idx).ResultText & "$"
            shapeRange.Font.Position = 0
            shapeRange.Font.Subscript = False
            shapeRange.Font.Superscript = False
            batchConverted = batchConverted + 1
        ElseIf Len(results(idx).ErrorText) > 0 Then
            lastHttpErr = results(idx).ErrorText
        End If
        stepCount = stepCount + 1
        UpdateProgressStatus m_LastStatus, stepCount, totalCount
        YieldIfNeeded m_LastYield
    Next idx
End Sub

' =========================================================================
' Insert / Edit Equations
' =========================================================================

Public Sub InsertEquationMacro()
    EditInNativeDesktop False
End Sub

Public Sub EditEquationMacro()
    EditInNativeDesktop True
End Sub

Public Sub UpgradeMathTypeMacro()
    On Error GoTo UpgradeError

    Dim doc As Object
    Set doc = ActiveDocument
    If doc Is Nothing Then
        MsgBox "No active document found.", vbExclamation, "EqnTide"
        Exit Sub
    End If

    ' Check if document is saved on disk as .docx
    Dim docPath As String
    docPath = doc.FullName
    If Len(doc.Path) = 0 Or LCase(Right(doc.Name, 5)) <> ".docx" Then
        Dim answer As VbMsgBoxResult
        answer = MsgBox("To upgrade all legacy MathType equations with the high-speed converter, please save your document as a .docx file first." & vbCrLf & vbCrLf & _
                        "Would you like to open the Batch Document Converter instead?", vbYesNo + vbInformation, "EqnTide")
        If answer = vbYes Then
            BatchConverterMacro
        End If
        Exit Sub
    End If

    Dim confirmMsg As String
    confirmMsg = "Upgrade all legacy MathType equations in:" & vbCrLf & docPath & vbCrLf & vbCrLf & _
                 "Click [Yes] to upgrade to Modern MathType 7 (OLE DSMT4 + EMF-MTEF)." & vbCrLf & _
                 "Click [No] to upgrade to Native Word OMML (<m:oMath>)." & vbCrLf & _
                 "Click [Cancel] to abort."

    Dim choice As VbMsgBoxResult
    choice = MsgBox(confirmMsg, vbYesNoCancel + vbQuestion, "EqnTide - Upgrade Equations")
    If choice = vbCancel Then Exit Sub

    Dim targetMode As String
    If choice = vbYes Then
        targetMode = "upgrade_mathtype"
    Else
        targetMode = "upgrade_omml"
    End If

    If doc.ReadOnly Then
        MsgBox "This document is read-only. Save a writable copy before upgrading it.", vbInformation, "EqnTide"
        Exit Sub
    End If
    Dim reopenNeeded As Boolean
    Dim http As Object
    Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
    http.Open "POST", BRIDGE_ROOT & "/convert/document", False
    http.setRequestHeader "Content-Type", "application/json"
    SetBridgeTokenHeader http

    Dim payload As String
    payload = "{""input_path"":" & JsonEscape(docPath) & ",""target"":" & JsonEscape(targetMode) & "}"
    doc.Save
    If Not doc.Saved Then Err.Raise vbObjectError + 110, , "Word did not save the document."
    doc.Close 0
    Dim openDoc As Object
    For Each openDoc In Application.Documents
        If StrComp(openDoc.FullName, docPath, vbTextCompare) = 0 Then
            Err.Raise vbObjectError + 111, , "Word did not close the document."
        End If
    Next openDoc
    reopenNeeded = True
    http.send payload

    Documents.Open docPath
    reopenNeeded = False
    If http.Status = 200 Then
        Dim resp As String
        resp = http.responseText
        Dim found As String, converted As String, errors As String
        found = ExtractJsonField(resp, "found")
        converted = ExtractJsonField(resp, "converted")
        errors = ExtractJsonField(resp, "errors")

        MsgBox "Upgrade Succeeded!" & vbCrLf & vbCrLf & _
               "Equations Found: " & found & vbCrLf & _
               "Successfully Upgraded: " & converted & vbCrLf & _
               "Errors: " & errors, vbInformation, "EqnTide"
    Else
        MsgBox "Bridge Server returned HTTP " & http.Status & ": " & http.responseText, vbExclamation, "EqnTide"
    End If
    Exit Sub

UpgradeError:
    Dim detail As String
    detail = Err.Description
    If reopenNeeded Then
        On Error Resume Next
        Err.Clear
        Documents.Open docPath
        If Err.Number <> 0 Then detail = detail & vbCrLf & "Open the saved document at: " & docPath
        On Error GoTo 0
    End If
    MsgBox "Cannot upgrade equations: " & detail, vbExclamation, "EqnTide"
End Sub

Public Sub BatchConverterMacro()
    On Error GoTo LaunchError
    CreateObject("WScript.Shell").Run "eqntide://open?tab=batch", 1, False
    Exit Sub
LaunchError:
    MsgBox "Please install EqnTide desktop and register its URI handler.", vbExclamation, "EqnTide"
End Sub

Private Sub EditInNativeDesktop(ByVal editExisting As Boolean)
    Dim actionId As String, opName As String
    actionId = NewActionId("word")
    If editExisting Then
        opName = "edit"
    Else
        opName = "insert"
    End If

    On Error GoTo EditError
    Dim target As Object
    Set target = Selection.Range.Duplicate
    Dim inputData As String, inputFormat As String
    inputFormat = "mathml"
    If editExisting Then
        If Selection.OMaths.Count > 0 Then
            Set target = Selection.OMaths(1).Range.Duplicate
            inputData = CompactFlatOpc(target.WordOpenXML)
            inputFormat = "flat_opc"
        ElseIf Selection.InlineShapes.Count > 0 Then
            Set target = Selection.InlineShapes(1).Range.Duplicate
            inputData = CompactFlatOpc(target.WordOpenXML)
            inputFormat = "flat_opc"
        Else
            inputData = StripDelimiters(target.Text)
            inputFormat = "latex"
        End If
    End If

    Dim continuation As Variant
    continuation = CaptureContinuationFont(target, editExisting)
    Dim sourceDocument As Object
    Set sourceDocument = target.Document

    Dim fontPt As Single
    fontPt = EquationFontSize(target, Not editExisting)

    ' Registered by the native NSIS installer or portable register-uri.ps1.
    CreateObject("WScript.Shell").Run "eqntide://open", 1, False
    Dim http As Object, response As String, sessionId As String
    Dim attempts As Long
    For attempts = 1 To 20
        On Error Resume Next
        Set http = CreateObject("MSXML2.ServerXMLHTTP.6.0")
        http.setTimeouts 1000, 1000, 2000, 3000
        http.Open "POST", BRIDGE_ROOT & "/session/open", False
        http.setRequestHeader "Content-Type", "application/json"
        SetBridgeTokenHeader http
        http.send "{""action_id"":" & JsonEscape(actionId) & ",""source_app"":" & JsonEscape(SOURCE_APP) & ",""operation"":" & JsonEscape(opName) & ",""data"":" & JsonEscapeForFormat(inputData, inputFormat) & ",""format"":" & JsonEscape(inputFormat) & ",""target_mode"":""mathtype"",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
        response = ""
        If Err.Number = 0 Then
            If http.Status = 200 Then response = http.responseText
        End If
        Err.Clear
        On Error GoTo EditError
        sessionId = ExtractJsonField(response, "session_id")
        If Len(sessionId) > 0 Then Exit For
        DoEvents
    Next attempts
    If Len(sessionId) = 0 Then Err.Raise vbObjectError + 101, , "The local bridge did not start."

    ' The bridge also launches/focuses the native editor for this exact session.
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
            Dim flatOpc As String
            flatOpc = ExtractJsonField(response, "flat_opc")
            If Len(flatOpc) = 0 Then Err.Raise vbObjectError + 103, , "The editor returned an empty result."
            If Not (ActiveDocument Is sourceDocument) Then Exit Sub
            InsertFlatOpcInline target, flatOpc, True, continuation
            RestoreContinuationFont continuation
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

' =========================================================================
' Helper Functions
' =========================================================================

Private Sub YieldIfNeeded(ByRef lastYield As Double)
    Dim nowT As Double
    nowT = Timer
    If nowT < lastYield Or (nowT - lastYield) >= 0.15 Then
        DoEvents
        lastYield = Timer
    End If
End Sub

Private Sub UpdateProgressStatus(ByRef lastStatus As Double, ByVal doneCount As Long, ByVal totalCount As Long)
    Dim nowT As Double
    nowT = Timer
    If nowT < lastStatus Or (nowT - lastStatus) >= 0.25 Then
        On Error Resume Next
        If totalCount > 0 Then
            Application.StatusBar = "EqnTide: Converting equations (" & doneCount & " / " & totalCount & ")..."
        Else
            Application.StatusBar = "EqnTide: Scanning equations (" & doneCount & ")..."
        End If
        On Error GoTo 0
        lastStatus = Timer
    End If
End Sub

Private Sub TrimTrailingRangeBreaks(ByVal target As Object)
    Dim tail As Object
    Set tail = target.Duplicate
    Do While target.End > target.Start
        tail.SetRange target.End - 1, target.End
        If tail.Text <> vbCr And tail.Text <> vbLf And tail.Text <> Chr$(7) Then Exit Do
        target.End = target.End - 1
    Loop
End Sub

' Returns 1 if definitely an equation, -1 if definitely NOT an equation, 0 if XML check is needed.
Private Function QuickClassifyShape(ByVal shape As Object) As Long
    On Error Resume Next
    If shape.AlternativeText = "EqnTide equation" Then
        QuickClassifyShape = 1
        Exit Function
    End If
    Dim st As Long
    st = 0
    st = shape.Type
    If st = wdInlineShapeEmbeddedOLEObject Or st = wdInlineShapeLinkedOLEObject Then
        Dim progId As String
        progId = ""
        progId = LCase$(shape.OLEFormat.ProgID)
        If Len(progId) > 0 Then
            If progId Like "equation.*" Or progId Like "mathtype*" Then
                QuickClassifyShape = 1
            Else
                QuickClassifyShape = -1
            End If
            Exit Function
        End If
        QuickClassifyShape = 0
        Exit Function
    End If
    If st = wdInlineShapePicture Or st = wdInlineShapeLinkedPicture Then
        QuickClassifyShape = 0
        Exit Function
    End If
    If st > 0 Then
        QuickClassifyShape = -1
    Else
        QuickClassifyShape = 0
    End If
    On Error GoTo 0
End Function

Private Function IsBloatedFlatOpcPart(ByVal lowerPartName As String) As Boolean
    If Len(lowerPartName) = 0 Then Exit Function
    Select Case lowerPartName
        Case "/word/styles.xml", "/word/styleswitheffects.xml", "/word/numbering.xml", _
             "/word/fonttable.xml", "/word/settings.xml", "/word/websettings.xml"
            IsBloatedFlatOpcPart = True
            Exit Function
    End Select
    If Left$(lowerPartName, 12) = "/word/theme/" _
        Or Left$(lowerPartName, 10) = "/docprops/" _
        Or Left$(lowerPartName, 11) = "/customxml/" Then
        IsBloatedFlatOpcPart = True
    End If
End Function

Private Function CompactFlatOpc(ByRef xml As String) As String
    If Len(xml) < 16384 Then
        CompactFlatOpc = xml
        Exit Function
    End If
    Dim firstPart As Long
    firstPart = InStr(1, xml, "<pkg:part ", vbBinaryCompare)
    If firstPart = 0 Then
        CompactFlatOpc = xml
        Exit Function
    End If

    Dim parts() As String
    Dim cap As Long, cnt As Long
    cap = 16
    ReDim parts(0 To cap - 1)
    parts(0) = Left$(xml, firstPart - 1)
    cnt = 1

    Dim pos As Long, tagEnd As Long, partEnd As Long, tailPos As Long
    Dim partName As String, nameStart As Long, nameEnd As Long, headerText As String
    pos = firstPart
    tailPos = firstPart
    Do While pos > 0
        tagEnd = InStr(pos, xml, ">", vbBinaryCompare)
        If tagEnd = 0 Then
            CompactFlatOpc = xml
            Exit Function
        End If
        If Mid$(xml, tagEnd - 1, 1) = "/" Then
            partEnd = tagEnd + 1
        Else
            partEnd = InStr(tagEnd + 1, xml, "</pkg:part>", vbBinaryCompare)
            If partEnd = 0 Then
                CompactFlatOpc = xml
                Exit Function
            End If
            partEnd = partEnd + 11
        End If

        headerText = Mid$(xml, pos, tagEnd - pos + 1)
        partName = ""
        nameStart = InStr(1, headerText, "pkg:name=""", vbBinaryCompare)
        If nameStart = 0 Then nameStart = InStr(1, headerText, "name=""", vbBinaryCompare)
        If nameStart > 0 Then
            nameStart = InStr(nameStart, headerText, """", vbBinaryCompare) + 1
            nameEnd = InStr(nameStart, headerText, """", vbBinaryCompare)
            If nameEnd > nameStart Then
                partName = LCase$(Mid$(headerText, nameStart, nameEnd - nameStart))
                If Left$(partName, 1) <> "/" Then partName = "/" & partName
            End If
        End If

        If Not IsBloatedFlatOpcPart(partName) Then
            If cnt >= cap Then
                cap = cap * 2
                ReDim Preserve parts(0 To cap - 1)
            End If
            parts(cnt) = Mid$(xml, pos, partEnd - pos)
            cnt = cnt + 1
        End If

        tailPos = partEnd
        pos = InStr(partEnd, xml, "<pkg:part ", vbBinaryCompare)
    Loop

    If tailPos <= Len(xml) Then
        If cnt >= cap Then
            cap = cap + 1
            ReDim Preserve parts(0 To cap - 1)
        End If
        parts(cnt) = Mid$(xml, tailPos)
        cnt = cnt + 1
    End If

    ReDim Preserve parts(0 To cnt - 1)
    CompactFlatOpc = Join(parts, "")
End Function

' Choose equation rendering size independently of the continuation caret font.
Private Function EquationFontSize(ByVal target As Object, Optional ByVal preferLeft As Boolean = False) As Single
    Dim fontPt As Single
    fontPt = 0
    On Error Resume Next
    fontPt = target.Font.Size
    If preferLeft And target.Start = target.End Then
        Dim paragraphStart As Long
        paragraphStart = target.Paragraphs(1).Range.Start
        If target.Start > paragraphStart Then
            Dim leftRange As Object
            Set leftRange = target.Duplicate
            leftRange.SetRange target.Start - 1, target.Start
            If leftRange.InlineShapes.Count = 0 And leftRange.OMaths.Count = 0 _
                And leftRange.Fields.Count = 0 And leftRange.Text <> ChrW(&H200C) Then
                Dim leftSize As Single
                leftSize = leftRange.Font.Size
                If leftSize >= 1 And leftSize <= 200 Then fontPt = leftSize
            Else
                Dim adjacentFont As Variant
                adjacentFont = CaptureContinuationFont(target, True)
                If Not IsEmpty(adjacentFont(1)) Then fontPt = adjacentFont(1)
            End If
        Else
            ' At paragraph start, preserve an explicit typing size if available.
            fontPt = Selection.Font.Size
        End If
    End If
    If fontPt < 1 Or fontPt > 200 Then fontPt = Selection.Font.Size
    If fontPt < 1 Or fontPt > 200 Then fontPt = 12
    On Error GoTo 0
    EquationFontSize = fontPt
End Function

' Copy scalar font values before importing XML; never keep a live Font snapshot.
Private Function CaptureContinuationFont(ByVal target As Object, ByVal editing As Boolean) As Variant
    Dim values As Variant
    values = Array(Empty, Empty, Empty, Empty)
    Dim fontSource As Object
    On Error Resume Next
    If editing Then
        Dim paragraphRange As Object
        Set paragraphRange = target.Paragraphs(1).Range
        Dim candidate As Object
        Dim direction As Long, offset As Long
        For direction = -1 To 1 Step 2
            If direction = -1 Then
                offset = target.Start - 1
            Else
                offset = target.End
            End If
            Do While offset >= paragraphRange.Start And offset < paragraphRange.End
                Set candidate = target.Duplicate
                candidate.SetRange offset, offset + 1
                If candidate.Fields.Count > 0 Then
                    Dim nextOffset As Long
                    If direction = -1 Then
                        nextOffset = candidate.Fields(1).Code.Start - 2
                        If nextOffset >= offset Then nextOffset = offset - 1
                    Else
                        nextOffset = candidate.Fields(1).Result.End + 1
                        If nextOffset <= offset Then nextOffset = offset + 1
                    End If
                    offset = nextOffset
                Else
                    Dim character As String
                    character = candidate.Text
                    If Len(character) > 0 And character <> vbCr And character <> vbLf _
                        And character <> Chr(7) And character <> ChrW(&H200C) _
                        And character <> Chr(1) And character <> Chr(19) _
                        And character <> Chr(20) And character <> Chr(21) Then
                        If candidate.InlineShapes.Count = 0 And candidate.OMaths.Count = 0 Then
                            Set fontSource = candidate.Font
                            Exit Do
                        End If
                    End If
                    offset = offset + direction
                End If
            Loop
            If Not fontSource Is Nothing Then Exit For
        Next direction
        If fontSource Is Nothing Then Set fontSource = paragraphRange.Style.Font
    Else
        Set fontSource = target.Font
        If Selection.Start = Selection.End Then Set fontSource = Selection.Font
    End If
    Err.Clear
    Dim value As Variant
    value = Empty
    value = fontSource.Name
    If VarType(value) = vbString Then
        If Len(value) > 0 Then values(0) = value
    End If
    value = Empty
    value = fontSource.Size
    If IsNumeric(value) And Not IsEmpty(value) Then
        If value >= 1 And value <= 200 Then values(1) = value
    End If
    value = Empty
    value = fontSource.Bold
    If Not IsEmpty(value) Then
        If value = 0 Or value = -1 Then values(2) = value
    End If
    value = Empty
    value = fontSource.Italic
    If Not IsEmpty(value) Then
        If value = 0 Or value = -1 Then values(3) = value
    End If
    On Error GoTo 0
    CaptureContinuationFont = values
End Function

Private Sub RestoreContinuationFont(ByVal values As Variant)
    On Error Resume Next
    If Selection.Start <> Selection.End Then Exit Sub
    If Not IsEmpty(values(0)) Then Selection.Font.Name = values(0)
    If Not IsEmpty(values(1)) Then Selection.Font.Size = values(1)
    If Not IsEmpty(values(2)) Then Selection.Font.Bold = values(2)
    If Not IsEmpty(values(3)) Then Selection.Font.Italic = values(3)
    Selection.Font.Position = 0
    Selection.Font.Subscript = False
    Selection.Font.Superscript = False
    On Error GoTo 0
End Sub

Private Sub InsertFlatOpcInline(ByVal target As Object, ByVal flatOpc As String, ByVal moveCursorAfter As Boolean, Optional ByVal continuation As Variant)
    If IsMissing(continuation) Then continuation = CaptureContinuationFont(target, False)
    TrimTrailingRangeBreaks target
    Dim tail As Object
    Set tail = target.Duplicate

    Dim insertPos As Long
    insertPos = target.Start
    Dim replaced As Long
    replaced = target.End - insertPos
    Dim originalEnd As Long
    originalEnd = target.StoryLength
    Dim suffixLen As Long
    suffixLen = 32
    If target.End + suffixLen > originalEnd Then suffixLen = originalEnd - target.End
    Dim suffix As String
    If suffixLen > 0 Then
        tail.SetRange target.End, target.End + suffixLen
        suffix = tail.Text
    Else
        suffix = ""
    End If

    target.InsertXML flatOpc

    Dim newEnd As Long
    newEnd = target.StoryLength
    Dim insertedEnd As Long
    insertedEnd = insertPos + newEnd - originalEnd + replaced

    If insertedEnd > insertPos And insertedEnd <= newEnd Then
        Dim verifyLen As Long
        verifyLen = Len(suffix)
        Dim actualSuffix As String
        If verifyLen > 0 And insertedEnd + verifyLen <= newEnd Then
            tail.SetRange insertedEnd, insertedEnd + verifyLen
            actualSuffix = tail.Text
        ElseIf verifyLen = 0 Then
            actualSuffix = ""
        Else
            actualSuffix = vbNullString
        End If
        If actualSuffix = suffix Then
            Dim breaks As Long
            Dim ch As String
            For breaks = 1 To 2
                If insertedEnd <= insertPos Then Exit For
                tail.SetRange insertedEnd - 1, insertedEnd
                ch = tail.Text
                If ch <> vbCr And ch <> vbLf Then Exit For
                tail.Delete
                insertedEnd = insertedEnd - 1
            Next breaks
        End If
    End If

    ' Persist the prose font on OLE runs for navigation back to the equation.
    On Error Resume Next
    Dim importedRange As Object, importedShape As Object
    Set importedRange = target.Duplicate
    importedRange.SetRange insertPos, insertedEnd
    For Each importedShape In importedRange.InlineShapes
        If Not IsEmpty(continuation(0)) Then importedShape.Range.Font.Name = continuation(0)
        If Not IsEmpty(continuation(1)) Then importedShape.Range.Font.Size = continuation(1)
        If Not IsEmpty(continuation(2)) Then importedShape.Range.Font.Bold = continuation(2)
        If Not IsEmpty(continuation(3)) Then importedShape.Range.Font.Italic = continuation(3)
    Next importedShape
    On Error GoTo 0

    If moveCursorAfter And insertedEnd >= insertPos Then
        Dim afterRng As Object
        Set afterRng = target.Duplicate
        afterRng.SetRange insertedEnd, insertedEnd
        afterRng.Select
        On Error Resume Next
        Selection.Collapse wdCollapseEnd
        Selection.Font.Position = 0
        Selection.Font.Subscript = False
        Selection.Font.Superscript = False
        RestoreContinuationFont continuation
        On Error GoTo 0
    End If
End Sub

Private Function IsEquationShape(ByVal shape As Object, ByVal shapeXml As String) As Boolean
    Dim cls As Long
    cls = QuickClassifyShape(shape)
    If cls = 1 Then
        IsEquationShape = True
        Exit Function
    ElseIf cls = -1 Then
        Exit Function
    End If
    If InStr(1, shapeXml, "Equation.", vbTextCompare) > 0 _
        Or InStr(1, shapeXml, "MathType", vbTextCompare) > 0 _
        Or InStr(1, shapeXml, "EqnTide equation", vbTextCompare) > 0 Then
        IsEquationShape = True
    End If
End Function

Private Function ResolveMatchRange(ByVal scope As Object, ByVal expected As String, ByVal guessStart As Long, ByVal minStart As Long, ByVal maxEnd As Long) As Object
    Dim matchLen As Long
    matchLen = Len(expected)
    If matchLen = 0 Or maxEnd - minStart < matchLen Then Exit Function

    Dim probe As Object
    Set probe = scope.Duplicate
    If guessStart >= minStart And guessStart + matchLen <= maxEnd Then
        probe.SetRange guessStart, guessStart + matchLen
        If probe.Text = expected Then
            Set ResolveMatchRange = probe
            Exit Function
        End If
    End If

    Dim winStart As Long, winEnd As Long
    winStart = guessStart - 256
    If winStart < minStart Then winStart = minStart
    winEnd = guessStart + matchLen + 256
    If winEnd > maxEnd Then winEnd = maxEnd
    If winEnd - winStart >= matchLen Then
        Set ResolveMatchRange = ScanRangeForMatch(probe, expected, winStart, winEnd)
        If Not ResolveMatchRange Is Nothing Then Exit Function
    End If

    Set ResolveMatchRange = ScanRangeForMatch(probe, expected, minStart, maxEnd)
End Function

Private Function ScanRangeForMatch(ByVal probe As Object, ByVal expected As String, ByVal rangeStart As Long, ByVal rangeEnd As Long) As Object
    Dim matchLen As Long
    matchLen = Len(expected)
    If rangeEnd - rangeStart < matchLen Then Exit Function

    Dim firstCh As String
    firstCh = Left$(expected, 1)
    Dim chunkSpan As Long, overlap As Long
    chunkSpan = 512
    overlap = matchLen + 8
    Dim chunkStart As Long, chunkEnd As Long, chunkText As String
    Dim pos As Long, scanEnd As Long, hitIdx As Long, guessPos As Long
    For chunkStart = rangeStart To rangeEnd - matchLen Step chunkSpan
        chunkEnd = chunkStart + chunkSpan + overlap
        If chunkEnd > rangeEnd Then chunkEnd = rangeEnd
        probe.SetRange chunkStart, chunkEnd
        chunkText = probe.Text
        hitIdx = InStr(1, chunkText, expected, vbBinaryCompare)
        If hitIdx > 0 Then
            If Len(chunkText) = (chunkEnd - chunkStart) Then
                guessPos = chunkStart + hitIdx - 1
                If guessPos + matchLen <= rangeEnd Then
                    probe.SetRange guessPos, guessPos + matchLen
                    If probe.Text = expected Then
                        Set ScanRangeForMatch = probe
                        Exit Function
                    End If
                End If
            End If
            scanEnd = chunkEnd - matchLen
            If scanEnd > chunkStart + chunkSpan + overlap - matchLen Then scanEnd = chunkStart + chunkSpan + overlap - matchLen
            For pos = chunkStart To scanEnd
                probe.SetRange pos, pos + 1
                If probe.Text = firstCh Then
                    probe.SetRange pos, pos + matchLen
                    If probe.Text = expected Then
                        Set ScanRangeForMatch = probe
                        Exit Function
                    End If
                End If
                YieldIfNeeded m_LastYield
            Next pos
        End If
        YieldIfNeeded m_LastYield
        If chunkEnd >= rangeEnd Then Exit For
    Next chunkStart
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
    s = Trim(s)
    If Left(s, 2) = "$$" And Right(s, 2) = "$$" Then
        StripDelimiters = Mid(s, 3, Len(s) - 4)
    ElseIf Left(s, 2) = "\[" And Right(s, 2) = "\]" Then
        StripDelimiters = Mid(s, 3, Len(s) - 4)
    ElseIf Left(s, 2) = "\(" And Right(s, 2) = "\)" Then
        StripDelimiters = Mid(s, 3, Len(s) - 4)
    ElseIf Left(s, 1) = "$" And Right(s, 1) = "$" Then
        StripDelimiters = Mid(s, 2, Len(s) - 2)
    Else
        StripDelimiters = s
    End If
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
            m_CachedBridgeToken = Trim(Replace(Replace(ts.ReadAll, vbCr, ""), vbLf, ""))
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

Private Function SendBridgePostJson( _
    ByVal endpointPath As String, _
    ByRef payload As String, _
    ByVal showHttpErrors As Boolean, _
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
    MsgBox errMsg & vbCrLf & _
           "Please ensure eqntide-desktop.exe (or start-server.bat) is running!", vbCritical, "EqnTide"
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
    ByRef errMsg As String _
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
    If Not SendBridgePostJson("/analyze/latex", payload, False, respText, errKind, errMsg) Then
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
    If fontPt < 1 Or fontPt > 200 Then fontPt = 12
    Dim itemHead As String, itemTail As String
    itemHead = "{""id"":" & JsonEscape(itemId) & ",""data"":"
    itemTail = ",""from"":" & JsonEscape(fromFmt) & _
               ",""to"":" & JsonEscape(toFmt) & _
               ",""font_pt"":" & FormatSingleInvariant(fontPt) & "}"
    BuildBatchItemJson = itemHead & JsonEscapeForFormat(dataStr, fromFmt) & itemTail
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
    If Not SendBridgePostJson("/convert/snippets", payload, False, respText, errKind, errMsg) Then
        Exit Function
    End If
    If Not ParseBatchConvertResponse(respText, results, resultCount) Then
        errKind = BRIDGE_ERR_HTTP
        errMsg = "Invalid JSON response from /convert/snippets"
        Exit Function
    End If
    CallBridgeSnippets = True
End Function

Private Function CallConvertFlatOpcBatch( _
    ByVal actionId As String, _
    ByRef flatOpc As String, _
    ByVal targetKind As String, _
    ByVal expectedCount As Long, _
    ByRef outStatus As String, _
    ByRef items() As FlatOpcBatchItem, _
    ByRef itemCount As Long, _
    ByRef errKind As Long, _
    ByRef errMsg As String _
) As Boolean
    outStatus = ""
    itemCount = 0

    Dim payload As String
    payload = "{""flat_opc"":" & JsonEscapeXml(flatOpc) & _
              ",""target_kind"":" & JsonEscape(targetKind) & _
              ",""expected_count"":" & CStr(expectedCount) & _
              ",""action_id"":" & JsonEscape(actionId) & _
              ",""source_app"":" & JsonEscape(SOURCE_APP) & _
              ",""operation"":""toggle_tex""}"

    Dim respText As String
    If Not SendBridgePostJson("/convert/flat-opc-batch", payload, False, respText, errKind, errMsg) Then
        Exit Function
    End If
    payload = ""
    If Not ParseFlatOpcBatchResponse(respText, outStatus, items, itemCount) Then
        errKind = BRIDGE_ERR_HTTP
        errMsg = "Invalid JSON response from /convert/flat-opc-batch"
        Exit Function
    End If
    CallConvertFlatOpcBatch = True
End Function

Private Function CallBridge(ByRef dataStr As String, ByVal fromFmt As String, ByVal toFmt As String, Optional ByVal fontPt As Single = 12) As String
    Dim errKind As Long, errMsg As String
    CallBridge = CallBridgeEx(dataStr, fromFmt, toFmt, True, errKind, errMsg, fontPt)
End Function

Private Function CallBridgeEx( _
    ByRef dataStr As String, _
    ByVal fromFmt As String, _
    ByVal toFmt As String, _
    ByVal showHttpErrors As Boolean, _
    ByRef errKind As Long, _
    ByRef errMsg As String, _
    Optional ByVal fontPt As Single = 12, _
    Optional ByVal actionId As String = "", _
    Optional ByVal operation As String = "" _
) As String
    If fontPt < 1 Or fontPt > 200 Then fontPt = 12
    Dim payload As String
    payload = "{""data"":" & JsonEscapeForFormat(dataStr, fromFmt) & _
              ",""from"":" & JsonEscape(fromFmt) & _
              ",""to"":" & JsonEscape(toFmt) & _
              ",""font_pt"":" & FormatSingleInvariant(fontPt) & _
              ",""source_app"":" & JsonEscape(SOURCE_APP)
    If Len(actionId) > 0 Then payload = payload & ",""action_id"":" & JsonEscape(actionId)
    If Len(operation) > 0 Then payload = payload & ",""operation"":" & JsonEscape(operation)
    payload = payload & "}"

    Dim respText As String
    If SendBridgePostJson("/convert/snippet", payload, showHttpErrors, respText, errKind, errMsg) Then
        CallBridgeEx = ExtractJsonResult(respText)
    End If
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

Private Function ExtractJsonResult(ByRef json As String) As String
    ExtractJsonResult = ExtractJsonField(json, "result")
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

' Single forward pass: flat-opc batch items are parsed in place and never pre-skipped.
Private Function ParseFlatOpcBatchResponse( _
    ByRef json As String, _
    ByRef outStatus As String, _
    ByRef items() As FlatOpcBatchItem, _
    ByRef itemCount As Long _
) As Boolean
    outStatus = ""
    itemCount = 0

    Dim pos As Long, nLen As Long
    nLen = Len(json)
    pos = 1
    JsonSkipWs json, pos
    If pos > nLen Then Exit Function
    If Mid$(json, pos, 1) <> "{" Then Exit Function
    pos = pos + 1

    Dim hasStatus As Boolean, hasItems As Boolean
    Dim key As String, valText As String, valKind As Long
    Dim arrayEnded As Boolean, cap As Long
    Dim rKey As String, rVal As String, rKind As Long, rValPos As Long
    Do While JsonNextKey(json, pos, key)
        If key = "items" And pos <= nLen And Mid$(json, pos, 1) = "[" Then
            hasItems = True
            pos = pos + 1
            cap = 16
            ReDim items(0 To cap - 1)
            Do While JsonNextObjectElement(json, pos, arrayEnded)
                If itemCount >= cap Then
                    cap = cap * 2
                    ReDim Preserve items(0 To cap - 1)
                End If
                pos = pos + 1
                Do While JsonNextMember(json, pos, rKey, rVal, rKind, rValPos)
                    Select Case rKey
                        Case "is_equation": If rKind = JSON_BOOL Then items(itemCount).IsEquation = (rVal = "true")
                        Case "ok": If rKind = JSON_BOOL Then items(itemCount).Ok = (rVal = "true")
                        Case "latex": If rKind = JSON_STRING Then items(itemCount).LatexText = rVal
                        Case "error": If rKind = JSON_STRING Then items(itemCount).ErrorText = rVal
                    End Select
                Loop
                itemCount = itemCount + 1
            Loop
            If Not arrayEnded Then Exit Function
        ElseIf JsonReadValue(json, pos, valText, valKind) Then
            If key = "status" And valKind = JSON_STRING Then
                outStatus = valText
                hasStatus = True
            End If
        Else
            Exit Function
        End If
    Loop
    If hasStatus And hasItems And pos > 1 And pos <= nLen + 1 Then
        If Mid$(json, pos - 1, 1) = "}" Then ParseFlatOpcBatchResponse = True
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
