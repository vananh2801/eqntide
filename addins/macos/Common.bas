Attribute VB_Name = "EqnTideMacros"
Option Explicit

Private mEvents As EqnTideEvents
Private mBusy As Boolean
Private mSession As String
Private mPreview As String

Public Sub RibbonOnLoad(ribbon As IRibbonUI)
    ConnectEvents
End Sub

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

Public Sub InsertEquationMacro()
    RunAction "insert"
End Sub

Public Sub EditEquationMacro()
    RunAction "edit"
End Sub

Public Sub ToggleLatexMacro()
    RunAction "toggle"
End Sub

Public Sub BatchConverterMacro()
    RunAction "batch"
End Sub

Private Function Bridge(ByVal verb As String, Optional ByVal arg As String = "", _
                        Optional ByVal points As Single = 12, Optional ByVal payload As String = "") As String
    Dim requestText As String, answer As String
    If points < 1 Or points > 200 Then points = 12
    requestText = verb & vbTab & arg & vbTab & Trim$(Str$(points)) & vbTab & payload
    answer = AppleScriptTask("EqnTide.applescript", "eqnRequest", requestText)
    If Left$(answer, 6) = "error" & vbTab Then Err.Raise vbObjectError + 101, , Mid$(answer, 7)
    If Len(answer) = 0 Then Err.Raise vbObjectError + 102, , "No reply from the EqnTide helper."
    Bridge = answer
End Function

Private Sub RunAction(ByVal verb As String)
    If mBusy Then Exit Sub
    Dim message As String, ignored As String
    mBusy = True
    On Error GoTo Failed
    If verb = "batch" Then
        ignored = Bridge("batch")
    Else
        ApplyEquation verb
    End If
    GoTo Finish
Failed:
    message = Err.Description
    If Len(message) = 0 Then message = "Office could not apply the equation."
    Resume Finish
Finish:
    On Error Resume Next
    If Len(mSession) > 0 Then
        If Len(message) > 0 Then
            ignored = Bridge("cancel", mSession)
        Else
            ignored = Bridge("ack", mSession)
        End If
    End If
    mSession = ""
    If Len(mPreview) > 0 Then Kill mPreview
    mPreview = ""
    mBusy = False
    If Len(message) > 0 Then MsgBox message, vbExclamation, "EqnTide"
End Sub

Private Function EquationResult(ByVal verb As String, ByVal kind As String, _
                                ByVal points As Single, ByVal payload As String) As String
    Dim answer As String, deadline As Date
    answer = Bridge(verb, kind, points, payload)
    If Left$(answer, 8) = "session" & vbTab Then
        mSession = Mid$(answer, 9)
        deadline = DateAdd("n", 30, Now)
        Do
            DoEvents
            If Now > deadline Then Err.Raise vbObjectError + 103, , "The editor session expired."
            answer = Bridge("wait", mSession, points)
            If answer = "cancelled" Then
                mSession = ""
                Exit Function
            End If
        Loop While answer = "timeout" Or answer = "waiting"
    End If
    If Left$(answer, 8) = "picture" & vbTab Then mPreview = Split(answer, vbTab, 3)(1)
    EquationResult = answer
End Function

Private Function LatexBody(ByVal source As String) As String
    Dim value As String
    value = Trim$(source)
    If (Left$(value, 2) = "\[" And Right$(value, 2) = "\]") Or _
       (Left$(value, 2) = "\(" And Right$(value, 2) = "\)") Or _
       (Left$(value, 2) = "$$" And Right$(value, 2) = "$$") Then
        If Len(value) > 4 Then LatexBody = Mid$(value, 3, Len(value) - 4)
    ElseIf Left$(value, 1) = "$" And Right$(value, 1) = "$" And Len(value) > 2 Then
        LatexBody = Mid$(value, 2, Len(value) - 2)
    End If
    If Len(Trim$(LatexBody)) = 0 Or InStr(LatexBody, "$") > 0 Or InStr(LatexBody, vbCr) > 0 Then
        Err.Raise vbObjectError + 104, , "Select one delimited LaTeX expression."
    End If
End Function
