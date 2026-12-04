// WPS Presentation (wpp) JS Add-in: Main Controller & Ribbon Handlers
// Connected to the EqnTide local bridge (http://127.0.0.1:17890).
// Equations use MathType-compatible pictures. Native OMML operations are disabled.

var BRIDGE_URL = "http://127.0.0.1:17890";
var BRIDGE_TOKEN_HEADER = "X-EqnTide-Token";
var SOURCE_APP = "wps_slides";
var MAX_BATCH_CHUNK_ITEMS = 32;
var MAX_BATCH_CHUNK_BYTES = 2 * 1024 * 1024;
var MAX_ANALYZE_CONCURRENCY = 8;
var META_MARKER = "[eqntide-meta]";
var EQUATION_ALT_TEXT = "EqnTide equation";
var DEFAULT_SLIDE_FONT_PT = 18.0;
var MAX_LATEX_SPAN = 2000;
var PP_SELECTION_SHAPES = 2;
var PP_SELECTION_TEXT = 3;
var MSO_TEXT_ORIENTATION_HORIZONTAL = 1;
var EQUATION_TAB_SETTLE_MS = 350;

var g_bridgeToken = null;
var g_ribbonUI = null;
var g_currentSessionId = null;
var g_currentWaitXhr = null;
var g_lastToggleSummary = null;
var g_eventListenerRegistered = false;
var g_equationTabTimer = null;
var g_lastEquationTabSelection = null;
var g_activatingEquationTab = false;

// ---------------------------------------------------------------------------
// Bridge token, logging, and HTTP helpers
// ---------------------------------------------------------------------------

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

function refreshBridgeToken(callback) {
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
        if (callback) callback();
      };
      script.onerror = function () {
        if (callback) callback();
      };
      document.head.appendChild(script);
      return;
    }
  } catch (_) {}
  if (callback) callback();
}

function wpsLog(msg) {
  try {
    var text = typeof msg === "string" ? msg : JSON.stringify(msg);
    console.log("[WPS Slides Addin] " + text);
    ajaxPost(BRIDGE_URL + "/log", text, function () {});
  } catch (_) {}
}

function ajaxGet(url, callback) {
  var xhr = new XMLHttpRequest();
  xhr.open("GET", url, true);
  if (url.indexOf("/health") === -1) {
    var token = getBridgeToken();
    if (token) xhr.setRequestHeader(BRIDGE_TOKEN_HEADER, token);
  }
  xhr.onreadystatechange = function () {
    if (xhr.readyState === 4) {
      callback(xhr.status, xhr.responseText);
    }
  };
  xhr.send();
  return xhr;
}

