// Own asynchronous work from the first click through its terminal cleanup.

function settleToggleAction(context) {
  if (context && !context.terminal && !context.hold && !context.pendingCallbacks) finishOfficeAction(context, "completed", false);
}

function guardOfficeCallback(context, callback) {
  context.pendingCallbacks = (context.pendingCallbacks || 0) + 1;
  var settled = false;
  return function () {
    if (settled) return;
    settled = true;
    try {
      if (actionIsCurrent(context)) {
        validateHostCallbackSource(context);
        return callback.apply(null, arguments);
      }
    } catch (error) {
      failOfficeAction(context, error.message || String(error));
    } finally {
      context.pendingCallbacks--;
      if (context.operation === "toggle_tex") settleToggleAction(context);
    }
  };
}

function cancelBridgeSession(sessionId) {
  if (!sessionId) return;
  try { ajaxPost(BRIDGE_URL + "/session/" + encodeURIComponent(sessionId) + "/cancel", "{}", function () {}, 5000); } catch (_) {}
}

function acknowledgeBridgeSession(sessionId) {
  if (!sessionId) return;
  try { ajaxPost(BRIDGE_URL + "/session/" + encodeURIComponent(sessionId) + "/ack", "{}", function () {}, 5000); } catch (_) {}
}

function finishOfficeAction(context, phase, cancelServer) {
  if (!context || context.terminal) return;
  context.terminal = true;
  context.phase = phase;
  if (context.cancelBatch) {
    var cancelBatch = context.cancelBatch;
    context.cancelBatch = null;
    cancelBatch();
  }
  ["timer", "healthTimer"].forEach(function (name) {
    if (context[name] !== null && typeof context[name] !== "undefined") clearTimeout(context[name]);
    context[name] = null;
  });
  ["waitRequest", "healthRequest"].forEach(function (name) {
    var request = context[name];
    context[name] = null;
    if (request) {
      request.settled = true;
      if (g_currentWaitXhr === request.xhr) g_currentWaitXhr = null;
      try { if (request.xhr) request.xhr.abort(); } catch (_) {}
    }
  });
  if (cancelServer) cancelBridgeSession(context.sessionId);
  if (g_currentAction === context) {
    g_currentAction = null;
    g_currentSessionId = null;
  }
  context.document = context.owner = context.range = context.font = null;
  context.clickRange = context.clickFont = context.placed = null;
  clearHostActionContext(context);
  context.sourceSnapshot = context.replaceShape = context.sourceShape = context.slide = null;
  context.removeSpan = context.restoreSpan = context.afterInsert = null;
}

function actionIsCurrent(context) {
  if (!context || context.terminal || g_currentAction !== context || context.generation !== g_actionGeneration) return false;
  if (!actionOwnerIsCurrent(context)) {
    finishOfficeAction(context, "invalidated", true);
    return false;
  }
  return true;
}

function beginOfficeAction(operation, captured) {
  if (captured && typeof captured.generation === "number" && captured !== g_currentAction) return null;
  if (captured && captured === g_currentAction && captured.operation === operation && actionIsCurrent(captured)) return captured;
  if (officeActionIsBusy()) { notifyEqnTide({ code: "action_busy", level: "info", message: "An equation conversion is already running. Wait for it to finish." }); return null; }
  if (g_currentAction) finishOfficeAction(g_currentAction, "superseded", true);
  var context = captured || {};
  context.generation = ++g_actionGeneration;
  context.actionId = context.actionId || newActionId();
  context.operation = operation;
  context.phase = "opening";
  context.terminal = false;
  try {
    context.owner = captureActionOwner();
  } catch (_) { context.owner = null; }
  if (!context.owner || !context.owner.document) {
    context.phase = "failed";
    context.terminal = true;
    notifyEqnTide(NO_ACTIVE_ACTION_NOTICE);
    return null;
  }
  context.document = context.owner.document;
  context.transportFailures = 0;
  context.timer = context.healthTimer = null;
  context.waitRequest = context.healthRequest = null;
  g_currentAction = context;
  return context;
}

function failOfficeAction(context, message) {
  if (!context || context.terminal || g_currentAction !== context) return;
  reportClientError({ action_id: context.actionId, session_id: context.sessionId,
    operation: context.operation, stage: "session_lifecycle", message: message });
  finishOfficeAction(context, "failed", true);
  var code = context.operation === "insert" ? "insert_failed"
    : (context.operation === "edit" ? "edit_failed"
      : (context.operation === "toggle_tex" ? "toggle_error" : "bridge_request_failed"));
  var noticeMessage = context.operation === "insert" ? "Failed to insert equation."
    : (context.operation === "edit" ? "Failed to edit equation."
      : (context.operation === "toggle_tex" ? "Toggle LaTeX failed." : "EqnTide bridge request failed."));
  notifyEqnTide({ code: code, level: "error", message: noticeMessage, detail: message, operation: context.operation, actionId: context.actionId });
}

function cancelPendingSession() {
  if (g_currentAction) finishOfficeAction(g_currentAction, "cancelled", true);
  else {
    if (g_currentWaitXhr) {
      var request = g_currentWaitXhr;
      g_currentWaitXhr = null;
      try { request.abort(); } catch (_) {}
    }
    cancelBridgeSession(g_currentSessionId);
    g_currentSessionId = null;
  }
}

