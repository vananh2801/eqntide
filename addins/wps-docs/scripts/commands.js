// wps-docs: commands responsibilities.

function isEquationFlatOpcXml(xml) {
  if (!xml || typeof xml !== "string") return false;
  if (typeof hasBatchEquationInXml === "function" && hasBatchEquationInXml(xml)) return true;
  return /<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|\/|>)/i.test(xml) ||
    /Equation\.|MathType|EqnTide equation/i.test(xml);
}

function isWriterEquationRange(range, doc) {
  if (!range) return false;
  try {
    if (range.OMaths && range.OMaths.Count > 0) return true;
  } catch (_) {}
  try {
    if (range.InlineShapes && range.InlineShapes.Count > 0) {
      var shape = range.InlineShapes.Item(1);
      var cls = typeof quickClassifyShape === "function" ? quickClassifyShape(shape) : 0;
      if (cls === 1) return true;
      if (cls < 0) return false;
      var shapeXml = "";
      try { shapeXml = range.WordOpenXML || ""; } catch (_) {}
      return isEquationFlatOpcXml(shapeXml);
    }
  } catch (_) {}
  try {
    if (doc && typeof findMathTypeFieldTargetsInRange === "function") {
      if (findMathTypeFieldTargetsInRange(range, doc).length > 0) return true;
    }
  } catch (_) {}
  try {
    if (range.WordOpenXML && isEquationFlatOpcXml(range.WordOpenXML)) return true;
  } catch (_) {}
  return false;
}

function resolveWriterEditTarget(selection, doc) {
  if (!selection) return { target: null, multiple: false };
  doc = documentForSourceStory(doc, selection.Range || selection);
  var selStart = typeof selection.Start === "number"
    ? selection.Start
    : (selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : null);
  var selEnd = typeof selection.End === "number"
    ? selection.End
    : (selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : null);
  var isRange = (selStart !== null && selEnd !== null && selStart !== selEnd);

  if (isRange) {
    if (typeof findAllEquationTargetsInRange === "function") {
      var targets = [];
      try { targets = findAllEquationTargetsInRange(selection.Range || selection, doc) || []; } catch (_) {}
      if (targets.length > 1) return { target: null, multiple: true };
      if (targets.length === 1) return { target: targets[0].sourceRange, multiple: false };
    }
    try {
      var omCount = (selection.OMaths && selection.OMaths.Count) ? Number(selection.OMaths.Count) : 0;
      if (!omCount && selection.Range && selection.Range.OMaths) omCount = Number(selection.Range.OMaths.Count);
      if (omCount > 1) return { target: null, multiple: true };
    } catch (_) {}
    var singleTarget = findEquationTarget(selection, doc, false);
    if (singleTarget && isWriterEquationRange(singleTarget, doc)) {
      return { target: singleTarget, multiple: false };
    }
    return { target: null, multiple: false };
  }

  var directTarget = findEquationTarget(selection, doc, false);
  if (directTarget && isWriterEquationRange(directTarget, doc)) {
    return { target: directTarget, multiple: false };
  }
  return { target: null, multiple: false };
}

function captureWriterActionTarget(action, operation, selection) {
  selection = selection || wps.Application.Selection;
  if (operation === "toggle_tikz") {
    captureWriterTikzToggle(action, selection);
    return;
  }
  if (operation === "edit" && captureWriterTikzEdit(action, selection)) return;
  action.clickRange = duplicateSourceRange(selection.Range || selection);
  // A floating selection exposes anchor characters, not replacement text.
  if (operation === "insert" && action.kind === "tikz" && selection.Type === 8) {
    action.clickRange = rangeInSourceStory(action.document, action.clickRange, action.clickRange.Start, action.clickRange.Start);
  }
  if (typeof action.clickRange.Text !== "string") {
    var clickDoc = documentForSourceStory(action.document, action.clickRange);
    action.clickRange = clickDoc.Range(action.clickRange.Start, action.clickRange.End);
  }
  if (operation === "toggle_tex" && selection.Start === selection.End) {
    action.clickEquationTarget = findEquationTarget(selection, action.document, false);
    if (action.clickEquationTarget) action.clickEquationSource = captureWriterSource(action.clickEquationTarget, action.document);
  }
  action.clickTarget = null;
  action.clickMultipleEquations = false;
  var target = action.clickRange;
  if (operation === "edit") {
    var resolved = resolveWriterEditTarget(selection, action.document);
    action.clickMultipleEquations = Boolean(resolved.multiple);
    target = resolved.target;
  }
  if (operation === "edit") {
    action.clickFont = continuationFontForRange(target || action.clickRange, true);
  } else {
    action.clickFont = captureContinuationFont(selection.Font || action.clickRange.Font);
  }
  if (target) {
    target = duplicateSourceRange(target);
    if (operation === "edit") {
      var doc = documentForSourceStory(action.document, target);
      var end = trimTrailingBreaks(doc, target.Start, target.End);
      while (end < getDocEnd(doc) && doc.Range(end, end + 1).Text === "\u200c") end++;
      target = doc.Range(target.Start, end);
    }
    action.clickTarget = target;
    action.sourceSnapshot = captureWriterSource(target, action.document);
  } else if (operation === "edit") {
    action.sourceSnapshot = captureWriterSource(action.clickRange, action.document);
  }
}


