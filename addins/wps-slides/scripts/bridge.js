// wps-slides: bridge responsibilities.

function getBridgeToken() {
  if (g_bridgeToken) return g_bridgeToken;
  try {
    if (typeof window !== "undefined" && window.EQNTIDE_BRIDGE_TOKEN) {
      g_bridgeToken = String(window.EQNTIDE_BRIDGE_TOKEN).trim();
      if (g_bridgeToken) return g_bridgeToken;
    }
  } catch (_) {}
  try {
    if (typeof EQNTIDE_BRIDGE_TOKEN === "string" && EQNTIDE_BRIDGE_TOKEN.trim()) {
      g_bridgeToken = EQNTIDE_BRIDGE_TOKEN.trim();
      return g_bridgeToken;
    }
  } catch (_) {}
  try {
    if (typeof wps !== "undefined" && wps && wps.FileSystem && typeof wps.FileSystem.ReadFile === "function") {
      var candidates = [];
      if (wps.Env && typeof wps.Env.GetHomePath === "function") {
        var homePath = wps.Env.GetHomePath();
        candidates.push(homePath + "/.local/share/eqntide/bridge.token");
        candidates.push(homePath + "/Library/Application Support/com.eqntide.EqnTide/bridge.token");
      }
      if (typeof navigator !== "undefined" && /win/i.test(navigator.platform || "")) {
        try {
          if (wps.Env && typeof wps.Env.GetTempPath === "function") {
            var localApp = wps.Env.GetTempPath().replace(/[\\/]+Temp[\\/]?$/i, "");
            if (localApp) candidates.push(localApp + "\\eqntide\\EqnTide\\data\\bridge.token");
          }
        } catch (_) {}
      }
      for (var i = 0; i < candidates.length; i++) {
        try {
          var raw = wps.FileSystem.ReadFile(candidates[i]);
          if (raw && String(raw).trim()) {
            g_bridgeToken = String(raw).trim();
            return g_bridgeToken;
          }
        } catch (_) {}
      }
    }
  } catch (_) {}
  return "";
}

function refreshBridgeToken(callback, force) {
  if (force) {
    g_bridgeToken = null;
    try {
      var hasFileSystem = typeof wps !== "undefined" && wps && wps.FileSystem && typeof wps.FileSystem.ReadFile === "function";
      var hasDomHead = typeof document !== "undefined" && document && document.head;
      if ((hasFileSystem || hasDomHead) && typeof window !== "undefined") window.EQNTIDE_BRIDGE_TOKEN = null;
    } catch (_) {}
  }
  if (getBridgeToken()) {
    if (callback) callback();
    return;
  }
  try {
    if (typeof document !== "undefined" && document && document.head) {
      var script = document.createElement("script");
      script.type = "text/javascript";
      script.src = "bridge-token.js?t=" + Date.now();
      script.onload = function () {
        getBridgeToken();
        if (script.parentNode) script.parentNode.removeChild(script);
        if (callback) callback();
      };
      script.onerror = function () {
        getBridgeToken();
        if (script.parentNode) script.parentNode.removeChild(script);
        if (callback) callback();
      };
      document.head.appendChild(script);
      return;
    }
  } catch (_) {}
  getBridgeToken();
  if (callback) callback();
}

function wpsLog(msg) {
  try {
    var text = typeof msg === "string" ? msg : JSON.stringify(msg);
    console.log("[WPS Slides Addin] " + text);
    ajaxPost(BRIDGE_URL + "/log", text, function () {});
  } catch (_) {}
}

function ajaxGet(url, callback, timeoutMs, authRetried) {
  var xhr = new XMLHttpRequest();
  xhr.open("GET", url, true);
  if (timeoutMs) xhr.timeout = timeoutMs;
  var token = "";
  var isHealth = url.indexOf("/health") !== -1;
  if (!isHealth) {
    token = getBridgeToken();
    if (token) xhr.setRequestHeader(BRIDGE_TOKEN_HEADER, token);
  }
  var settled = false;
  function finish(status, responseText) {
    if (settled) return;
    settled = true;
    xhr.onreadystatechange = xhr.ontimeout = xhr.onerror = xhr.onabort = null;
    if (!authRetried && !isHealth && (status === 401 || status === 403)) {
      refreshBridgeToken(function () {
        var refreshed = getBridgeToken();
        if (refreshed && refreshed !== token) {
          ajaxGet(url, callback, timeoutMs, true);
          return;
        }
        callback(status, responseText);
      }, true);
      return;
    }
    callback(status, responseText);
  }
  xhr.onreadystatechange = function () { if (xhr.readyState === 4) finish(xhr.status, xhr.responseText); };
  xhr.ontimeout = function () { finish(0, "Request timed out"); };
  xhr.onerror = function () { finish(0, "Connection failed"); };
  xhr.onabort = function () { finish(0, "Request aborted"); };
  try { xhr.send(); } catch (error) { finish(0, error.message || String(error)); }
  return xhr;
}

