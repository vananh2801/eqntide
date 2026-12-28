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
  if (context.operation === "toggle_tikz") {
    code = "toggle_tikz_failed";
    noticeMessage = "Toggle TikZ failed.";
  } else if (context.kind === "tikz") {
    code = context.operation === "edit" ? "edit_tikz_failed" : "insert_tikz_failed";
    noticeMessage = context.operation === "edit" ? "Failed to edit TikZ image." : "Failed to insert TikZ image.";
  }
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
  payload.target_mode = payload.kind === "tikz" ? "tikz" : "mathtype";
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

var TIKZ_ALT_PREFIX = "EqnTideTikZ:";

function isTikzAltText(alt) {
  return typeof alt === "string" && alt.indexOf("EqnTideTikZ:") === 0;
}

function readTikzTag(shape) {
  try {
    var alt = shape.AlternativeText;
    return isTikzAltText(alt) ? alt : "";
  } catch (_) { return ""; }
}

function tikzImage(response, tag) {
  var width = response.width_pt;
  var height = response.height_pt;
  if (typeof response.png_path !== "string" || !response.png_path ||
      typeof width !== "number" || !isFinite(width) || width <= 0 ||
      typeof height !== "number" || !isFinite(height) || height <= 0) {
    throw new Error("EqnTide did not return a PNG with valid TikZ image dimensions.");
  }
  return { path: response.png_path, width: width, height: height,
    tag: isTikzAltText(tag) ? tag : TIKZ_ALT_PREFIX };
}

function startTikzSession(context, source, apply) {
  context.kind = "tikz";
  var payload = { kind: "tikz", data: source.data, format: source.format };
  if (isFinite(source.width) && source.width > 0) payload.width_pt = Number(source.width);
  ensureBridgeRunning(guardOfficeCallback(context, function () {
    requestEditingSession(payload, context,
      guardOfficeCallback(context, function (response) {
        context.phase = "applying";
        apply(tikzImage(response, response.tikz_tag));
        context.phase = "applied";
        acknowledgeBridgeSession(context.sessionId);
        finishOfficeAction(context, "applied", false);
      }));
  }), context);
}

function rejectTikzEditSelection(action) {
  finishOfficeAction(action, "failed", false);
  notifyEqnTide({ code: "edit_select_single_tikz", level: "info",
    message: "Select a single TikZ image to edit. To convert TikZ source text, use Toggle TikZ." });
}

function analyzeTikzMatches(scan, response) {
  if (!response || response.status !== "ok" || !Array.isArray(response.matches)) {
    throw new Error("The bridge returned invalid TikZ analysis.");
  }
  var limit = scan.text.length;
  return response.matches.slice().sort(function (left, right) {
    return right.utf16_start - left.utf16_start;
  }).map(function (match) {
    var start = match.utf16_start;
    var end = match.utf16_end;
    if (typeof start !== "number" || typeof end !== "number" || start % 1 || end % 1 ||
        start < 0 || end <= start || end > limit || typeof match.code !== "string" || !match.code ||
        scan.text.slice(start, end) !== match.raw) throw new Error("The bridge returned invalid TikZ block offsets.");
    limit = start;
    return match;
  });
}

function runTikzToggle(context, pictures, scans) {
  var errors = [];
  var found = pictures.length;
  var converted = 0;

  function post(path, payload, timeout, callback) {
    ajaxPost(BRIDGE_URL + path, JSON.stringify(payload), guardOfficeCallback(context, function (status, body) {
      callback(status, parseJsonSafe(body));
    }), timeout);
  }

  function attempt(apply) {
    try {
      apply();
      converted++;
    } catch (error) {
      if (error.eqntideRecoveryRequired || error.eqntideSourceConflict || /Source conflict/.test(error.message)) throw error;
      errors.push(error.message || String(error));
    }
  }

  function finish() {
    finishOfficeAction(context, "completed", false);
    if (errors.length) {
      notifyEqnTide({ code: "toggle_tikz_partial", level: converted ? "warning" : "error",
        message: "Toggle TikZ encountered errors.", detail: errors.slice(0, 3).join("\n"),
        stats: { found: found, converted: converted, skipped: found - converted },
        operation: context.operation, actionId: context.actionId });
    } else if (!found) {
      notifyEqnTide({ code: "toggle_tikz_nothing_found", level: "info",
        message: "Select a TikZ image or place the cursor in a TikZ source block." });
    }
  }

  function extract(index) {
    if (index === pictures.length) { finish(); return; }
    var picture = pictures[index];
    post("/tikz/extract", { data: picture.data, format: picture.format }, 15000, function (status, response) {
      attempt(function () {
        var source = status === 200 && response && response.status === "ok" && response.is_tikz ? response : null;
        if (!source || !source.code) source = parseJsonSafe(picture.tag.slice(TIKZ_ALT_PREFIX.length));
        if (!source || typeof source.code !== "string" || !source.code.trim()) {
          throw new Error("The selected image does not contain readable TikZ source.");
        }
        picture.apply(source.code);
      });
      extract(index + 1);
    });
  }

  function compile(items, index, done) {
    if (index === items.length) { done(); return; }
    var item = items[index];
    post("/tikz/compile", { code: item.code, action_id: context.actionId,
      source_app: SOURCE_APP, operation: "toggle_tikz" }, 120000, function (status, response) {
      attempt(function () {
        if (status !== 200 || !response || response.status !== "ok") {
          throw new Error(response && response.error || "TikZ compilation failed (HTTP " + status + ").");
        }
        item.apply(tikzImage(response, response.tag));
      });
      compile(items, index + 1, done);
    });
  }

  function analyze(index) {
    if (index === scans.length) { finish(); return; }
    var scan = scans[index];
    post("/analyze/tikz", { text: scan.text, caret_utf16: scan.caret }, 15000, function (status, response) {
      if (status !== 200) throw new Error("TikZ analysis failed (HTTP " + status + ").");
      var items = scan.prepare(analyzeTikzMatches(scan, response));
      found += items.length;
      compile(items, 0, function () { analyze(index + 1); });
    });
  }

  if (!pictures.length && !scans.length) { finish(); return; }
  ensureBridgeRunning(guardOfficeCallback(context, function () {
    if (pictures.length) extract(0);
    else analyze(0);
  }), context);
}

function registerOfficeActions(previous) {
  EqnTideModules.register("actions", previous);
  if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
    window.addEventListener("unload", cancelPendingSession);
  }
}
