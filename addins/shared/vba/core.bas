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
