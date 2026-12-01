// WPS Presentation (wpp) JS Add-in: Main Controller & Ribbon Handlers
// Connected to the EqnTide local bridge (http://127.0.0.1:17890).
// Equations use MathType-compatible pictures. Native OMML operations are disabled.

var BRIDGE_URL = "http://127.0.0.1:17890";
var BRIDGE_TOKEN_HEADER = "X-EqnTide-Token";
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

/** POST /convert/snippet and hand back (status, parsed json or error text). */
function convertSnippet(data, from, to, fontPt, callback) {
  ajaxPost(
    BRIDGE_URL + "/convert/snippet",
    JSON.stringify({ data: data, from: from, to: to, font_pt: fontPt }),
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
      alert("EqnTide did not return an equation picture to insert.");
      return false;
    }
    if (waitData.target_mode === "omml") {
      alert("OMML insertion is not supported in WPS Slides.");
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
    wpsLog("HandleSessionResult: " + error);
    alert("Failed to insert EqnTide equation: " + (error && error.message ? error.message : error));
    return false;
  }
}

// ---------------------------------------------------------------------------
// LaTeX scanning
// ---------------------------------------------------------------------------

function isEscapedLatexDollar(text, index) {
  var backslashes = 0;
  while (index > 0 && text.charAt(--index) === "\\") backslashes++;
  return backslashes % 2 === 1;
}

/**
 * Find all LaTeX formulas ($...$, $$...$$, \[...\], \(...\)) within text.
 * Skips escaped \$ and implausible spans (> 2000 chars or blank-line spans).
 */
function findAllLatexMatches(text) {
  if (!text || typeof text !== "string") return [];
  var regex = /(\$\$[\s\S]*?\$\$)|(\\\[[\s\S]*?\\\])|(\\\([^\r\n\u0007]*?\\\))|(\$(?:\\[^\r\n]|[^\\$\r\n])+?\$)/g;
  var matches = [];
  var found;
  while ((found = regex.exec(text)) !== null) {
    var raw = found[0];
    if (raw[0] === "$" && isEscapedLatexDollar(text, found.index)) {
      regex.lastIndex = found.index + 1;
      continue;
    }
    if (raw.length > MAX_LATEX_SPAN || /[\u0001\u0007]/.test(raw) || /(?:\r\n|\r|\n)\s*(?:\r\n|\r|\n)/.test(raw)) {
      continue;
    }
    var isDisplay = false;
    var inner = raw;
    if (raw.slice(0, 2) === "$$" && raw.slice(-2) === "$$" && raw.length >= 4) {
      isDisplay = true;
      inner = raw.slice(2, -2).trim();
    } else if (raw.slice(0, 2) === "\\[" && raw.slice(-2) === "\\]" && raw.length >= 4) {
      isDisplay = true;
      inner = raw.slice(2, -2).trim();
    } else if (raw.slice(0, 2) === "\\(" && raw.slice(-2) === "\\)" && raw.length >= 4) {
      inner = raw.slice(2, -2).trim();
    } else if (raw.charAt(0) === "$" && raw.slice(-1) === "$" && raw.length >= 2) {
      inner = raw.slice(1, -1).trim();
    }
    if (!inner) continue;
    matches.push({ start: found.index, end: found.index + raw.length, raw: raw, latex: inner, isDisplay: isDisplay });
  }
  return matches;
}

/** Find the match enclosing `pos` in `text`, or null. */
function findEnclosingLatex(text, pos) {
  var matches = findAllLatexMatches(text);
  for (var i = 0; i < matches.length; i++) {
    if (pos >= matches[i].start && pos <= matches[i].end) return matches[i];
  }
  return null;
}