function ajaxPost(url, payload, callback, timeoutMs, authRetried) {
  var xhr = new XMLHttpRequest();
  xhr.open("POST", url, true);
  if (timeoutMs) xhr.timeout = timeoutMs;
  xhr.setRequestHeader("Content-Type", "application/json");
  var token = getBridgeToken();
  if (token) xhr.setRequestHeader(BRIDGE_TOKEN_HEADER, token);
  var isDiagnostic = url.indexOf("/diagnostics/client-error") !== -1 || url.indexOf("/log") !== -1;
  var settled = false;
  function finish(status, responseText) {
    if (settled) return;
    settled = true;
    xhr.onreadystatechange = xhr.ontimeout = xhr.onerror = xhr.onabort = null;
    if (!authRetried && !isDiagnostic && (status === 401 || status === 403)) {
      refreshBridgeToken(function () {
        var refreshed = getBridgeToken();
        if (refreshed && refreshed !== token) {
          ajaxPost(url, payload, callback, timeoutMs, true);
          return;
        }
        callback(status, responseText);
      }, true);
      return;
    }
    callback(status, responseText);
  }
  xhr.onreadystatechange = function () {
    if (xhr.readyState === 4) {
      finish(xhr.status, xhr.responseText);
    }
  };
  xhr.ontimeout = function () {
    finish(0, "Request timed out");
  };
  xhr.onerror = function () { finish(0, "Connection failed"); };
  xhr.onabort = function () { finish(0, "Request aborted"); };
  try { xhr.send(payload); } catch (error) { finish(0, error.message || String(error)); }
  return xhr;
}

function parseJsonSafe(text) {
  try {
    return JSON.parse(text);
  } catch (_) {
    return null;
  }
}

/**
 * Ensure the desktop app and bridge server are running before bridge requests.
 * Wakes the app through cold-start when the bridge is offline.
 */
function ensureBridgeRunning(callback, context) {
  function current() { return !context || actionIsCurrent(context); }
  if (!current()) return;
  if (context && context.bridgeReady) { callback(); return; }
  var attempts = 0;
  var launched = false;
  function checkHealth() {
    if (!current()) return;
    var request = { xhr: null, settled: false };
    if (context) context.healthRequest = request;
    request.xhr = ajaxGet(BRIDGE_URL + "/health", function (status) {
      if (request.settled || !current()) return;
      request.settled = true;
      if (context && context.healthRequest === request) context.healthRequest = null;
      if (status === 200) {
        refreshBridgeToken(function () {
          if (!current()) return;
          if (context) context.bridgeReady = true;
          callback();
        }, launched);
        return;
      }
      if (!launched) { launched = true; g_bridgeToken = null; ColdStartDesktopEditor(); }
      if (++attempts >= 30) {
        if (context) failOfficeAction(context, "EqnTide did not start. Launch the desktop app and try again.");
        else alert("EqnTide is currently not running. Launch EqnTide and try again.");
        return;
      }
      var timer = setTimeout(function () {
        if (context) context.healthTimer = null;
        checkHealth();
      }, 500);
      if (context) context.healthTimer = timer;
    }, 2000);
  }
  refreshBridgeToken(function () { if (current()) checkHealth(); }, false);
}


/** Bring the running desktop editor window to front via the local bridge. */
function LaunchDesktopEditor(param) {
  var sessionId = param === "batch" ? "" : (param || "");
  ajaxPost(
    BRIDGE_URL + "/window/show",
    JSON.stringify({ session_id: sessionId, tab: param === "batch" ? "batch" : "editor" }),
    function () {}
  );
}

/** Cold-start the desktop editor through the registered eqntide:// URI handler. */
function ColdStartDesktopEditor() {
  var uri = "eqntide://open";
  var assistants = [];
  try { assistants.push(wps.OAAssist); } catch (_) {}
  try { assistants.push(wps.Application.OAAssist); } catch (_) {}
  try { assistants.push(window.Application.OAAssist); } catch (_) {}
  try { assistants.push(wps.WppApplication().OAAssist); } catch (_) {}
  for (var i = 0; i < assistants.length; i++) {
    try {
      if (assistants[i] && typeof assistants[i].ShellExecute === "function") {
        assistants[i].ShellExecute(uri, "");
        if (typeof navigator !== "undefined") {
          if (/linux/i.test(navigator.platform || "")) {
            assistants[i].ShellExecute("/usr/bin/xdg-open", uri);
          } else if (/mac/i.test(navigator.platform || "")) {
            assistants[i].ShellExecute("/usr/bin/open", uri);
          }
        }
        break;
      }
    } catch (_) {}
  }
  try {
    var anchor = document.createElement("a");
    anchor.href = uri;
    anchor.style.display = "none";
    document.body.appendChild(anchor);
    anchor.click();
    setTimeout(function () {
      try {
        document.body.removeChild(anchor);
      } catch (_) {}
    }, 1000);
  } catch (_) {}
}

function newActionId() {
  var rand = Math.floor(Math.random() * 0x100000000).toString(16);
  return SOURCE_APP + "-" + Date.now().toString(36) + "-" + rand;
}

/** Best-effort, non-blocking client error report to the Rust bridge. */
function reportClientError(details) {
  try {
    details = details || {};
    var stage = String(details.stage || "host_error").trim() || "host_error";
    var message = String(details.message || "Unknown client error").trim() || "Unknown client error";
    if (message.length > 2000) message = message.slice(0, 2000);
    var payload = {
      source_app: SOURCE_APP,
      operation: details.operation || "unknown",
      stage: stage,
      message: message
    };
    if (details.action_id) payload.action_id = String(details.action_id);
    if (details.session_id) payload.session_id = String(details.session_id);
    if (details.context_preview) {
      payload.context_preview = String(details.context_preview).slice(0, 1000);
    }
    ajaxPost(BRIDGE_URL + "/diagnostics/client-error", JSON.stringify(payload), function () {}, 5000);
  } catch (_) {}
}

// ---------------------------------------------------------------------------
// Host object model helpers
// ---------------------------------------------------------------------------


EqnTideModules.register("bridge", "state");
