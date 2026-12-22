// wps-docs: session responsibilities.

function beginContinuationSession(range, editing, actionId, operation, captured) {
  var context = beginOfficeAction(operation || "insert", captured);
  if (!context) return null;
  var font = continuationFontForRange(range, editing);
  try {
    var selection = wps.Application.Selection;
    if (!editing && selection.Start === selection.End && selection.Font) font = captureContinuationFont(selection.Font);
  } catch (_) {}
  if (captured && captured.clickFont && Object.keys(captured.clickFont).length > 0) font = captured.clickFont;
  context.range = duplicateSourceRange(range);
  if (!context.sourceSnapshot) context.sourceSnapshot = captureWriterSource(context.range, context.document);
  context.font = font;
  context.committedEnd = range && range.End;
  if (actionId) context.actionId = actionId;
  return context;
}

function continuationSessionIsCurrent(context) {
  return actionIsCurrent(context);
}

function restoreActionContinuation(context) {
  if (!actionIsCurrent(context)) return;
  try {
    var selection = wps.Application.Selection;
    if (selection.Start !== selection.End || selection.Start !== context.committedEnd) return;
    var current = selection.Range || context.document.Range(selection.Start, selection.End);
    if (!sameSourceStory(current, context.range)) return;
    restoreContinuationFont(context.font);
  } catch (_) {}
}

function HandleSessionResult(waitData, continuation) {
  if (continuation && (!continuationSessionIsCurrent(continuation) || continuation.phase === "applying")) return;
  if (continuation && (!waitData || waitData.status !== "ready")) {
    finishOfficeAction(continuation, waitData && waitData.status === "cancelled" ? "cancelled" : "failed", false);
    return;
  }
  try {
    if (continuation) continuation.phase = "applying";
    var inserted = applySessionResult(waitData, continuation);
    if (inserted && continuation) {
      continuation.phase = "applied";
      restoreActionContinuation(continuation);
      acknowledgeBridgeSession(continuation.sessionId);
    }
  } catch (error) {
    var message = error && error.message ? error.message : String(error);
    reportClientError({ action_id: continuation && continuation.actionId,
      session_id: continuation && continuation.sessionId, operation: continuation && continuation.operation,
      stage: "handle_session_result", message: message });
    var editing = continuation && continuation.operation === "edit";
    notifyEqnTide({ code: editing ? "edit_failed" : "insert_failed", level: "error", message: editing ? "Failed to edit equation." : "Failed to insert equation.", detail: message });
  } finally {
    if (continuation) finishOfficeAction(continuation, continuation.phase === "applied" ? "applied" : "failed", false);
  }
}

function applySessionResult(waitData, continuation) {
  var editing = continuation && continuation.operation === "edit";
  if (!waitData || waitData.status !== "ready") return;
  if (continuation) continuation.range = validateWriterSource(continuation.sourceSnapshot, continuation.document);

  if (!waitData.flat_opc) {
    reportClientError({
      action_id: continuation && continuation.actionId,
      session_id: (continuation && continuation.sessionId) || waitData.session_id,
      operation: (continuation && continuation.operation) || "insert",
      stage: "handle_session_result",
      message: "EqnTide did not return an equation package to insert.",
      context_preview: waitData.latex
    });
    notifyEqnTide({ code: editing ? "edit_failed" : "insert_failed", level: "error", message: editing ? "Failed to edit equation." : "Failed to insert equation.", detail: "EqnTide did not return an equation package to insert." });
    return;
  }
  if (/ProgID=["']Equation\./i.test(waitData.flat_opc)) {
    if (!InsertMathTypeEquation(waitData, continuation)) {
      var errText = "Failed to insert MathType OLE + EMF object" + (g_lastInsertError ? ": " + g_lastInsertError : ".");
      reportClientError({
        action_id: continuation && continuation.actionId,
        session_id: (continuation && continuation.sessionId) || waitData.session_id,
        operation: (continuation && continuation.operation) || "insert",
        stage: "dom_insert",
        message: errText,
        context_preview: waitData.latex
      });
      notifyEqnTide({ code: editing ? "edit_failed" : "insert_failed", level: "error", message: editing ? "Failed to edit equation." : "Failed to insert equation.", detail: errText });
    } else {
      return true;
    }
  } else {
    return InsertOmmlToSelection(waitData.flat_opc, continuation);
  }
}

EqnTideModules.register("session", "actions");
