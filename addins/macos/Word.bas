
Public Sub AutoExec()
    ConnectEvents
End Sub

Public Sub RibbonOnLoad(ribbon As IRibbonUI)
    ConnectEvents
End Sub

Private Sub ConnectEvents()
    Static events As EqnTideEvents
    If events Is Nothing Then Set events = New EqnTideEvents
    Set events.App = Application
End Sub

Public Sub HandleWindowBeforeDoubleClick(ByVal Sel As Object, ByRef Cancel As Boolean)
    If Cancel Or mBusy Then Exit Sub
    If Not mPendingRange Is Nothing Then Exit Sub
    On Error GoTo Failed
    Dim doc As Object, target As Object, picture As Object, xml As String
    Set target = Sel.Range
    If target.StoryType <> wdMainTextStory Or target.OMaths.Count <> 0 Then Exit Sub
    If target.InlineShapes.Count <> 1 Then Exit Sub
    Set doc = target.Document
    If doc.ReadOnly Or doc.ProtectionType <> wdNoProtection Or doc.TrackRevisions Then Exit Sub
    Set picture = target.InlineShapes(1)
    If target.Start <> picture.Range.Start Or target.End <> picture.Range.End Then Exit Sub
    If Not EquationShapeXml(picture, xml) Then Exit Sub

    Set mPendingRange = target.Duplicate
    mPendingXml = xml
    Application.OnTime When:=Now, Name:="EqnTideMacros.EditClickedEquation"
    Cancel = True
    Exit Sub
Failed:
    Set mPendingRange = Nothing
    mPendingXml = ""
End Sub

Public Sub EditClickedEquation()
    Dim clicked As Object, xml As String, current As Object
    Set clicked = mPendingRange
    Set mPendingRange = Nothing
    xml = mPendingXml
    mPendingXml = ""
    If clicked Is Nothing Or mBusy Then Exit Sub
    On Error GoTo Changed
    Set current = Selection.Range
    If Not (ActiveDocument Is clicked.Document) Then Exit Sub
    If current.StoryType <> wdMainTextStory Then Exit Sub
    If current.Start <> clicked.Start Or current.End <> clicked.End Then Exit Sub
    If current.InlineShapes.Count <> 1 Or current.OMaths.Count <> 0 Then Exit Sub
    If Not SameWordSource(xml, current.WordOpenXML) Then Exit Sub
    EditEquationMacro
Changed:
End Sub

Private Function SameWordSource(ByRef original As String, ByVal actual As String) As Boolean
    If original = actual Then
        SameWordSource = True
        Exit Function
    End If
    ' Word can renumber relationships or rewrite revision attributes between reads.
    Dim expected As String
    expected = Bridge("signature", "", 12, original)
    If Len(expected) = 64 Then SameWordSource = (expected = Bridge("signature", "", 12, actual))
End Function

Private Function EquationShapeXml(ByVal picture As Object, ByRef xml As String) As Boolean
    Select Case picture.Type
        Case wdInlineShapeEmbeddedOLEObject
            xml = picture.Range.WordOpenXML
            EquationShapeXml = InStr(1, xml, "ProgID=""Equation.DSMT", vbTextCompare) > 0 Or _
                               InStr(1, xml, "ProgID=""Equation.3""", vbTextCompare) > 0
        Case wdInlineShapePicture
            xml = picture.Range.WordOpenXML
            EquationShapeXml = HasEquationEmf(xml)
    End Select
End Function

Private Function HasEquationEmf(ByRef xml As String) As Boolean
    Dim pos As Long, partEnd As Long, first As Long, last As Long, encoded As String
    pos = InStr(1, xml, ".emf""", vbTextCompare)
    Do While pos > 0
        partEnd = InStr(pos, xml, "</pkg:part>")
        If partEnd = 0 Then Exit Function
        first = InStr(pos, xml, "<pkg:binaryData>")
        If first > pos And first < partEnd Then
            first = first + Len("<pkg:binaryData>")
            last = InStr(first, xml, "</pkg:binaryData>")
            If last < first Or last > partEnd Then Exit Function
            encoded = Mid$(xml, first, last - first)
            encoded = Replace(Replace(encoded, vbCr, ""), vbLf, "")
            encoded = Replace(Replace(encoded, " ", ""), vbTab, "")
            ' Complete Base64 sextets of AppsMFCC at each possible byte alignment.
            If InStr(encoded, "QXBwc01GQ0") > 0 Or InStr(encoded, "FwcHNNRkND") > 0 Or _
               InStr(encoded, "BcHBzTUZDQ") > 0 Then
                HasEquationEmf = True
                Exit Function
            End If
        End If
        pos = InStr(partEnd, xml, ".emf""", vbTextCompare)
    Loop
End Function