function scheduleSessionRequest(context, callback, delay) {
  if (!actionIsCurrent(context)) return;
  if (context.timer !== null && typeof context.timer !== "undefined") {
    clearTimeout(context.timer);
    context.timer = null;
  }
  context.timer = setTimeout(function () {
    context.timer = null;
    if (actionIsCurrent(context)) callback();
  }, delay || 0);
}

function retrySessionTransport(context, retry) {
  if (!actionIsCurrent(context)) return;
  if (context.transportFailures >= MAX_SESSION_TRANSPORT_RETRIES) {
    failOfficeAction(context, "The editing session connection failed after three retries.");
    return;
  }
  var delay = SESSION_RETRY_BACKOFF_MS[context.transportFailures++];
  scheduleSessionRequest(context, retry, delay);
}

function ownedSessionGet(context, path, timeout, callback, retry) {
  if (!actionIsCurrent(context) || context.waitRequest || context.timer !== null) return;
  var request = { xhr: null, settled: false };
  context.waitRequest = request;
  request.xhr = ajaxGet(BRIDGE_URL + path, function (status, responseText) {
    if (request.settled || context.waitRequest !== request || !actionIsCurrent(context)) return;
    request.settled = true;
    context.waitRequest = null;
    if (g_currentWaitXhr === request.xhr) g_currentWaitXhr = null;
    if (status === 0) { retrySessionTransport(context, retry); return; }
    context.transportFailures = 0;
    var response = parseJsonSafe(responseText);
    if (status !== 200 || !response || typeof response !== "object") {
      failOfficeAction(context, status === 200 ? "The editing session returned invalid JSON." : "The editing session returned HTTP " + status + ".");
      return;
    }
    if (typeof response.session_id !== "string" || response.session_id !== context.sessionId) {
      failOfficeAction(context, "The editing session response belongs to another session.");
      return;
    }
    callback(response);
  }, timeout);
  if (!request.settled && actionIsCurrent(context) && context.waitRequest === request) g_currentWaitXhr = request.xhr;
}

function pollEditingSession(context, callback) {
  if (!actionIsCurrent(context)) return;
  context.phase = "waiting";
  var path = "/session/" + encodeURIComponent(context.sessionId);
  function wait() {
    ownedSessionGet(context, path + "/wait?timeout=" + SESSION_WAIT_TIMEOUT_SECONDS, SESSION_WAIT_XHR_TIMEOUT_MS,
      function (response) {
        if (response.status === "timeout") { snapshot(); return; }
        if (response.status === "cancelled") { finishOfficeAction(context, "cancelled", false); return; }
        if (response.status !== "ready") { failOfficeAction(context, "The editing session returned an unknown status."); return; }
        if (context.phase === "ready" || context.phase === "applying" || context.phase === "applied") return;
        context.phase = "ready";
        callback(response);
      }, wait);
  }
  function snapshot() {
    ownedSessionGet(context, path, 15000, function (response) {
      if (response.status !== "ok" || ["waiting", "ready", "cancelled"].indexOf(response.state) < 0) {
        failOfficeAction(context, "The editing session snapshot is invalid.");
      } else if (response.state === "cancelled") {
        finishOfficeAction(context, "cancelled", false);
      } else {
        scheduleSessionRequest(context, wait, 0);
      }
    }, snapshot);
  }
  wait();
}

function WaitSession(sessionId, callback, context) {
  context = context || g_currentAction;
  if (!context || !actionIsCurrent(context)) return;
  context.sessionId = sessionId;
  g_currentSessionId = sessionId;
  pollEditingSession(context, callback);
}

function requestEditingSession(payload, context, callback) {
  if (!actionIsCurrent(context)) return;
  payload.source_app = SOURCE_APP;
  payload.target_mode = "mathtype";
  payload.action_id = context.actionId;
  payload.operation = context.operation;
  ajaxPost(BRIDGE_URL + "/session/open", JSON.stringify(payload), function (status, responseText) {
    var response = parseJsonSafe(responseText);
    if (!actionIsCurrent(context)) {
      if (response && response.session_id) cancelBridgeSession(response.session_id);
      return;
    }
    var validOpenStatus = response && (response.status === "opened" || response.status === "ok");
    if (status !== 200 || !validOpenStatus || typeof response.session_id !== "string" || !response.session_id) {
      if (response && typeof response.session_id === "string" && response.session_id) cancelBridgeSession(response.session_id);
      failOfficeAction(context, "The editor could not open a session" + (status !== 200 ? " (HTTP " + status + ")." : ": invalid response."));
      return;
    }
    context.sessionId = response.session_id;
    context.mathml = context.mathml || response.mathml;
    context.latex = context.latex || response.latex;
    g_currentSessionId = context.sessionId;
    LaunchDesktopEditor(context.sessionId);
    WaitSession(context.sessionId, callback, context);
  }, 15000);
}

function registerOfficeActions(previous) {
  EqnTideModules.register("actions", previous);
  if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
    window.addEventListener("unload", cancelPendingSession);
  }
}
