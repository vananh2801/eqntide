// wps-docs: commands responsibilities.

function InsertEquation() {
  wpsLog("InsertEquation clicked");
  var actionId = newActionId();
  try {
    cancelPendingSession();
    g_editRangeStart = null;
    g_editRangeEnd = null;
    g_editTargetRange = null;
    var continuation = beginContinuationSession(wps.Application.Selection.Range, false, actionId, "insert");
    var docFontSize = getDocumentFontSize();
    ensureBridgeRunning(function () {
      if (!continuationSessionIsCurrent(continuation)) return;
      ajaxPost(
        BRIDGE_URL + "/session/open",
        JSON.stringify({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "insert",
          data: "",
          format: "auto",
          target_mode: "mathtype",
          font_pt: docFontSize
        }),
        function (status, responseText) {
          if (!continuationSessionIsCurrent(continuation)) return;
          if (status !== 200) {
            g_continuationSession = null;
            console.error("Bridge error (" + status + "): " + responseText);
            reportClientError({
              action_id: actionId,
              operation: "insert",
              stage: "session_open",
              message: "HTTP " + status + ": " + responseText
            });
            return;
          }

          var res = JSON.parse(responseText);
          var sessionId = res.session_id;
          g_currentSessionId = sessionId;
          continuation.sessionId = sessionId;

          // Bring desktop window to front
          LaunchDesktopEditor(sessionId);

          // Long-poll wait for user confirmation
          WaitSession(sessionId, function (waitData) {
            HandleSessionResult(waitData, continuation);
          });
        }
      );
    });
  } catch (err) {
    var errMsg = (err && err.message) ? err.message : String(err);
    wpsLog("InsertEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "insert",
      stage: "insert_prepare",
      message: errMsg
    });
    alert("Failed to insert equation: " + errMsg);
  }
}

/**
 * Detect equation (OMML, MathType OLE, or EMF inline shape) in selection or adjacent to cursor.
 */
function findEquationTarget(selection, doc, allowAdjacent) {
  if (!selection) return null;
  var targetRange = null;

  // 1. Check selection.OMaths
  try {
    if (selection.OMaths && selection.OMaths.Count > 0) {
      targetRange = selection.OMaths.Item(1).Range;
    }
  } catch (_) {}

  // 2. Check selection.Range.OMaths
  if (!targetRange) {
    try {
      if (selection.Range && selection.Range.OMaths && selection.Range.OMaths.Count > 0) {
        targetRange = selection.Range.OMaths.Item(1).Range;
      }
    } catch (_) {}
  }

  // 3. Check selection.InlineShapes
  if (!targetRange) {
    try {
      if (selection.InlineShapes && selection.InlineShapes.Count > 0) {
        targetRange = selection.InlineShapes.Item(1).Range;
      }
    } catch (_) {}
  }

  // 4. Check selection.Range.InlineShapes
  if (!targetRange) {
    try {
      if (selection.Range && selection.Range.InlineShapes && selection.Range.InlineShapes.Count > 0) {
        targetRange = selection.Range.InlineShapes.Item(1).Range;
      }
    } catch (_) {}
  }

  // 5. Check floating ShapeRange
  if (!targetRange) {
    try {
      if (selection.ShapeRange && selection.ShapeRange.Count > 0) {
        targetRange = selection.ShapeRange.Item(1).Anchor;
      }
    } catch (_) {}
  }

  if (!targetRange && doc) {
    try {
      var fieldTargets = findMathTypeFieldTargetsInRange(selection.Range || selection, doc);
      if (fieldTargets.length === 1) targetRange = fieldTargets[0].sourceRange;
    } catch (_) {}
  }

  if (allowAdjacent === false) return targetRange;

  // 6. Check adjacent word
  if (!targetRange) {
    try {
      if (selection.Words && selection.Words.Count > 0) {
        var word = selection.Words.Item(1);
        if (word.InlineShapes && word.InlineShapes.Count > 0) {
          targetRange = word.InlineShapes.Item(1).Range;
        } else if (word.OMaths && word.OMaths.Count > 0) {
          targetRange = word.OMaths.Item(1).Range;
        }
      }
    } catch (_) {}
  }

  // 7. Check adjacent characters (left and right of cursor)
  if (!targetRange && doc) {
    try {
      var start = selection.Start;
      var end = selection.End;
      if (start > 0) {
        var prevChar = doc.Range(start - 1, start);
        if (prevChar.InlineShapes && prevChar.InlineShapes.Count > 0) {
          targetRange = prevChar.InlineShapes.Item(1).Range;
        } else if (prevChar.OMaths && prevChar.OMaths.Count > 0) {
          targetRange = prevChar.OMaths.Item(1).Range;
        } else if (prevChar.Text === "‌" && start > 1) {
          var beforeZwnj = doc.Range(start - 2, start - 1);
          if (beforeZwnj.InlineShapes && beforeZwnj.InlineShapes.Count > 0) {
            targetRange = beforeZwnj.InlineShapes.Item(1).Range;
          } else if (beforeZwnj.OMaths && beforeZwnj.OMaths.Count > 0) {
            targetRange = beforeZwnj.OMaths.Item(1).Range;
          }
        }
      }
      if (!targetRange && end < (doc.Content ? doc.Content.End : 999999)) {
        var nextChar = doc.Range(end, end + 1);
        if (nextChar.InlineShapes && nextChar.InlineShapes.Count > 0) {
          targetRange = nextChar.InlineShapes.Item(1).Range;
        } else if (nextChar.OMaths && nextChar.OMaths.Count > 0) {
          targetRange = nextChar.OMaths.Item(1).Range;
        }
      }
    } catch (_) {}
  }

  return targetRange;
}