Private Sub ApplyEquation(ByVal verb As String)
    Dim doc As Object, target As Object, scratch As Object, prepared As Object
    Dim payload As String, kind As String, answer As String, original As String
    Dim first As Long, last As Long, points As Single, message As String
    Set doc = ActiveDocument
    Set target = Selection.Range.Duplicate
    If doc.ReadOnly Or doc.ProtectionType <> -1 Or doc.TrackRevisions Then GoTo Unsupported
    If target.StoryType <> 1 Then GoTo Unsupported
    If verb = "insert" Then
        If target.Start <> target.End Or target.OMaths.Count > 0 Then GoTo Unsupported
        kind = "mathml"
    ElseIf target.OMaths.Count = 1 And target.InlineShapes.Count = 0 Then
        Set target = target.OMaths(1).Range.Duplicate
        kind = "flat_opc"
        payload = target.WordOpenXML
    ElseIf target.InlineShapes.Count = 1 And target.OMaths.Count = 0 Then
        If Not EquationShapeXml(target.InlineShapes(1), payload) Then GoTo Unsupported
        Set target = target.InlineShapes(1).Range.Duplicate
        kind = "flat_opc_mathtype"
    ElseIf verb = "toggle" And target.OMaths.Count = 0 And target.InlineShapes.Count = 0 Then
        kind = "delimited"
        payload = target.Text
    Else
        GoTo Unsupported
    End If
    first = target.Start
    last = target.End
    original = target.Text
    points = target.Font.Size
    answer = EquationResult(verb, kind, points, payload)
    If Len(answer) = 0 Then Exit Sub
    If Not (ActiveDocument Is doc) Then GoTo Changed
    If target.Start <> first Or target.End <> last Or target.Text <> original Then GoTo Changed
    If kind = "flat_opc" Or kind = "flat_opc_mathtype" Then
        If Not SameWordSource(payload, target.WordOpenXML) Then GoTo Changed
    End If
    If doc.ReadOnly Or doc.ProtectionType <> -1 Or doc.TrackRevisions Then GoTo Changed
    Dim backup As Object, saved As Object, changing As Boolean, suffixLength As Long
    On Error GoTo Failed
    If Left$(answer, 5) = "text" & vbTab Then
        If Len(answer) <= 5 Then GoTo Changed
    ElseIf Left$(answer, 4) = "xml" & vbTab Then
        ' Validate in a disposable document before replacing the captured range.
        Set scratch = Documents.Add(Visible:=False)
        Set prepared = scratch.Range(0, 0)
        prepared.InsertXML Mid$(answer, 5)
        If scratch.OMaths.Count + scratch.InlineShapes.Count <> 1 Then Err.Raise vbObjectError + 110, , "Invalid Word equation."
        If scratch.OMaths.Count = 1 Then
            Set prepared = scratch.OMaths(1).Range
        Else
            Set prepared = scratch.InlineShapes(1).Range
        End If
    Else
        Err.Raise vbObjectError + 111, , "Unexpected Word result."
    End If
    If last > first Then
        Set backup = Documents.Add(Visible:=False)
        Set saved = backup.Range(0, 0)
        saved.FormattedText = target.FormattedText
        Set saved = backup.Range(0, backup.Content.End - 1)
        If saved.Text <> original Then Err.Raise vbObjectError + 115, , "Could not back up the original selection."
    End If
    suffixLength = doc.Content.End - last
    changing = True
    If target.OMaths.Count = 1 Then
        target.OMaths(1).Remove
        Set target = doc.Range(first, doc.Content.End - suffixLength)
    End If
    If prepared Is Nothing Then
        target.Text = Mid$(answer, 6)
    Else
        target.FormattedText = prepared.FormattedText
    End If
    Set target = doc.Range(first, doc.Content.End - suffixLength)
    If prepared Is Nothing Then
        If target.Text <> Mid$(answer, 6) Then Err.Raise vbObjectError + 116, , "Incomplete text replacement."
    Else
        If target.OMaths.Count + target.InlineShapes.Count <> 1 Then Err.Raise vbObjectError + 117, , "Equation was not inserted."
    End If
    changing = False
    On Error Resume Next
    If Not backup Is Nothing Then backup.Close 0
    If Not scratch Is Nothing Then scratch.Close 0
    target.Collapse 0
    target.Select
    Exit Sub
Unsupported:
    Err.Raise vbObjectError + 112, , "Place the cursor in editable text or select one equation in the main document. Disable Track Changes first."
Changed:
    Err.Raise vbObjectError + 113, , "The source document or equation changed. No replacement was made."
Failed:
    message = Err.Description
    On Error Resume Next
    If changing Then
        Err.Clear
        Set target = Nothing
        Set target = doc.Range(first, doc.Content.End - suffixLength)
        If Not saved Is Nothing Then
            target.FormattedText = saved.FormattedText
        ElseIf target.End > first Then
            target.Delete
        End If
        If Err.Number <> 0 Or doc.Range(first, last).Text <> original Then
            message = message & " Recovery failed. Check the source before continuing."
            If Not backup Is Nothing Then backup.Windows(1).Visible = True
            Set backup = Nothing
        End If
    End If
    If Not backup Is Nothing Then backup.Close 0
    If Not scratch Is Nothing Then scratch.Close 0
    On Error GoTo 0
    Err.Raise vbObjectError + 114, , message
End Sub