/** Small helper: run `worker(item, next)` over items sequentially, then `done()`. */
function runSequential(items, worker, done) {
  var index = 0;
  function step() {
    if (index >= items.length) {
      done();
      return;
    }
    var item = items[index++];
    var called = false;
    worker(item, function () {
      if (called) return;
      called = true;
      step();
    });
  }
  step();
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
  payload.source_app = "wps_slides";
  payload.target_mode = "mathtype";
  ensureBridgeRunning(function () {
    ajaxPost(BRIDGE_URL + "/session/open", JSON.stringify(payload), function (status, responseText) {
      if (status !== 200) {
        console.error("Bridge error (" + status + "): " + responseText);
        alert("EqnTide could not open an editing session (HTTP " + status + ").");
        return;
      }
      var res = parseJsonSafe(responseText) || {};
      var sessionId = res.session_id;
      if (!sessionId) return;
      g_currentSessionId = sessionId;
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
  cancelPendingSession();
  ctx = ctx || captureInsertContext();
  var fontPt = ctx.fontPt;
  ensureBridgeRunning(function () {
    getTargetMode(function (mode) {
      openSessionAndWait({ data: "", format: "auto", target_mode: mode, font_pt: fontPt }, ctx);
    });
  });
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
  cancelPendingSession();
  captured = captured || captureEditSelection();
  var type = captured.type;
  var shapes = captured.shapes;
  var ctx = { slide: currentSlide() };
  var data = "";
  var format = "mathml";
  var mode = "mathtype";
  var fontPt = DEFAULT_SLIDE_FONT_PT;

  var equationShape = null;
  for (var i = 0; i < shapes.length && !equationShape; i++) {
    if (readMeta(shapes[i])) equationShape = shapes[i];
  }
  var source = captured.text;
  if (!source && shapes.length === 1 && shapes[0].HasTextFrame) {
    var full = shapes[0].TextFrame.TextRange;
    source = { selection: full, full: full, shape: shapes[0], start: 0, length: 0, slide: shapeSlide(shapes[0]) };
  }
  var fullText = source ? String(source.full.Text || "") : "";
  var latexAtCaret = source && findEnclosingLatex(fullText, source.start);
  if (latexAtCaret) equationShape = null;
  if (equationShape) {
    var meta = readMeta(equationShape);
    if (meta.mode === "omml") {
      alert("Editing native OMML equations is not supported in WPS Slides.");
      return;
    }
    data = meta.mathml || meta.latex;
    format = meta.mathml ? "mathml" : "latex";
    mode = meta.mode;
    fontPt = meta.fontPt;
    ctx.slide = shapeSlide(equationShape);
    ctx.left = equationShape.Left;
    ctx.top = equationShape.Top;
    ctx.replaceShape = equationShape;
    ctx.mathml = meta.mathml;
    ctx.latex = meta.latex;

  } else {
    var match = null;
    if (source) {
      try { fullText = String(source.full.Text || ""); } catch (_) {}
      if (source.length > 0) {
        var inSelection = findAllLatexMatches(fullText.slice(source.start, source.start + source.length));
        if (inSelection.length > 0) {
          match = inSelection[0];
          match = { start: match.start + source.start, end: match.end + source.start, raw: match.raw, latex: match.latex };
        }
      }
      if (!match) match = findEnclosingLatex(fullText, source.start);
      if (!match && source.length === 0 && type === PP_SELECTION_SHAPES) {
        var all = findAllLatexMatches(fullText);
        if (all.length === 1) match = all[0];
      }
    }
    if (!match) {
      alert("Select an EqnTide picture or $...$ LaTeX text. Editing native OMML is not supported in WPS Slides.");
      return;
    }
    data = match.raw;
    format = "latex";
    ctx.slide = source.slide || ctx.slide;
    ctx.latex = match.latex;
    ctx.inlineRange = null;
    var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
    ctx.left = bounds.left;
    ctx.top = bounds.top;
    fontPt = getSlideFontSize(source.selection);
    var replacer = spanReplacer(source.full, match.start, match.raw);
    ctx.removeSpan = function () {
      replacer.removeSpan();
      ctx.inlineRange = charactersRange(source.full, match.start, 0);
    };
    ctx.restoreSpan = replacer.restoreSpan;
    ctx.afterInsert = function (placed) {
      if (!placed.inline) dropEmptyTextbox(source.shape, source.full);
    };
    mode = "";
  }
  ctx.fontPt = fontPt;
  ensureBridgeRunning(function () {
    function open(sessionMode) {
      openSessionAndWait({ data: data, format: format, target_mode: sessionMode, font_pt: fontPt }, ctx);
    }
    if (mode) {
      open(mode);
    } else {
      getTargetMode(open);
    }
  });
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

/** Resolve the LaTeX source for an EqnTide shape (metadata first, bridge conversion fallback). */
function resolveShapeLatex(meta, callback) {
  if (meta.latex) {
    callback(meta.latex);
    return;
  }
  if (!meta.mathml) {
    callback("");
    return;
  }
  convertSnippet(meta.mathml, "mathml", "latex", meta.fontPt, function (status, json) {
    callback(status === 200 && json && json.result ? String(json.result) : "");
  });
}

function equationShapeToLatex(shape, summary, next) {
  var meta = readMeta(shape);
  summary.found++;
  resolveShapeLatex(meta, function (latex) {
    if (!latex) {
      summary.skipped++;
      summary.errors.push("No LaTeX source stored for an equation shape.");
      next();
      return;
    }
    try {
      var slide = shapeSlide(shape);
      var box = addLatexTextbox(slide, latex, shape.Left, shape.Top, shape.Width, meta.fontPt);
      shape.Delete();
      try { box.Select(); } catch (_) {}
      summary.converted++;
    } catch (error) {
      summary.skipped++;
      summary.errors.push(String(error));
    }
    next();
  });
}

/** Convert one delimited LaTeX match inside `full` according to the target mode. */
function convertLatexMatch(source, match, mode, summary, next) {
  summary.found++;
  var fontPt = getSlideFontSize(source.selection);
  var to = "picture";
  mode = "mathtype";
  convertSnippet(match.raw, "latex", to, fontPt, function (status, json) {
    if (status !== 200) {
      summary.skipped++;
      summary.errors.push(status === 422 ? "Unsupported or invalid LaTeX: " + match.latex : "Bridge error " + status + ": " + json);
      next();
      return;
    }
    var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
    var replacer = spanReplacer(source.full, match.start, match.raw);
    var ctx = {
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
      target_mode: mode,
      mathml: json.mathml,
      latex: json.latex || match.latex,
      emf_path: json.emf_path,
      png_path: json.png_path,
      pptx_path: json.pptx_path,
      width_pt: json.width_pt,
      height_pt: json.height_pt,
      depth_pt: json.depth_pt,
      font_pt: fontPt
    };
    if (HandleSessionResult(waitData, ctx)) {
      summary.converted++;
    } else {
      summary.skipped++;
      summary.errors.push("Could not insert converted equation for: " + match.latex);
    }
    next();
  });
}

/** Convert every LaTeX match in `source` (descending offsets keep earlier spans valid). */
function convertTextMatches(source, matches, mode, summary, done) {
  var ordered = matches.slice().sort(function (left, right) { return right.start - left.start; });
  runSequential(ordered, function (match, next) {
    convertLatexMatch(source, match, mode, summary, next);
  }, done);
}

function ToggleLatex() {
  wpsLog("ToggleLatex clicked");
  var selection = getSelection();
  var type = selectionType(selection);
  var shapes = selectedShapes(selection);
  var summary = newSummary();
  var equationShapes = [];
  var textSources = [];

  if (type === PP_SELECTION_TEXT) {
    var text = textContext(selection);
    if (text && text.shape && readMeta(text.shape)) {
      equationShapes.push(text.shape);
    } else if (text) {
      var fullText = "";
      try { fullText = String(text.full.Text || ""); } catch (_) {}
      var matches;
      if (text.length > 0) {
        matches = findAllLatexMatches(fullText.slice(text.start, text.start + text.length)).map(function (match) {
          return { start: match.start + text.start, end: match.end + text.start, raw: match.raw, latex: match.latex, isDisplay: match.isDisplay };
        });
      } else {
        var enclosing = findEnclosingLatex(fullText, text.start);
        matches = enclosing ? [enclosing] : [];
      }
      if (matches.length > 0) textSources.push({ source: text, matches: matches });
    }
  } else {
    for (var i = 0; i < shapes.length; i++) {
      if (readMeta(shapes[i])) {
        equationShapes.push(shapes[i]);
        continue;
      }
      var frameText = shapeText(shapes[i]);
      if (!frameText) continue;
      var frame = shapes[i].TextFrame.TextRange;
      var found = findAllLatexMatches(frameText);
      if (found.length > 0) {
        textSources.push({
          source: { selection: frame, full: frame, shape: shapes[i], start: 0, length: frameText.length, slide: shapeSlide(shapes[i]) },
          matches: found
        });
      }
    }
  }

  if (equationShapes.length === 0 && textSources.length === 0) {
    reportSummary(summary);
    return;
  }

  function finish() {
    reportSummary(summary);
  }
  function convertText() {
    if (textSources.length === 0) {
      finish();
      return;
    }
    ensureBridgeRunning(function () {
      getTargetMode(function (mode) {
        runSequential(textSources, function (entry, next) {
          convertTextMatches(entry.source, entry.matches, mode, summary, next);
        }, finish);
      });
    });
  }
  if (equationShapes.length === 0) {
    convertText();
    return;
  }
  ensureBridgeRunning(function () {
    runSequential(equationShapes, function (shape, next) {
      equationShapeToLatex(shape, summary, next);
    }, convertText);
  });
}

// ---------------------------------------------------------------------------
// 4. Batch Converter
// ---------------------------------------------------------------------------

function OpenBatchConverter() {
  ensureBridgeRunning(function () {
    LaunchDesktopEditor("batch");
  });
}