/**
 * 2. Edit Equation:
 * Extracts selected equation from WPS Selection and opens it in editor.
 * If no equation is selected, alerts the user directly without redirecting or freezing WPS.
 */
function EditEquation() {
  var actionId = newActionId();
  try {
    wpsLog("EditEquation clicked");
    var app = wps.Application;
    var selection = app ? app.Selection : null;
    if (!selection) {
      wpsLog("EditEquation: selection is null");
      alert("No equation selected!");
      return;
    }

    var selData = "";
    var doc = app.ActiveDocument;
    var targetRange = findEquationTarget(selection, doc);
    var isEquationFound = (targetRange !== null);

    // Focus selection on the target equation range if found
    if (targetRange && typeof targetRange.Select === "function") {
      try {
        targetRange.Select();
      } catch (_) {}
    }

    // Extract WordOpenXML representation
    if (targetRange) {
      try {
        if (targetRange.WordOpenXML) {
          var xml1 = targetRange.WordOpenXML;
          if (hasEquationInXml(xml1) || isEquationFound) {
            selData = xml1;
          }
        }
      } catch (_) {}
    }

    if (!selData) {
      try {
        if (selection.WordOpenXML) {
          var xml2 = selection.WordOpenXML;
          if (hasEquationInXml(xml2) || isEquationFound) {
            selData = xml2;
          }
        }
      } catch (_) {}
    }

    if (!selData) {
      try {
        if (selection.Range && selection.Range.WordOpenXML) {
          var xml3 = selection.Range.WordOpenXML;
          if (hasEquationInXml(xml3) || isEquationFound) {
            selData = xml3;
          }
        }
      } catch (_) {}
    }

    function openEditSession(equationData) {
      try {
        g_editTargetRange = targetRange;
        if (targetRange && typeof targetRange.Start === "number" && typeof targetRange.End === "number") {
          var tStart = targetRange.Start;
          var tEnd = trimTrailingBreaks(app.ActiveDocument, tStart, targetRange.End);
          // Check if immediate next character is U+200C (reset anchor), include in deletion (loop for all adjacent)
          try {
            var activeDoc = app.ActiveDocument;
            var docEnd = getDocEnd(activeDoc);
            while (activeDoc && tEnd < docEnd) {
              var nextChar = activeDoc.Range(tEnd, tEnd + 1);
              if (nextChar && nextChar.Text === "‌") {
                tEnd = tEnd + 1;
                wpsLog("EditEquation: included adjacent U+200C in editRange");
              } else {
                break;
              }
            }
          } catch (_) {}
          g_editRangeStart = tStart;
          g_editRangeEnd = tEnd;
          wpsLog("EditEquation: pinned editRange [" + g_editRangeStart + ".." + g_editRangeEnd + "]");
        } else {
          g_editRangeStart = null;
          g_editRangeEnd = null;
        }
        var docFontSize = getDocumentFontSize(targetRange);
        wpsLog("EditEquation: Found equation, payload len=" + equationData.length + ", font_pt=" + docFontSize + ", sending /session/open...");
        cancelPendingSession();
        var continuation = beginContinuationSession(targetRange, true, actionId, "edit");

        ensureBridgeRunning(function () {
          if (!continuationSessionIsCurrent(continuation)) return;
          ajaxPost(
            BRIDGE_URL + "/session/open",
            JSON.stringify({
              action_id: actionId,
              source_app: SOURCE_APP,
              operation: "edit",
              data: equationData,
              format: "auto",
              target_mode: "mathtype",
              font_pt: docFontSize
            }),
            function (status, responseText) {
              if (!continuationSessionIsCurrent(continuation)) return;
              wpsLog("EditEquation: /session/open response (" + status + "): " + responseText);
              if (status !== 200) {
                console.error("Bridge error (" + status + "): " + responseText);
                g_continuationSession = null;
                reportClientError({
                  action_id: actionId,
                  operation: "edit",
                  stage: "session_open",
                  message: "HTTP " + status + ": " + responseText,
                  context_preview: equationData
                });
                alert("Failed to connect to EqnTide (" + status + ")");
                return;
              }

              var res = JSON.parse(responseText);
              var sessionId = res.session_id;
              g_currentSessionId = sessionId;
              continuation.sessionId = sessionId;

              LaunchDesktopEditor(sessionId);

              WaitSession(sessionId, function (waitData) {
                HandleSessionResult(waitData, continuation);
              });
            }
          );
        });
      } catch (openErr) {
        var openMsg = (openErr && openErr.message) ? openErr.message : String(openErr);
        wpsLog("EditEquation error: " + openMsg);
        reportClientError({
          action_id: actionId,
          operation: "edit",
          stage: "edit_prepare",
          message: openMsg
        });
        alert("Failed to edit equation: " + openMsg);
      }
    }

    if (selData && selData.trim().length > 0) {
      openEditSession(selData);
      return;
    }

    // Fallback: check raw text via bridge /analyze/latex if it looks like LaTeX
    var rawText = "";
    try { rawText = (selection.Text || "").trim(); } catch (_) {}
    if (!rawText) {
      wpsLog("EditEquation: No equation found in selection or adjacent text");
      alert("No equation selected!");
      return;
    }

    ensureBridgeRunning(function () {
      analyzeLatexRemote(rawText, { mode: "bare_check" }, function (err, analysis) {
        if (err) {
          reportClientError({
            action_id: actionId,
            operation: "edit",
            stage: "analyze_latex",
            message: err,
            context_preview: rawText
          });
          alert("Failed to check selected text: " + err);
          return;
        }
        if (!analysis.is_bare_latex) {
          wpsLog("EditEquation: No equation found in selection or adjacent text");
          alert("No equation selected!");
          return;
        }
        openEditSession(rawText);
      });
    });
  } catch (err) {
    console.error("Error reading equation from selection:", err);
    reportClientError({
      action_id: actionId,
      operation: "edit",
      stage: "edit_prepare",
      message: (err && err.message) ? err.message : String(err)
    });
    alert("No equation selected!");
  }
}


EqnTideModules.register("commands", "document");