function ajaxPost(url, payload, callback, timeoutMs) {
  var xhr = new XMLHttpRequest();
  xhr.open("POST", url, true);
  if (timeoutMs) xhr.timeout = timeoutMs;
  xhr.setRequestHeader("Content-Type", "application/json");
  var token = getBridgeToken();
  if (token) xhr.setRequestHeader(BRIDGE_TOKEN_HEADER, token);
  var settled = false;
  function finish(status, responseText) {
    if (settled) return;
    settled = true;
    xhr.onreadystatechange = null;
    xhr.ontimeout = null;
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
  xhr.send(payload);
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
function ensureBridgeRunning(callback) {
  refreshBridgeToken(function () {
    ajaxGet(BRIDGE_URL + "/health", function (status) {
      if (status === 200) {
        callback();
        return;
      }
      ColdStartDesktopEditor();
      var attempts = 0;
      var poll = setInterval(function () {
        attempts++;
        ajaxGet(BRIDGE_URL + "/health", function (healthStatus) {
          if (healthStatus === 200) {
            clearInterval(poll);
            refreshBridgeToken(callback);
          } else if (attempts >= 30) {
            clearInterval(poll);
            setTimeout(function () {
              alert("EqnTide is currently not running.\n\nPlease launch EqnTide from your application menu, then try again.");
            }, 50);
          }
        });
      }, 500);
    });
  });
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

/** Long-poll the bridge for the session result. */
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
function getTargetMode(callback) {
  callback("mathtype");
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

/** POST /convert/snippet and hand back (status, parsed json or error text). */
function convertSnippet(data, from, to, fontPt, callback, meta) {
  var body = {
    data: data,
    from: from,
    to: to,
    font_pt: fontPt,
    source_app: SOURCE_APP
  };
  if (meta && meta.action_id) body.action_id = meta.action_id;
  if (meta && meta.operation) body.operation = meta.operation;
  ajaxPost(
    BRIDGE_URL + "/convert/snippet",
    JSON.stringify(body),
    function (status, responseText) {
      var json = parseJsonSafe(responseText);
      if (status === 200 && json) {
        callback(200, json);
      } else {
        callback(status, (json && json.error) || responseText || "conversion failed");
      }
    }
  );
}

// ---------------------------------------------------------------------------
// Host object model helpers
// ---------------------------------------------------------------------------

function getApp() {
  try {
    if (typeof wps !== "undefined" && wps) {
      if (typeof wps.WppApplication === "function") return wps.WppApplication();
      if (wps.Application) return wps.Application;
    }
  } catch (_) {}
  return null;
}

function getPresentation() {
  var app = getApp();
  try {
    return app ? app.ActivePresentation : null;
  } catch (_) {
    return null;
  }
}

function getSelection() {
  var app = getApp();
  try {
    if (app && app.ActiveWindow && app.ActiveWindow.Selection) return app.ActiveWindow.Selection;
  } catch (_) {}
  return null;
}

function selectionType(selection) {
  try {
    return selection ? Number(selection.Type) : 0;
  } catch (_) {
    return 0;
  }
}

function isValidFontSizePt(size) {
  return typeof size === "number" && isFinite(size) && size >= 1.0 && size <= 200.0;
}

function getSlideFontSize(textRange) {
  try {
    if (textRange && textRange.Font) {
      var size = Number(textRange.Font.Size);
      if (isValidFontSizePt(size)) return size;
    }
  } catch (_) {}
  return DEFAULT_SLIDE_FONT_PT;
}

function slideSize() {
  var pres = getPresentation();
  try {
    return { width: pres.PageSetup.SlideWidth, height: pres.PageSetup.SlideHeight };
  } catch (_) {
    return { width: 720, height: 540 };
  }
}

function currentSlide() {
  var app = getApp();
  try {
    var view = app.ActiveWindow.View;
    if (view && view.Slide) return view.Slide;
  } catch (_) {}
  try {
    var selection = getSelection();
    if (selection && selection.SlideRange && selection.SlideRange.Count > 0) return selection.SlideRange.Item(1);
  } catch (_) {}
  try {
    return getPresentation().Slides.Item(1);
  } catch (_) {}
  return null;
}

function shapeSlide(shape) {
  try {
    if (shape && shape.Parent && shape.Parent.Shapes) return shape.Parent;
  } catch (_) {}
  return currentSlide();
}

function shapeText(shape) {
  try {
    if (shape && shape.HasTextFrame && shape.TextFrame && shape.TextFrame.HasText !== 0) {
      var text = shape.TextFrame.TextRange.Text;
      return typeof text === "string" ? text : "";
    }
  } catch (_) {}
  return "";
}

function selectedShapes(selection) {
  var shapes = [];
  try {
    var range = selection && selection.ShapeRange;
    if (range && range.Count > 0) {
      for (var i = 1; i <= range.Count; i++) shapes.push(range.Item(i));
    }
  } catch (_) {}
  return shapes;
}

/** Describe the text selection: full text frame range plus selection offsets (0-based). */
function textContext(selection) {
  var tr = null;
  try { tr = selection.TextRange; } catch (_) {}
  if (!tr) return null;
  var shape = selectedShapes(selection)[0] || null;
  if (!shape) {
    try {
      var parent = tr.Parent;
      shape = parent.TextFrame ? parent : parent.Parent;
    } catch (_) {}
  }
  var full = tr;
  var offset = 0;
  try {
    if (shape && shape.TextFrame && shape.TextFrame.TextRange) {
      full = shape.TextFrame.TextRange;
      offset = Math.max(0, Number(tr.Start) - Number(full.Start));
      if (!isFinite(offset)) offset = 0;
    }
  } catch (_) {
    full = tr;
    offset = 0;
  }
  var length = 0;
  try { length = Number(tr.Length) || 0; } catch (_) {}
  return { selection: tr, full: full, shape: shape, start: offset, length: length, slide: shape ? shapeSlide(shape) : currentSlide() };
}

function boundOf(range, shape) {
  var bounds = { left: null, top: null };
  try {
    // A collapsed cursor has zero width but a valid height; all-zero bounds mean "unknown".
    if (range && typeof range.BoundLeft === "number" && isFinite(range.BoundLeft) &&
        (range.BoundWidth > 0 || range.BoundHeight > 0)) {
      bounds.left = range.BoundLeft;
      bounds.top = range.BoundTop;
    }
  } catch (_) {}
  if (bounds.left === null && shape) {
    try {
      bounds.left = shape.Left;
      bounds.top = shape.Top;
    } catch (_) {}
  }
  if (bounds.left === null) {
    var size = slideSize();
    bounds.left = size.width / 4;
    bounds.top = size.height / 2;
  }
  return bounds;
}

// ---------------------------------------------------------------------------
// Equation metadata (Tags + AlternativeText)
// ---------------------------------------------------------------------------

function applyMeta(shape, meta) {
  var payload = {
    mode: meta.mode,
    mathml: meta.mathml || "",
    latex: meta.latex || "",
    font_pt: meta.fontPt,
    depth_pt: meta.depthPt
  };
  try {
    shape.AlternativeText = EQUATION_ALT_TEXT + "\n" + META_MARKER + JSON.stringify(payload);
  } catch (_) {}
  try {
    if (shape.Tags && typeof shape.Tags.Add === "function") {
      shape.Tags.Add("EQNTIDE_MODE", String(payload.mode));
      shape.Tags.Add("EQNTIDE_MATHML", payload.mathml);
      shape.Tags.Add("EQNTIDE_LATEX", payload.latex);
      if (typeof payload.font_pt === "number") shape.Tags.Add("EQNTIDE_FONT_PT", String(payload.font_pt));
      if (typeof payload.depth_pt === "number") shape.Tags.Add("EQNTIDE_DEPTH_PT", String(payload.depth_pt));
    }
  } catch (_) {}
  try { shape.Name = "EqnTide Equation"; } catch (_) {}
}

function readTag(shape, name) {
  try {
    if (shape.Tags && typeof shape.Tags.Item === "function") {
      var value = shape.Tags.Item(name);
      if (typeof value === "string" && value) return value;
    }
  } catch (_) {}
  return "";
}

/** Read round-trip metadata from Tags first, falling back to AlternativeText. */
function readMeta(shape) {
  if (!shape) return null;
  var mathml = readTag(shape, "EQNTIDE_MATHML");
  var latex = readTag(shape, "EQNTIDE_LATEX");
  var mode = readTag(shape, "EQNTIDE_MODE");
  var fontPt = parseFloat(readTag(shape, "EQNTIDE_FONT_PT"));
  var depthPt = parseFloat(readTag(shape, "EQNTIDE_DEPTH_PT"));
  var alt = "";
  try { alt = String(shape.AlternativeText || ""); } catch (_) {}
  var markerAt = alt.indexOf(META_MARKER);
  if (markerAt !== -1 && (!mathml || !mode)) {
    var parsed = parseJsonSafe(alt.slice(markerAt + META_MARKER.length));
    if (parsed) {
      mathml = mathml || parsed.mathml || "";
      latex = latex || parsed.latex || "";
      mode = mode || parsed.mode || "";
      if (!isFinite(fontPt) && typeof parsed.font_pt === "number") fontPt = parsed.font_pt;
      if (!isFinite(depthPt) && typeof parsed.depth_pt === "number") depthPt = parsed.depth_pt;
    }
  }
  if (!mathml && !latex && alt.indexOf(EQUATION_ALT_TEXT) !== 0) return null;
  return {
    mode: mode === "omml" ? "omml" : "mathtype",
    mathml: mathml,
    latex: latex,
    fontPt: isFinite(fontPt) ? fontPt : DEFAULT_SLIDE_FONT_PT,
    depthPt: isFinite(depthPt) ? depthPt : undefined
  };
}

function deleteShapeQuietly(shape) {
  try { shape.Delete(); } catch (_) {}
}

/** Best-effort removal of consumed bridge temp files (.emf/.png/.pptx). */
function cleanupTempFiles(paths) {
  for (var i = 0; i < paths.length; i++) {
    var path = paths[i];
    if (!path || typeof path !== "string") continue;
    try {
      if (typeof wps !== "undefined" && wps && wps.FileSystem) {
        var fsys = wps.FileSystem;
        var names = ["RemoveFile", "DeleteFile", "Remove", "Unlink"];
        for (var j = 0; j < names.length; j++) {
          if (typeof fsys[names[j]] === "function") {
            fsys[names[j]](path);
            break;
          }
        }
      }
    } catch (_) {}
  }
}

// ---------------------------------------------------------------------------
// Ribbon wiring
// ---------------------------------------------------------------------------

/** Identify a single selected equation without exporting or copying the shape. */
function equationTabSelectionKey(selection) {
  if (selectionType(selection) !== PP_SELECTION_SHAPES) return null;
  var shapes = selection.ShapeRange;
  if (!shapes || shapes.Count !== 1) return null;
  var shape = shapes.Item(1);
  var isEquation = !!readMeta(shape);
  if (!isEquation) {
    try { isEquation = /^(Equation\.|MathType)/i.test(shape.OLEFormat.ProgID); } catch (_) {}
  }
  if (!isEquation) return null;
  var presentation = getPresentation();
  var slide = shapeSlide(shape);
  if (!presentation || !slide) return null;
  return JSON.stringify([
    String(presentation.FullName || presentation.Name),
    String(slide.SlideID || slide.SlideIndex),
    String(shape.Id || shape.Name)
  ]);
}

/** Activate once after selection settles, allowing WPP's queued picture tab update. */
function onWindowSelectionChange(selection) {
  if (g_activatingEquationTab) return;
  if (g_equationTabTimer !== null) clearTimeout(g_equationTabTimer);
  g_equationTabTimer = null;
  try {
    var key = equationTabSelectionKey(selection || getSelection());
    if (key !== g_lastEquationTabSelection) g_lastEquationTabSelection = null;
    if (!key || key === g_lastEquationTabSelection) return;
    g_equationTabTimer = setTimeout(function () {
      g_equationTabTimer = null;
      try {
        if (equationTabSelectionKey(getSelection()) !== key) return;
        var app = getApp();
        var ribbon = g_ribbonUI || (app && app.ribbonUI);
        if (!ribbon || typeof ribbon.ActivateTab !== "function") return;
        g_lastEquationTabSelection = key;
        g_activatingEquationTab = true;
        try { ribbon.ActivateTab("TabEqnTide"); }
        finally { g_activatingEquationTab = false; }
      } catch (_) { g_lastEquationTabSelection = null; }
    }, EQUATION_TAB_SETTLE_MS);
  } catch (_) { g_lastEquationTabSelection = null; }
}

/** Register once on hosts exposing the Presentation selection event API. */
function initAppEventListeners() {
  if (g_eventListenerRegistered) return;
  try {
    var app = getApp();
    var eventApi = wps.ApiEvent || (app && app.ApiEvent);
    if (eventApi && typeof eventApi.AddApiEventListener === "function") {
      eventApi.AddApiEventListener("WindowSelectionChange", onWindowSelectionChange);
      g_eventListenerRegistered = true;
    }
  } catch (_) {}
}

function OnAddinLoad(ribbonUI) {
  g_ribbonUI = ribbonUI;
  initAppEventListeners();
  console.log("EqnTide WPS Slides JS Add-in loaded successfully.");
}

/** Provide icon images for Ribbon buttons. */
function GetImage(control) {
  var id = control && control.Id;
  switch (id) {
    case "btnInsertEquation":
      return "assets/icons/pencil-plus-32.png";
    case "btnEditEquation":
      return "assets/icons/edit-32.png";
    case "btnToggleLatex":
      return "assets/icons/tex-32.png";
    case "btnBatchConverter":
      return "assets/icons/file-type-docx-32.png";
    default:
      return "assets/icon-32.png";
  }
}

/**
 * Main Ribbon action dispatcher. Uses setTimeout(..., 0) so the ribbon callback
 * returns immediately to WPS and never blocks the Ribbon thread.
 */
function OnAction(control) {
  var controlId = control && control.Id;
  var insertContext = controlId === "btnInsertEquation" ? captureInsertContext() : null;
  var editSelection = controlId === "btnEditEquation" ? captureEditSelection() : null;
  setTimeout(function () {
    switch (controlId) {
      case "btnInsertEquation":
        InsertEquation(insertContext);
        break;
      case "btnEditEquation":
        EditEquation(editSelection);
        break;
      case "btnToggleLatex":
        ToggleLatex();
        break;
      case "btnBatchConverter":
        OpenBatchConverter();
        break;
      default:
        console.warn("Unknown control action:", controlId);
    }
  }, 0);
}

// ---------------------------------------------------------------------------
// Equation insertion (picture / OMML)
// ---------------------------------------------------------------------------

function addPictureShape(slide, path, left, top, width, height) {
  return slide.Shapes.AddPicture(path, false, true, left, top, width, height);
}

/** Insert a floating picture: emf_path first, png_path as automatic fallback. */
function insertPictureEquation(waitData, slide, left, top) {
  var width = typeof waitData.width_pt === "number" ? waitData.width_pt : -1;
  var height = typeof waitData.height_pt === "number" ? waitData.height_pt : -1;
  var candidates = [];
  if (waitData.emf_path) candidates.push(waitData.emf_path);
  if (waitData.png_path) candidates.push(waitData.png_path);
  var shape = null;
  var lastError = "";
  for (var i = 0; i < candidates.length && !shape; i++) {
    try {
      shape = addPictureShape(slide, candidates[i], left, top, width, height);
    } catch (error) {
      lastError = String(error);
      shape = null;
      wpsLog("AddPicture failed for " + candidates[i] + ": " + lastError);
    }
  }
  if (!shape) {
    throw new Error(lastError || "No picture path returned by EqnTide.");
  }
  try {
    if (typeof waitData.width_pt === "number") shape.Width = waitData.width_pt;
    if (typeof waitData.height_pt === "number") shape.Height = waitData.height_pt;
  } catch (_) {}
  applyMeta(shape, {
    mode: "mathtype",
    mathml: waitData.mathml,
    latex: waitData.latex,
    fontPt: waitData.font_pt,
    depthPt: waitData.depth_pt
  });
  cleanupTempFiles([waitData.emf_path, waitData.png_path]);
  return shape;
}

function insertEquationResult(waitData, ctx) {
  var slide = ctx.slide || currentSlide();
  if (!slide) throw new Error("No active slide.");
  var left = ctx.left;
  var top = ctx.top;
  if (typeof left !== "number" || typeof top !== "number") {
    var size = slideSize();
    left = typeof left === "number" ? left : size.width / 4;
    top = typeof top === "number" ? top : size.height / 3;
  }
  var mode = waitData.target_mode || (waitData.pptx_path || waitData.omml ? "omml" : "mathtype");
  var placed;
  if (mode === "omml") {
    throw new Error("OMML insertion is not supported in WPS Slides.");
  } else {
    placed = { inline: false, shape: insertPictureEquation(waitData, slide, left, top) };
  }
  if (placed.shape) {
    try { placed.shape.Select(); } catch (_) {}
  }
  return placed;
}

/** Apply a ready session result to the slide (insert, or replace the edited object). */
function HandleSessionResult(waitData, ctx) {
  if (!waitData || waitData.status !== "ready") return false;
  ctx = ctx || {};
  try {
    if (!waitData.target_mode) {
      waitData.target_mode = waitData.pptx_path || (waitData.omml && !waitData.emf_path) ? "omml" : "mathtype";
    }
    if (!waitData.latex && ctx.latex) waitData.latex = ctx.latex;
    if (!waitData.mathml && ctx.mathml) waitData.mathml = ctx.mathml;
    if (typeof waitData.font_pt !== "number" && typeof ctx.fontPt === "number") waitData.font_pt = ctx.fontPt;
    if (waitData.target_mode === "mathtype" && !waitData.emf_path && !waitData.png_path) {
      reportClientError({
        action_id: ctx.actionId,
        session_id: ctx.sessionId,
        operation: ctx.operation || "insert",
        stage: "handle_session_result",
        message: "EqnTide did not return an equation picture to insert.",
        context_preview: waitData.latex
      });
      if (!ctx.suppressAlert) alert("EqnTide did not return an equation picture to insert.");
      return false;
    }
    if (waitData.target_mode === "omml") {
      reportClientError({
        action_id: ctx.actionId,
        session_id: ctx.sessionId,
        operation: ctx.operation || "insert",
        stage: "handle_session_result",
        message: "OMML insertion is not supported in WPS Slides.",
        context_preview: waitData.latex
      });
      if (!ctx.suppressAlert) alert("OMML insertion is not supported in WPS Slides.");
      cleanupTempFiles([waitData.pptx_path]);
      return false;
    }
    if (ctx.removeSpan) ctx.removeSpan();
    var placed = insertEquationResult(waitData, ctx);
    ctx.placed = placed;
    if (ctx.replaceShape && (placed.shape || placed.inline)) deleteShapeQuietly(ctx.replaceShape);
    if (typeof ctx.afterInsert === "function") ctx.afterInsert(placed);
    return true;
  } catch (error) {
    if (ctx.restoreSpan) {
      try { ctx.restoreSpan(); } catch (_) {}
    }
    var errMsg = error && error.message ? error.message : String(error);
    wpsLog("HandleSessionResult: " + errMsg);
    reportClientError({
      action_id: ctx.actionId,
      session_id: ctx.sessionId,
      operation: ctx.operation || "insert",
      stage: "dom_insert",
      message: errMsg,
      context_preview: waitData.latex
    });
    if (!ctx.suppressAlert) alert("Failed to insert EqnTide equation: " + errMsg);
    return false;
  }
}

// ---------------------------------------------------------------------------
// Bridge LaTeX analysis & chunked batch conversion
// ---------------------------------------------------------------------------

function normalizeLatexMatch(match, offset) {
  var shift = typeof offset === "number" ? offset : 0;
  var delimiter = match.delimiter || "";
  return {
    start: match.utf16_start + shift,
    end: match.utf16_end + shift,
    raw: match.raw,
    latex: match.latex,
    delimiter: delimiter,
    isDisplay: delimiter === "$$" || delimiter === "\\["
  };
}

/** Check whether text could contain delimited LaTeX ($...$, $$...$$, \[...\], \(...\)). */
function hasDelimitedLatexCue(text) {
  if (!text || typeof text !== "string") return false;
  var firstDollar = text.indexOf("$");
  if (firstDollar !== -1 && text.indexOf("$", firstDollar + 1) !== -1) return true;
  return text.indexOf("\\[") !== -1 || text.indexOf("\\(") !== -1;
}

/** Delegate LaTeX scanning and caret lookup to POST /analyze/latex. */
function analyzeLatexRemote(text, options, callback) {
  options = options || {};
  if (!text || typeof text !== "string") {
    callback(null, { status: "ok", matches: [], enclosing_index: null, is_bare_latex: false });
    return;
  }
  var scanMode = options.mode || "delimited";
  // Delimited/caret scans need at least two "$", "\\[", or "\\("; skip plain prose.
  if (scanMode !== "bare_check" && !hasDelimitedLatexCue(text)) {
    callback(null, { status: "ok", matches: [], enclosing_index: null, is_bare_latex: false });
    return;
  }
  var payload = {
    text: text,
    mode: scanMode,
    max_match_len: typeof options.max_match_len === "number" ? options.max_match_len : MAX_LATEX_SPAN
  };
  if (typeof options.caret_utf16 === "number") {
    payload.caret_utf16 = options.caret_utf16;
  }
  ajaxPost(BRIDGE_URL + "/analyze/latex", JSON.stringify(payload), function (status, responseText) {
    var json = parseJsonSafe(responseText);
    if (status === 200 && json && Array.isArray(json.matches)) {
      callback(null, json);
    } else {
      var errMsg = (json && json.error) || responseText || ("HTTP " + status);
      callback(errMsg, null);
    }
  }, 15000);
}

function estimateSnippetItemBytes(itemPayload) {
  try {
    return JSON.stringify(itemPayload).length * 2 + 16;
  } catch (_) {
    return String(itemPayload.data || "").length * 2 + 128;
  }
}

function buildSnippetChunks(items) {
  var chunks = [];
  var current = [];
  var currentBytes = 128;
  for (var i = 0; i < items.length; i++) {
    var item = items[i];
    var payload = {
      id: String(item.id !== undefined ? item.id : i),
      data: item.data,
      from: item.from || "auto",
      to: item.to || "picture",
      font_pt: typeof item.font_pt === "number" ? item.font_pt : DEFAULT_SLIDE_FONT_PT
    };
    var itemBytes = estimateSnippetItemBytes(payload);
    if (current.length > 0 &&
        (current.length >= MAX_BATCH_CHUNK_ITEMS || currentBytes + itemBytes > MAX_BATCH_CHUNK_BYTES)) {
      chunks.push(current);
      current = [];
      currentBytes = 128;
    }
    current.push({ item: item, payload: payload });
    currentBytes += itemBytes;
  }
  if (current.length > 0) chunks.push(current);
  return chunks;
}

/** Dispatch size-bounded chunks to POST /convert/snippets with UI yields between chunks. */
function convertSnippetsChunked(actionId, operation, items, onChunk, onDone) {
  var chunks = buildSnippetChunks(items);
  var chunkIndex = 0;
  function nextChunk() {
    if (chunkIndex >= chunks.length) {
      onDone();
      return;
    }
    var chunk = chunks[chunkIndex++];
    var payloadItems = [];
    for (var i = 0; i < chunk.length; i++) {
      payloadItems.push(chunk[i].payload);
    }
    ajaxPost(
      BRIDGE_URL + "/convert/snippets",
      JSON.stringify({
        action_id: actionId,
        source_app: SOURCE_APP,
        operation: operation,
        items: payloadItems
      }),
      function (status, responseText) {
        var json = parseJsonSafe(responseText);
        if (status === 200 && json && Array.isArray(json.results)) {
          var byId = Object.create(null);
          for (var j = 0; j < json.results.length; j++) {
            var res = json.results[j];
            if (res && res.id !== undefined) byId[String(res.id)] = res;
          }
          onChunk(chunk, byId, null);
        } else {
          var errMsg = (json && json.error) || responseText || ("HTTP " + status);
          onChunk(chunk, null, { status: status, message: errMsg });
        }
        if (chunkIndex < chunks.length && typeof setTimeout === "function") {
          setTimeout(nextChunk, 0);
        } else {
          nextChunk();
        }
      },
      60000
    );
  }
  nextChunk();
}

/** Run `worker(item, index, next)` with bounded concurrency, then `done()`. */
function runWithConcurrency(items, maxConcurrency, worker, done) {
  if (!items || items.length === 0) {
    done();
    return;
  }
  var limit = Math.max(1, maxConcurrency || 1);
  var nextIndex = 0;
  var inFlight = 0;
  var finished = false;
  var pumping = false;

  function pump() {
    if (pumping || finished) return;
    pumping = true;
    try {
      while (inFlight < limit && nextIndex < items.length) {
        var idx = nextIndex++;
        inFlight++;
        (function (itemIndex) {
          var completed = false;
          worker(items[itemIndex], itemIndex, function () {
            if (completed) return;
            completed = true;
            inFlight--;
            if (nextIndex >= items.length && inFlight === 0) {
              if (!finished) {
                finished = true;
                done();
              }
              return;
            }
            pump();
          });
        })(idx);
      }
      if (nextIndex >= items.length && inFlight === 0 && !finished) {
        finished = true;
        done();
      }
    } finally {
      pumping = false;
    }
  }

  pump();
}

function charactersRange(full, start, length) {
  return full.Characters(start + 1, length);
}

function insertTextAt(full, position, text) {
  var length = 0;
  try { length = String(full.Text || "").length; } catch (_) {}
  if (position >= length) {
    full.InsertAfter(text);
  } else {
    charactersRange(full, position, 1).InsertBefore(text);
  }
}

// ---------------------------------------------------------------------------
// 1. Insert Equation
// ---------------------------------------------------------------------------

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

function captureInsertContext() {
  var selection = getSelection();
  var ctx = { slide: currentSlide() };
  var fontPt = DEFAULT_SLIDE_FONT_PT;
  if (selectionType(selection) === PP_SELECTION_TEXT) {
    var text = textContext(selection);
    if (text) {
      ctx.slide = text.slide || ctx.slide;
      var bounds = boundOf(text.selection, text.shape);
      ctx.left = bounds.left;
      ctx.top = bounds.top;
      fontPt = getSlideFontSize(text.selection);
    }
  } else {
    var shapes = selectedShapes(selection);
    if (shapes.length > 0) {
      ctx.slide = shapeSlide(shapes[0]);
      try {
        ctx.left = shapes[0].Left;
        ctx.top = shapes[0].Top;
      } catch (_) {}
    }
  }
  ctx.fontPt = fontPt;
  return ctx;
}

function InsertEquation(ctx) {
  wpsLog("InsertEquation clicked");
  var actionId = newActionId();
  try {
    cancelPendingSession();
    ctx = ctx || captureInsertContext();
    ctx.actionId = actionId;
    ctx.operation = "insert";
    var fontPt = ctx.fontPt;
    ensureBridgeRunning(function () {
      getTargetMode(function (mode) {
        openSessionAndWait({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "insert",
          data: "",
          format: "auto",
          target_mode: mode,
          font_pt: fontPt
        }, ctx);
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("InsertEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "insert",
      stage: "insert_prepare",
      message: errMsg
    });
    alert("Failed to insert EqnTide equation: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 2. Edit Equation
// ---------------------------------------------------------------------------

/** Replace a delimited LaTeX span inside `full` for in-place edit/convert flows. */
function spanReplacer(full, start, raw) {
  return {
    removeSpan: function () {
      var range = charactersRange(full, start, raw.length);
      range.Delete();
    },
    restoreSpan: function () {
      insertTextAt(full, start, raw);
    }
  };
}

/** Delete a text box whose only content was the converted LaTeX span. */
function dropEmptyTextbox(shape, full) {
  try {
    if (shape && !readMeta(shape) && String(full.Text || "").replace(/\s+/g, "") === "") shape.Delete();
  } catch (_) {}
}

function captureEditSelection() {
  var selection = getSelection();
  var type = selectionType(selection);
  return {
    pres: getPresentation(), type: type, shapes: selectedShapes(selection),
    text: type === PP_SELECTION_TEXT ? textContext(selection) : null
  };
}

function EditEquation(captured) {
  wpsLog("EditEquation clicked");
  var actionId = newActionId();
  try {
    cancelPendingSession();
    captured = captured || captureEditSelection();
    var type = captured.type;
    var shapes = captured.shapes;
    var ctx = { slide: currentSlide(), actionId: actionId, operation: "edit" };

    var equationShape = null;
    for (var i = 0; i < shapes.length && !equationShape; i++) {
      if (readMeta(shapes[i])) equationShape = shapes[i];
    }
    var source = captured.text;
    if (!source && shapes.length === 1 && shapes[0].HasTextFrame) {
      var full = shapes[0].TextFrame.TextRange;
      source = { selection: full, full: full, shape: shapes[0], start: 0, length: 0, slide: shapeSlide(shapes[0]) };
    }
    var fullText = "";
    if (source) {
      try { fullText = String(source.full.Text || ""); } catch (_) {}
    }

    function openEditSession(data, format, mode, fontPt) {
      ctx.fontPt = fontPt;
      ensureBridgeRunning(function () {
        function open(sessionMode) {
          openSessionAndWait({
            action_id: actionId,
            source_app: SOURCE_APP,
            operation: "edit",
            data: data,
            format: format,
            target_mode: sessionMode,
            font_pt: fontPt
          }, ctx);
        }
        if (mode) {
          open(mode);
        } else {
          getTargetMode(open);
        }
      });
    }

    function editEquationShape(targetShape) {
      var meta = readMeta(targetShape);
      if (meta.mode === "omml") {
        alert("Editing native OMML equations is not supported in WPS Slides.");
        return;
      }
      var data = meta.mathml || meta.latex;
      var format = meta.mathml ? "mathml" : "latex";
      ctx.slide = shapeSlide(targetShape);
      ctx.left = targetShape.Left;
      ctx.top = targetShape.Top;
      ctx.replaceShape = targetShape;
      ctx.mathml = meta.mathml;
      ctx.latex = meta.latex;
      openEditSession(data, format, meta.mode, meta.fontPt);
    }

    if (!source || !fullText) {
      if (equationShape) {
        editEquationShape(equationShape);
      } else {
        alert("Select an EqnTide picture or $...$ LaTeX text. Editing native OMML is not supported in WPS Slides.");
      }
      return;
    }

    ensureBridgeRunning(function () {
      analyzeLatexRemote(fullText, { mode: "caret", caret_utf16: source.start }, function (err, analysis) {
        try {
          if (err) {
            reportClientError({
              action_id: actionId,
              operation: "edit",
              stage: "analyze_latex",
              message: err,
              context_preview: fullText
            });
            alert("Failed to analyze LaTeX in selection: " + err);
            return;
          }
          var matches = analysis.matches.map(function (item) {
            return normalizeLatexMatch(item, 0);
          });
          var latexAtCaret = (typeof analysis.enclosing_index === "number" && matches[analysis.enclosing_index])
            ? matches[analysis.enclosing_index]
            : null;
          if (latexAtCaret) equationShape = null;
          if (equationShape) {
            editEquationShape(equationShape);
            return;
          }
          var match = null;
          if (source.length > 0) {
            var selEnd = source.start + source.length;
            for (var k = 0; k < matches.length; k++) {
              if (matches[k].start >= source.start && matches[k].end <= selEnd) {
                match = matches[k];
                break;
              }
            }
          }
          if (!match) match = latexAtCaret;
          if (!match && source.length === 0 && type === PP_SELECTION_SHAPES && matches.length === 1) {
            match = matches[0];
          }
          if (!match) {
            alert("Select an EqnTide picture or $...$ LaTeX text. Editing native OMML is not supported in WPS Slides.");
            return;
          }
          ctx.slide = source.slide || ctx.slide;
          ctx.latex = match.latex;
          ctx.inlineRange = null;
          var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
          ctx.left = bounds.left;
          ctx.top = bounds.top;
          var fontPt = getSlideFontSize(source.selection);
          var replacer = spanReplacer(source.full, match.start, match.raw);
          ctx.removeSpan = function () {
            replacer.removeSpan();
            ctx.inlineRange = charactersRange(source.full, match.start, 0);
          };
          ctx.restoreSpan = replacer.restoreSpan;
          ctx.afterInsert = function (placed) {
            if (!placed.inline) dropEmptyTextbox(source.shape, source.full);
          };
          openEditSession(match.raw, "latex", "", fontPt);
        } catch (cbErr) {
          var cbMsg = cbErr && cbErr.message ? cbErr.message : String(cbErr);
          wpsLog("EditEquation callback error: " + cbMsg);
          reportClientError({
            action_id: actionId,
            operation: "edit",
            stage: "edit_prepare",
            message: cbMsg,
            context_preview: fullText
          });
          alert("Failed to edit EqnTide equation: " + cbMsg);
        }
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("EditEquation error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "edit",
      stage: "edit_prepare",
      message: errMsg
    });
    alert("Failed to edit EqnTide equation: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 3. Toggle LaTeX
// ---------------------------------------------------------------------------

function newSummary() {
  return { found: 0, converted: 0, skipped: 0, errors: [] };
}

function reportSummary(summary) {
  g_lastToggleSummary = summary;
  wpsLog("Toggle LaTeX: found " + summary.found + ", converted " + summary.converted + ", skipped " + summary.skipped);
  if (summary.found === 0) {
    alert("No EqnTide equations or LaTeX formulas found in the selection.");
  } else if (summary.skipped > 0) {
    alert(
      "Toggle LaTeX summary: found " + summary.found + ", converted " + summary.converted + ", skipped " + summary.skipped + ".\n" +
      "Formulas that could not be converted were left unchanged.\n" + summary.errors.slice(0, 3).join("\n")
    );
  }
}

/** Create a `$latex$` textbox at the given coordinates. */
function addLatexTextbox(slide, latex, left, top, width, fontPt) {
  var box = slide.Shapes.AddTextbox(MSO_TEXT_ORIENTATION_HORIZONTAL, left, top, Math.max(width || 0, 120), Math.max(fontPt * 1.5, 24));
  box.TextFrame.TextRange.Text = "$" + latex + "$";
  try { box.TextFrame.TextRange.Font.Size = fontPt; } catch (_) {}
  try { box.TextFrame.WordWrap = false; } catch (_) {}
  return box;
}

function applyEquationShapeToLatex(shape, meta, latex, summary, actionId, selectBox) {
  if (!latex) {
    summary.skipped++;
    summary.errors.push("No LaTeX source stored for an equation shape.");
    return;
  }
  try {
    var slide = shapeSlide(shape);
    var box = addLatexTextbox(slide, latex, shape.Left, shape.Top, shape.Width, meta.fontPt);
    shape.Delete();
    if (selectBox !== false) {
      try { box.Select(); } catch (_) {}
    }
    summary.converted++;
  } catch (error) {
    var errMsg = error && error.message ? error.message : String(error);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "shape_to_latex",
      message: errMsg,
      context_preview: latex
    });
    summary.skipped++;
    summary.errors.push(errMsg);
  }
}

function applyConvertedLatexResult(item, res, summary, actionId) {
  if (!res || !res.ok || res.status !== 200) {
    summary.skipped++;
    var status = res ? res.status : 0;
    var errText = (res && res.error) || "conversion failed";
    summary.errors.push(status === 422 ? "Unsupported or invalid LaTeX: " + item.match.latex : "Bridge error " + status + ": " + errText);
    return;
  }
  var source = item.source;
  var match = item.match;
  var fontPt = item.font_pt;
  var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
  var replacer = spanReplacer(source.full, match.start, match.raw);
  var ctx = {
    actionId: actionId,
    operation: "toggle_tex",
    suppressAlert: true,
    slide: source.slide,
    left: bounds.left,
    top: bounds.top,
    latex: match.latex,
    fontPt: fontPt,
    removeSpan: function () {
      replacer.removeSpan();
      ctx.inlineRange = charactersRange(source.full, match.start, 0);
    },
    restoreSpan: replacer.restoreSpan,
    afterInsert: function (placed) {
      if (!placed.inline) dropEmptyTextbox(source.shape, source.full);
    }
  };
  var waitData = {
    status: "ready",
    target_mode: "mathtype",
    mathml: res.mathml,
    latex: res.latex || match.latex,
    emf_path: res.emf_path,
    png_path: res.png_path,
    pptx_path: res.pptx_path,
    width_pt: res.width_pt,
    height_pt: res.height_pt,
    depth_pt: res.depth_pt,
    font_pt: fontPt
  };
  if (HandleSessionResult(waitData, ctx)) {
    summary.converted++;
  } else {
    summary.skipped++;
    summary.errors.push("Could not insert converted equation for: " + match.latex);
  }
}

function ToggleLatex() {
  wpsLog("ToggleLatex clicked");
  var actionId = newActionId();
  try {
    var selection = getSelection();
    var type = selectionType(selection);
    var shapes = selectedShapes(selection);
    var summary = newSummary();
    var equationShapes = [];
    var pendingTextScans = [];
    var skippedOmml = 0;

    if (type === PP_SELECTION_TEXT) {
      var text = textContext(selection);
      var textShapeMeta = (text && text.shape) ? readMeta(text.shape) : null;
      if (textShapeMeta) {
        if (textShapeMeta.mode === "omml") {
          skippedOmml++;
        } else {
          equationShapes.push({ shape: text.shape, meta: textShapeMeta });
        }
      } else if (text) {
        var fullText = "";
        try { fullText = String(text.full.Text || ""); } catch (_) {}
        if (text.length > 0) {
          var selectedSlice = fullText.slice(text.start, text.start + text.length);
          if (hasDelimitedLatexCue(selectedSlice)) {
            pendingTextScans.push({
              source: text,
              scanText: selectedSlice,
              mode: "delimited",
              offset: text.start
            });
          }
        } else if (hasDelimitedLatexCue(fullText)) {
          pendingTextScans.push({
            source: text,
            scanText: fullText,
            mode: "caret",
            caret_utf16: text.start,
            offset: 0
          });
        }
      }
    } else {
      for (var i = 0; i < shapes.length; i++) {
        var shapeMeta = readMeta(shapes[i]);
        if (shapeMeta) {
          if (shapeMeta.mode === "omml") {
            skippedOmml++;
          } else {
            equationShapes.push({ shape: shapes[i], meta: shapeMeta });
          }
          continue;
        }
        var frameText = shapeText(shapes[i]);
        if (!frameText || !hasDelimitedLatexCue(frameText)) continue;
        var frame = shapes[i].TextFrame.TextRange;
        pendingTextScans.push({
          source: { selection: frame, full: frame, shape: shapes[i], start: 0, length: frameText.length, slide: shapeSlide(shapes[i]) },
          scanText: frameText,
          mode: "delimited",
          offset: 0
        });
      }
    }

    if (equationShapes.length === 0 && pendingTextScans.length === 0) {
      if (skippedOmml > 0) {
        g_lastToggleSummary = summary;
        alert("Native OMML equations are not supported in WPS Slides.");
      } else {
        reportSummary(summary);
      }
      return;
    }

    function finish() {
      reportSummary(summary);
    }

    function convertText(textSources) {
      if (textSources.length === 0) {
        finish();
        return;
      }
      var textItems = [];
      for (var sIdx = 0; sIdx < textSources.length; sIdx++) {
        var entry = textSources[sIdx];
        var fontPt = getSlideFontSize(entry.source.selection);
        var ordered = entry.matches.slice().sort(function (left, right) { return right.start - left.start; });
        for (var mIdx = 0; mIdx < ordered.length; mIdx++) {
          var match = ordered[mIdx];
          textItems.push({
            id: String(textItems.length),
            data: match.raw,
            from: "latex",
            to: "picture",
            font_pt: fontPt,
            source: entry.source,
            match: match
          });
        }
      }
      summary.found += textItems.length;
      convertSnippetsChunked(
        actionId,
        "toggle_tex",
        textItems,
        function (chunk, resultsById, chunkError) {
          if (chunkError) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: chunkError.message
            });
            for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
              summary.skipped++;
              summary.errors.push("Bridge error " + chunkError.status + ": " + chunkError.message);
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var chunkEntry = chunk[cIdx2];
            applyConvertedLatexResult(chunkEntry.item, resultsById[chunkEntry.payload.id], summary, actionId);
          }
        },
        finish
      );
    }

    function convertShapes(textSources) {
      if (equationShapes.length === 0) {
        convertText(textSources);
        return;
      }
      var selectConvertedBox = equationShapes.length === 1;
      var directShapes = [];
      var mathmlShapeItems = [];
      for (var sIdx = 0; sIdx < equationShapes.length; sIdx++) {
        var eqEntry = equationShapes[sIdx];
        var shape = eqEntry.shape;
        var meta = eqEntry.meta;
        summary.found++;
        if (meta.latex) {
          directShapes.push({ shape: shape, meta: meta, latex: meta.latex });
        } else if (meta.mathml) {
          mathmlShapeItems.push({
            id: String(mathmlShapeItems.length),
            data: meta.mathml,
            from: "mathml",
            to: "latex",
            font_pt: meta.fontPt,
            shape: shape,
            meta: meta
          });
        } else {
          summary.skipped++;
          summary.errors.push("No LaTeX source stored for an equation shape.");
        }
      }
      for (var dIdx = 0; dIdx < directShapes.length; dIdx++) {
        applyEquationShapeToLatex(
          directShapes[dIdx].shape,
          directShapes[dIdx].meta,
          directShapes[dIdx].latex,
          summary,
          actionId,
          selectConvertedBox
        );
      }
      if (mathmlShapeItems.length === 0) {
        convertText(textSources);
        return;
      }
      convertSnippetsChunked(
        actionId,
        "toggle_tex",
        mathmlShapeItems,
        function (chunk, resultsById, chunkError) {
          if (chunkError) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: chunkError.message
            });
            for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
              summary.skipped++;
              summary.errors.push("Bridge error " + chunkError.status + ": " + chunkError.message);
            }
            return;
          }
          for (var cIdx2 = 0; cIdx2 < chunk.length; cIdx2++) {
            var entry = chunk[cIdx2];
            var res = resultsById[entry.payload.id];
            var resolvedLatex = (res && res.ok && res.status === 200 && res.result) ? String(res.result) : "";
            applyEquationShapeToLatex(entry.item.shape, entry.item.meta, resolvedLatex, summary, actionId, selectConvertedBox);
          }
        },
        function () {
          convertText(textSources);
        }
      );
    }

    ensureBridgeRunning(function () {
      if (pendingTextScans.length === 0) {
        convertShapes([]);
        return;
      }
      var scanMatches = new Array(pendingTextScans.length);
      var scanErrors = new Array(pendingTextScans.length);
      runWithConcurrency(pendingTextScans, MAX_ANALYZE_CONCURRENCY, function (scan, index, next) {
        analyzeLatexRemote(scan.scanText, { mode: scan.mode, caret_utf16: scan.caret_utf16 }, function (err, analysis) {
          if (err) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "analyze_latex",
              message: err,
              context_preview: scan.scanText
            });
            scanErrors[index] = "LaTeX analysis failed: " + err;
            next();
            return;
          }
          var matches = [];
          if (scan.mode === "caret") {
            if (typeof analysis.enclosing_index === "number" && analysis.matches[analysis.enclosing_index]) {
              matches = [normalizeLatexMatch(analysis.matches[analysis.enclosing_index], 0)];
            }
          } else {
            matches = analysis.matches.map(function (item) {
              return normalizeLatexMatch(item, scan.offset);
            });
          }
          if (matches.length > 0) {
            scanMatches[index] = { source: scan.source, matches: matches };
          }
          next();
        });
      }, function () {
        var textSources = [];
        for (var idx = 0; idx < pendingTextScans.length; idx++) {
          if (scanErrors[idx]) summary.errors.push(scanErrors[idx]);
          if (scanMatches[idx]) textSources.push(scanMatches[idx]);
        }
        if (equationShapes.length === 0 && textSources.length === 0) {
          if (summary.errors.length > 0) {
            alert("Failed to analyze LaTeX in selection:\n" + summary.errors.slice(0, 3).join("\n"));
          } else if (skippedOmml > 0) {
            g_lastToggleSummary = summary;
            alert("Native OMML equations are not supported in WPS Slides.");
          } else {
            reportSummary(summary);
          }
          return;
        }
        convertShapes(textSources);
      });
    });
  } catch (err) {
    var errMsg = err && err.message ? err.message : String(err);
    wpsLog("ToggleLatex error: " + errMsg);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "toggle_prepare",
      message: errMsg
    });
    alert("Toggle LaTeX failed: " + errMsg);
  }
}

// ---------------------------------------------------------------------------
// 4. Batch Converter
// ---------------------------------------------------------------------------

function OpenBatchConverter() {
  ensureBridgeRunning(function () {
    LaunchDesktopEditor("batch");
  });
}
