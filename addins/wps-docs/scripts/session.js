// wps-docs: session responsibilities.

function cancelPendingSession() {
  g_continuationSession = null;
  if (g_currentWaitXhr) {
    try {
      g_currentWaitXhr.abort();
    } catch (_) {}
    g_currentWaitXhr = null;
  }
  if (g_currentSessionId) {
    var sid = g_currentSessionId;
    g_currentSessionId = null;
    try {
      ajaxPost(BRIDGE_URL + "/session/" + sid + "/cancel", "{}", function () {});
    } catch (_) {}
  }
}


function beginContinuationSession(range, editing, actionId, operation) {
  var font = continuationFontForRange(range, editing);
  try {
    var selection = wps.Application.Selection;
    if (!editing && selection.Start === selection.End && selection.Font) {
      font = captureContinuationFont(selection.Font);
    }
  } catch (_) {}
  var context = {
    document: wps.Application.ActiveDocument,
    font: font,
    actionId: actionId || null,
    operation: operation || null,
    sessionId: null
  };
  g_continuationSession = context;
  return context;
}

function continuationSessionIsCurrent(context) {
  return g_continuationSession === context && toggleDocumentIsCurrent(context.document);
}

function HandleSessionResult(waitData, continuation) {
  if (continuation && !continuationSessionIsCurrent(continuation)) {
    if (g_continuationSession === continuation) g_continuationSession = null;
    return;
  }
  try {
    var inserted = applySessionResult(waitData, continuation);
    if (inserted && continuation) restoreContinuationFont(continuation.font);
  } catch (err) {
    var errMsg = (err && err.message) ? err.message : String(err);
    wpsLog("HandleSessionResult error: " + errMsg);
    reportClientError({
      action_id: continuation && continuation.actionId,
      session_id: (continuation && continuation.sessionId) || (waitData && waitData.session_id),
      operation: (continuation && continuation.operation) || "insert",
      stage: "handle_session_result",
      message: errMsg,
      context_preview: waitData && waitData.latex
    });
    alert("Failed to insert equation: " + errMsg);
  } finally {
    if (continuation && g_continuationSession === continuation) g_continuationSession = null;
  }
}

function applySessionResult(waitData, continuation) {
  if (!waitData || waitData.status !== "ready") return;

  if (!waitData.flat_opc) {
    reportClientError({
      action_id: continuation && continuation.actionId,
      session_id: (continuation && continuation.sessionId) || waitData.session_id,
      operation: (continuation && continuation.operation) || "insert",
      stage: "handle_session_result",
      message: "EqnTide did not return an equation package to insert.",
      context_preview: waitData.latex
    });
    alert("EqnTide did not return an equation package to insert.");
    return;
  }
  if (/ProgID=["']Equation\./i.test(waitData.flat_opc)) {
    if (!InsertMathTypeEquation(waitData)) {
      var errText = "Failed to insert MathType OLE + EMF object" + (g_lastInsertError ? ": " + g_lastInsertError : ".");
      reportClientError({
        action_id: continuation && continuation.actionId,
        session_id: (continuation && continuation.sessionId) || waitData.session_id,
        operation: (continuation && continuation.operation) || "insert",
        stage: "dom_insert",
        message: errText,
        context_preview: waitData.latex
      });
      alert(errText);
    } else {
      return true;
    }
  } else {
    return InsertOmmlToSelection(waitData.flat_opc, continuation);
  }
}

/** Import native OMML through Flat OPC, then remove only its added break. */
function WaitSession(sessionId, callback) {
  g_currentSessionId = sessionId;
  if (g_currentWaitXhr) {
    try {
      g_currentWaitXhr.abort();
    } catch (_) {}
  }
  g_currentWaitXhr = ajaxGet(BRIDGE_URL + "/session/" + sessionId + "/wait?timeout=300", function (status, responseText) {
    if (g_currentSessionId !== sessionId) return;
    g_currentWaitXhr = null;
    if (status !== 200) g_continuationSession = null;
    if (status === 200) {
      try {
        var json = JSON.parse(responseText);
        callback(json);
      } catch (e) {
        g_continuationSession = null;
        console.error("WaitSession parse error:", e);
      }
    }
  });
}

/**
 * Standard AJAX GET
 */

EqnTideModules.register("session", "latex");
