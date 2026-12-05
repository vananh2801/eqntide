// wps-slides: session responsibilities.

function WaitSession(sessionId, callback) {
  g_currentSessionId = sessionId;
  if (g_currentWaitXhr) {
    try {
      g_currentWaitXhr.abort();
    } catch (_) {}
  }
  g_currentWaitXhr = ajaxGet(BRIDGE_URL + "/session/" + sessionId + "/wait?timeout=300", function (status, responseText) {
    g_currentWaitXhr = null;
    if (status === 200) {
      var json = parseJsonSafe(responseText);
      if (json) callback(json);
    }
  });
}

/** Cancel any ongoing session wait so stale sessions never insert into the deck. */
function cancelPendingSession() {
  if (g_currentWaitXhr) {
    try {
      g_currentWaitXhr.abort();
    } catch (_) {}
    g_currentWaitXhr = null;
  }
  if (g_currentSessionId) {
    var sessionId = g_currentSessionId;
    g_currentSessionId = null;
    try {
      ajaxPost(BRIDGE_URL + "/session/" + sessionId + "/cancel", "{}", function () {});
    } catch (_) {}
  }
}

/** Query the synced desktop target mode; falls back to "mathtype" when unavailable. */
function openSessionAndWait(payload, ctx) {
  payload.source_app = SOURCE_APP;
  payload.target_mode = "mathtype";
  if (ctx && ctx.actionId && !payload.action_id) payload.action_id = ctx.actionId;
  if (ctx && ctx.operation && !payload.operation) payload.operation = ctx.operation;
  ensureBridgeRunning(function () {
    ajaxPost(BRIDGE_URL + "/session/open", JSON.stringify(payload), function (status, responseText) {
      if (status !== 200) {
        console.error("Bridge error (" + status + "): " + responseText);
        reportClientError({
          action_id: payload.action_id,
          operation: payload.operation || "insert",
          stage: "session_open",
          message: "HTTP " + status + ": " + responseText,
          context_preview: payload.data
        });
        alert("EqnTide could not open an editing session (HTTP " + status + ").");
        return;
      }
      var res = parseJsonSafe(responseText) || {};
      var sessionId = res.session_id;
      if (!sessionId) return;
      g_currentSessionId = sessionId;
      if (ctx) ctx.sessionId = sessionId;
      ctx.mathml = ctx.mathml || res.mathml;
      ctx.latex = ctx.latex || res.latex;
      LaunchDesktopEditor(sessionId);
      WaitSession(sessionId, function (waitData) {
        if (g_currentSessionId === sessionId) g_currentSessionId = null;
        HandleSessionResult(waitData, ctx);
      });
    });
  });
}


EqnTideModules.register("session", "batch");