function InsertEquation(captured) {
  wpsLog("InsertEquation clicked");
  var actionId = captured ? captured.actionId : newActionId();
  var continuation = captured || null;
  try {
    if (!captured && officeActionIsBusy()) { notifyEqnTide({ code: "action_busy", level: "info", message: "An equation conversion is already running. Wait for it to finish." }); return; }
    continuation = beginContinuationSession((captured && captured.clickRange) || wps.Application.Selection.Range, false, actionId, "insert", captured);
    if (!continuation) return;
    var docFontSize = isValidFontSizePt(continuation.font.Size) ? continuation.font.Size : getDocumentFontSize(continuation.range);
    ensureBridgeRunning(function () {
      if (!continuationSessionIsCurrent(continuation)) return;
      requestEditingSession({ data: "", format: "auto", font_pt: docFontSize }, continuation,
        function (waitData) { HandleSessionResult(waitData, continuation); });
    }, continuation);
  } catch (err) {
    finishOfficeAction(continuation, "failed", true);
    var errMsg = (err && err.message) ? err.message : String(err);
    wpsLog("InsertEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "insert",
      stage: "insert_prepare",
      message: errMsg
    });
    notifyEqnTide({ code: "insert_failed", level: "error", message: "Failed to insert equation.", detail: errMsg });
  }
}

/**
 * Detect equation (OMML, MathType OLE, or EMF inline shape) in selection or adjacent to cursor.
 */
function findEquationTarget(selection, doc, allowAdjacent) {
  if (!selection) return null;
  doc = documentForSourceStory(doc, selection.Range || selection);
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

  if (allowAdjacent === false) return targetRange && !writerTikzPictures(targetRange, doc).length ? targetRange : null;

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
        } else if (prevChar.Text === "\u200c" && start > 1) {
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

  return targetRange && !writerTikzPictures(targetRange, doc).length ? targetRange : null;
}

/**
 * 2. Edit Equation:
 * Extracts a single selected OMML or MathType equation from WPS Selection and opens it in editor.
 * Warns on multi-equation selection and declines raw text/non-equation targets.
 */
