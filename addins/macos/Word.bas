
Public Sub AutoExec()
    ConnectEvents
End Sub

Private Sub ConnectEvents()
    If mEvents Is Nothing Then Set mEvents = New EqnTideEvents
    Set mEvents.App = Application
End Sub

Public Sub HandleWindowBeforeDoubleClick(ByVal Sel As Object, ByRef Cancel As Boolean)
    If mBusy Or Cancel Then Exit Sub
    If Sel.OMaths.Count = 1 Then
        Application.OnTime When:=Now, Name:="EqnTideMacros.EditEquationMacro"
        Cancel = True
    End If
End Sub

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
    ElseIf target.InlineShapes.Count = 1 And target.OMaths.Count = 0 Then
        Set target = target.InlineShapes(1).Range.Duplicate
        kind = "flat_opc"
        If InStr(1, target.WordOpenXML, "Equation.DSMT", vbTextCompare) = 0 And _
           InStr(1, target.WordOpenXML, "Equation.3", vbTextCompare) = 0 Then GoTo Unsupported
    ElseIf verb = "toggle" And target.OMaths.Count = 0 And target.InlineShapes.Count = 0 Then
        kind = "latex"
        payload = LatexBody(target.Text)
    Else
        GoTo Unsupported
    End If
    first = target.Start
    last = target.End
    original = target.Text
    If kind = "flat_opc" Then payload = target.WordOpenXML
    points = target.Font.Size
    answer = EquationResult(verb, kind, points, payload)
    If Len(answer) = 0 Then Exit Sub
    If Not (ActiveDocument Is doc) Then GoTo Changed
    If target.Start <> first Or target.End <> last Or target.Text <> original Then GoTo Changed
    If kind = "flat_opc" Then
        If target.WordOpenXML <> payload Then GoTo Changed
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
