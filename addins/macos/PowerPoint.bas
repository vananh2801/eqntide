
Public Sub RibbonOnLoad(ribbon As IRibbonUI)
End Sub

Public Sub HandleWindowBeforeDoubleClick(ByVal Sel As Object, ByRef Cancel As Boolean)
    ' PowerPoint for Mac uses the explicit Edit command.
End Sub

Private Sub RequireStandalone(ByVal shape As Object)
    Dim effect As Object, index As Long
    If shape.Type <> 13 And shape.Type <> 17 Then GoTo UnsafeShape
    If shape.Rotation <> 0 Or shape.AnimationSettings.Animate = -1 Then GoTo UnsafeShape
    If shape.ActionSettings(1).Action <> 0 Or shape.ActionSettings(2).Action <> 0 Then GoTo UnsafeShape
    If shape.Parent.TimeLine.InteractiveSequences.Count > 0 Then GoTo UnsafeShape
    For Each effect In shape.Parent.TimeLine.MainSequence
        If effect.Shape.Id = shape.Id Then GoTo UnsafeShape
    Next effect
    For index = 1 To shape.Tags.Count
        If Left$(UCase$(shape.Tags.Name(index)), 8) <> "EQNTIDE_" Then GoTo UnsafeShape
    Next index
    Exit Sub
UnsafeShape:
    Err.Raise vbObjectError + 120, , "Select a standalone equation without animation, rotation, links or custom actions."
End Sub

Private Sub ApplyEquation(ByVal verb As String)
    Dim deck As Object, slide As Object, sel As Object, source As Object, staged As Object
    Dim payload As String, original As String, kind As String, answer As String, fields As Variant
    Dim points As Single, posLeft As Single, posTop As Single, message As String
    Dim sourceId As Long, zOrder As Long, oldWidth As Single, oldHeight As Single
    Set deck = ActivePresentation
    Set slide = ActiveWindow.View.Slide
    Set sel = ActiveWindow.Selection
    points = 18
    If deck.ReadOnly Then GoTo Unsupported
    If verb = "insert" Then
        kind = "mathml"
    Else
        If sel.Type <> 2 Then GoTo Unsupported
        If sel.HasChildShapeRange Or sel.ShapeRange.Count <> 1 Then GoTo Unsupported
        Set source = sel.ShapeRange(1)
        RequireStandalone source
        sourceId = source.Id
        zOrder = source.ZOrderPosition
        oldWidth = source.Width
        oldHeight = source.Height
        posLeft = source.Left
        posTop = source.Top
        If source.Type = 13 And Left$(source.AlternativeText, 8) = "EqnTide:" Then
            kind = "metadata"
            original = source.AlternativeText
            payload = original
        ElseIf source.Type = 17 And verb = "toggle" Then
            kind = "delimited"
            original = source.TextFrame.TextRange.Text
            If InStr(original, vbCr) > 0 Or InStr(original, vbLf) > 0 Or InStr(original, Chr$(11)) > 0 Then
                If source.TextFrame.TextRange.ParagraphFormat.Bullet.Visible <> 0 Then GoTo Unsupported
            End If
            points = source.TextFrame.TextRange.Font.Size
            payload = original
        Else
            GoTo Unsupported
        End If
    End If
    answer = EquationResult(verb, kind, points, payload)
    If Len(answer) = 0 Then Exit Sub
    If Not (ActivePresentation Is deck) Then GoTo Changed
    If ActiveWindow.View.Slide.SlideID <> slide.SlideID Or deck.ReadOnly Then GoTo Changed
    If Not source Is Nothing Then
        RequireStandalone source
        If source.Id <> sourceId Or source.ZOrderPosition <> zOrder Then GoTo Changed
        If source.Left <> posLeft Or source.Top <> posTop Or source.Width <> oldWidth Or source.Height <> oldHeight Then GoTo Changed
        If kind = "metadata" Then
            If source.AlternativeText <> original Then GoTo Changed
        Else
            If source.TextFrame.TextRange.Text <> original Then GoTo Changed
        End If
    End If
    On Error GoTo Failed
    If Left$(answer, 5) = "text" & vbTab Then
        Set staged = slide.Shapes.AddTextbox(1, posLeft, posTop, oldWidth, oldHeight)
        staged.TextFrame.TextRange.Text = Mid$(answer, 6)
        If staged.TextFrame.TextRange.Text <> Mid$(answer, 6) Then GoTo BadResult
    ElseIf Left$(answer, 8) = "picture" & vbTab Then
        fields = Split(answer, vbTab, 5)
        Set staged = slide.Shapes.AddPicture(fields(1), 0, -1, posLeft, posTop, Val(fields(2)), Val(fields(3)))
        staged.AlternativeText = fields(4)
        If staged.AlternativeText <> fields(4) Then GoTo BadResult
        If source Is Nothing Then
            staged.Left = (deck.PageSetup.SlideWidth - staged.Width) / 2
            staged.Top = (deck.PageSetup.SlideHeight - staged.Height) / 2
        End If
    Else
        GoTo BadResult
    End If
    If Not source Is Nothing Then
        Dim moves As Long
        For moves = 1 To staged.ZOrderPosition - zOrder - 1
            staged.ZOrder 3
        Next moves
        If staged.ZOrderPosition <> zOrder + 1 Then GoTo BadResult
        source.Delete
    End If
    On Error Resume Next
    staged.Select
    Exit Sub
BadResult:
    Err.Raise vbObjectError + 121, , "Could not stage an editable equation."
Failed:
    message = Err.Description
    On Error Resume Next
    If Not staged Is Nothing Then staged.Delete
    On Error GoTo 0
    Err.Raise vbObjectError + 122, , message
Changed:
    Err.Raise vbObjectError + 123, , "The slide or source changed. No replacement was made."
Unsupported:
    Err.Raise vbObjectError + 124, , "Select one EqnTide picture or an entire text box containing one LaTeX expression."
End Sub