function EditEquation(captured) {
  var actionId = captured ? captured.actionId : newActionId();
  var action = captured || null;
  try {
    wpsLog("EditEquation clicked");
    var app = wps.Application;
    if (!captured && selectedWriterTikzPicture(app && app.Selection)) {
      action = beginOfficeAction("edit");
      if (!action) return;
      captureWriterActionTarget(action, "edit");
    }
    if (action && action.tikzSource) {
      if (actionIsCurrent(action)) editWriterTikz(action);
      return;
    }
    var selection = captured && captured.clickRange ? captured.clickRange : (app ? app.Selection : null);
    if (!selection) {
      wpsLog("EditEquation: selection is null");
      finishOfficeAction(action, "failed", false);
      notifyEqnTide({ code: "edit_select_single_equation", level: "info", message: "Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX." });
      return;
    }

    if (!captured && officeActionIsBusy()) { notifyEqnTide({ code: "action_busy", level: "info", message: "An equation conversion is already running. Wait for it to finish." }); return; }
    action = beginContinuationSession((captured && captured.clickRange) || selection.Range || selection, true, actionId, "edit", captured);
    if (!action) return;

    var selData = "";
    var doc = action.document || app.ActiveDocument;
    var resolved = captured
      ? { target: captured.clickTarget || null, multiple: Boolean(captured.clickMultipleEquations) }
      : resolveWriterEditTarget(selection, doc);
    if (resolved.multiple) {
      wpsLog("EditEquation: multiple equations selected");
      finishOfficeAction(action, "failed", false);
      notifyEqnTide({ code: "edit_multiple_selected", level: "info", message: "Multiple equations are selected. Select a single MathType or Office equation to edit." });
      return;
    }
    var targetRange = resolved.target;
    if (!targetRange) {
      wpsLog("EditEquation: no OMML or MathType equation selected");
      finishOfficeAction(action, "failed", false);
      notifyEqnTide({ code: "edit_select_single_equation", level: "info", message: "Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX." });
      return;
    }

    // Extract WordOpenXML representation
    try {
      if (targetRange.WordOpenXML && isEquationFlatOpcXml(targetRange.WordOpenXML)) {
        selData = targetRange.WordOpenXML;
      }
    } catch (_) {}

    if (!selData) {
      try {
        if (selection.WordOpenXML && isEquationFlatOpcXml(selection.WordOpenXML)) {
          selData = selection.WordOpenXML;
        }
      } catch (_) {}
    }

    if (!selData) {
      try {
        if (selection.Range && selection.Range.WordOpenXML && isEquationFlatOpcXml(selection.Range.WordOpenXML)) {
          selData = selection.Range.WordOpenXML;
        }
      } catch (_) {}
    }

    if (!selData || selData.trim().length === 0) {
      wpsLog("EditEquation: target range did not yield equation XML");
      finishOfficeAction(action, "failed", false);
      notifyEqnTide({ code: "edit_select_single_equation", level: "info", message: "Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX." });
      return;
    }

    try {
      if (typeof targetRange.Start === "number" && typeof targetRange.End === "number") {
        var tStart = targetRange.Start;
        var editDoc = documentForSourceStory(doc, targetRange);
        var tEnd = trimTrailingBreaks(editDoc, tStart, targetRange.End);
        // Check if immediate next character is U+200C (reset anchor), include in deletion (loop for all adjacent)
        try {
          var docEnd = getDocEnd(editDoc);
          while (editDoc && tEnd < docEnd) {
            var nextChar = editDoc.Range(tEnd, tEnd + 1);
            if (nextChar && nextChar.Text === "\u200c") {
              tEnd = tEnd + 1;
              wpsLog("EditEquation: included adjacent U+200C in editRange");
            } else {
              break;
            }
          }
        } catch (_) {}
        targetRange = editDoc.Range(tStart, tEnd);
      }
      var docFontSize = getDocumentFontSize(targetRange || action.range);
      wpsLog("EditEquation: Found equation, payload len=" + selData.length + ", font_pt=" + docFontSize + ", sending /session/open...");
      var continuation = beginContinuationSession(targetRange || action.range, true, actionId, "edit", action);
      if (!continuation) return;
      if (!captured || (!captured.clickTarget && targetRange)) {
        continuation.sourceSnapshot = captureWriterSource(continuation.range, continuation.document);
      } else if (!continuation.sourceSnapshot) {
        continuation.sourceSnapshot = captureWriterSource(continuation.range, continuation.document);
      }
      validateWriterSource(continuation.sourceSnapshot, continuation.document);

      ensureBridgeRunning(function () {
        if (!continuationSessionIsCurrent(continuation)) return;
        requestEditingSession({ data: selData, format: "auto", font_pt: docFontSize }, continuation,
          function (waitData) { HandleSessionResult(waitData, continuation); });
      }, continuation);
    } catch (openErr) {
      finishOfficeAction(action, "failed", true);
      var openMsg = (openErr && openErr.message) ? openErr.message : String(openErr);
      wpsLog("EditEquation error: " + openMsg);
      reportClientError({
        action_id: actionId,
        operation: "edit",
        stage: "edit_prepare",
        message: openMsg
      });
      notifyEqnTide({ code: "edit_failed", level: "error", message: "Failed to edit equation.", detail: openMsg });
    }
  } catch (err) {
    if (action && action.kind === "tikz") {
      failOfficeAction(action, err.message || String(err));
      return;
    }
    finishOfficeAction(action, "failed", true);
    console.error("Error reading equation from selection:", err);
    reportClientError({
      action_id: actionId,
      operation: "edit",
      stage: "edit_prepare",
      message: (err && err.message) ? err.message : String(err)
    });
    notifyEqnTide({ code: "edit_select_single_equation", level: "info", message: "Select a single MathType or Office equation to edit. To convert LaTeX text, use Toggle LaTeX." });
  }
}


EqnTideModules.register("commands", "mutation");
