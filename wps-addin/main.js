/**
 * Ensure desktop app & bridge server is running before executing bridge requests.
 * Automatically wakes up the app via cold-start if bridge is offline.
 */
function ensureBridgeRunning(callback) {
  refreshBridgeToken(function () {
    ajaxGet(BRIDGE_URL + "/health", function (status) {
      if (status === 200) {
        callback();
      } else {
        ColdStartDesktopEditor();
        var attempts = 0;
        var poll = setInterval(function () {
          attempts++;
          ajaxGet(BRIDGE_URL + "/health", function (s) {
            if (s === 200) {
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
      }
    });
  });
}

// WPS Office JS Add-in: Main Controller & Ribbon Handlers
// Compatible with WPS Office Writer on Windows, Linux, and macOS
// Connected to the EqnTide local bridge (http://127.0.0.1:17890)

var BRIDGE_URL = "http://127.0.0.1:17890";
var BRIDGE_TOKEN_HEADER = "X-EqnTide-Token";
var SOURCE_APP = "wps_writer";
var MAX_BATCH_CHUNK_ITEMS = 8;
var MAX_BATCH_CHUNK_BYTES = 1024 * 1024;
var MAX_LATEX_SPAN = 2000;
var g_bridgeToken = null;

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
var g_ribbonUI = null;
var g_editTargetRange = null;
var g_editRangeStart = null;
var g_editRangeEnd = null;
var g_lastInsertError = "";

function wpsLog(msg) {
  try {
    var text = typeof msg === "string" ? msg : JSON.stringify(msg);
    console.log("[WPS Addin] " + text);
    ajaxPost(BRIDGE_URL + "/log", text, function () {});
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

/** Delegate LaTeX delimiter/caret/bare scanning to POST /analyze/latex. */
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
    var json = null;
    try { json = JSON.parse(responseText); } catch (_) {}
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
var g_currentSessionId = null;
var g_continuationSession = null;
var g_currentWaitXhr = null;

/**
 * Check if a given XML snippet actually contains an OMML or MathType equation.
 */
function hasEquationInXml(xmlStr) {
  if (!xmlStr || typeof xmlStr !== "string") return false;
  var lower = xmlStr.toLowerCase();
  return (
    lower.indexOf("omath") !== -1 ||
    lower.indexOf("oleobject") !== -1 ||
    lower.indexOf("equation.") !== -1 ||
    lower.indexOf("mathtype") !== -1 ||
    lower.indexOf("w:object") !== -1 ||
    lower.indexOf("w:pict") !== -1 ||
    lower.indexOf("w:drawing") !== -1 ||
    lower.indexOf("imagedata") !== -1 ||
    lower.indexOf("bindata") !== -1 ||
    lower.indexOf("appsmfcc") !== -1
  );
}

function isBloatedFlatOpcPart(lowerPartName) {
  if (!lowerPartName) return false;
  if (
    lowerPartName === "/word/styles.xml" ||
    lowerPartName === "/word/styleswitheffects.xml" ||
    lowerPartName === "/word/numbering.xml" ||
    lowerPartName === "/word/fonttable.xml" ||
    lowerPartName === "/word/settings.xml" ||
    lowerPartName === "/word/websettings.xml"
  ) {
    return true;
  }
  return (
    lowerPartName.indexOf("/word/theme/") === 0 ||
    lowerPartName.indexOf("/docprops/") === 0 ||
    lowerPartName.indexOf("/customxml/") === 0
  );
}

function compactFlatOpcXml(xml) {
  if (!xml || typeof xml !== "string" || xml.length < 16384) return xml;
  var firstPart = xml.indexOf("<pkg:part ");
  if (firstPart === -1) return xml;
  var out = [xml.slice(0, firstPart)];
  var pos = firstPart;
  var tailPos = firstPart;
  while (pos !== -1) {
    var tagEnd = xml.indexOf(">", pos);
    if (tagEnd === -1) return xml;
    var partEnd;
    if (xml.charAt(tagEnd - 1) === "/") {
      partEnd = tagEnd + 1;
    } else {
      var closeIdx = xml.indexOf("</pkg:part>", tagEnd + 1);
      if (closeIdx === -1) return xml;
      partEnd = closeIdx + 11;
    }
    var header = xml.slice(pos, tagEnd + 1);
    var m = /(?:pkg:)?name=["']([^"']+)["']/i.exec(header);
    var partName = m ? m[1].toLowerCase() : "";
    if (partName && partName.charAt(0) !== "/") partName = "/" + partName;
    if (!isBloatedFlatOpcPart(partName)) {
      out.push(xml.slice(pos, partEnd));
    }
    tailPos = partEnd;
    pos = xml.indexOf("<pkg:part ", partEnd);
  }
  if (tailPos < xml.length) out.push(xml.slice(tailPos));
  return out.join("");
}

function quickClassifyShape(shape) {
  if (!shape) return 0;
  try {
    if (shape.AlternativeText === "EqnTide equation") return 1;
  } catch (_) {}
  var st = 0;
  try {
    if (typeof shape.Type === "number") st = shape.Type;
  } catch (_) {}
  if (st === 1 || st === 2) {
    try {
      var progId = shape.OLEFormat && shape.OLEFormat.ProgID ? String(shape.OLEFormat.ProgID).toLowerCase() : "";
      if (progId) {
        return (progId.indexOf("equation.") === 0 || progId.indexOf("mathtype") === 0) ? 1 : -1;
      }
    } catch (_) {}
    return 0;
  }
  if (st === 3 || st === 4 || st === 0) return 0;
  return -1;
}

/**
 * Cancel any ongoing session wait requests to prevent hangs or race conditions.
 */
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

var g_eventListenerRegistered = false;

var g_equationTabTimer = null;
var g_lastEquationTabSelection = null;
var g_activatingEquationTab = false;
function selectedEquationPicture(selection) {
  if (!selection || selection.Start === selection.End) return false;
  var shapes = selection.InlineShapes;
  if (!shapes || shapes.Count === 0) shapes = selection.Range && selection.Range.InlineShapes;
  if (!shapes || shapes.Count !== 1) return false;
  var picture = shapes.Item(1);
  if (!picture || !picture.Range || selection.Start !== picture.Range.Start ||
      selection.End !== picture.Range.End) return false;
  try { if (picture.AlternativeText === "EqnTide equation") return true; } catch (_) {}
  try {
    if (/^(Equation\.|MathType)/i.test(picture.OLEFormat.ProgID)) return true;
  } catch (_) {}
  var xml = picture.Range.WordOpenXML || "";
  if (/ProgID\s*=\s*["'](?:Equation\.|MathType)/i.test(xml)) return true;
  // Existing AddPicture equations have no OLE object: identify their embedded
  // MathType comment. Do not treat every EMF or every drawing as an equation.
  var binary = /<(?:[\w.-]+:)?binaryData\b[^>]*>([\s\S]*?)<\/(?:[\w.-]+:)?binaryData\s*>/g;
  var match;
  while ((match = binary.exec(xml)) !== null) {
    try {
      if (atob(match[1].replace(/\s/g, "")).indexOf("AppsMFCC") >= 0) return true;
    } catch (_) {}
  }
  return false;
}

function equationTabSelectionKey(app, selection) {
  var doc = app.ActiveDocument;
  if (!doc || !selection) return null;
  return String(doc.FullName || doc.Name) + ":" + selection.Start + ":" + selection.End;
}

function scheduleEquationTab(selection) {
  if (g_activatingEquationTab) return;
  if (g_equationTabTimer !== null) clearTimeout(g_equationTabTimer);
  g_equationTabTimer = null;
  try {
    var app = wps.Application;
    selection = selection || app.Selection;
    var key = equationTabSelectionKey(app, selection);
    if (key !== g_lastEquationTabSelection) g_lastEquationTabSelection = null;
    if (!key || !selection || selection.Start === selection.End) return;
    if (key === g_lastEquationTabSelection) return;
    g_equationTabTimer = setTimeout(function () {
      g_equationTabTimer = null;
      try {
        var currentApp = wps.Application;
        var current = currentApp.Selection;
        if (equationTabSelectionKey(currentApp, current) !== key ||
            !selectedEquationPicture(current)) return;
        var ribbon = g_ribbonUI || currentApp.ribbonUI;
        if (!ribbon || typeof ribbon.ActivateTab !== "function") return;
        g_lastEquationTabSelection = key;
        g_activatingEquationTab = true;
        try { ribbon.ActivateTab("TabEqnTide"); }
        finally { g_activatingEquationTab = false; }
      } catch (_) { g_lastEquationTabSelection = null; }
    }, 60);
  } catch (_) {}
}

function onWindowSelectionChange(Sel) {
  if (g_latexBatchMutating) return;
  scheduleEquationTab(Sel);
  try {
    if (!Sel) {
      Sel = (wps.Application && wps.Application.Selection) ? wps.Application.Selection : null;
    }
    if (!Sel) return;

    var isCollapsed = false;
    try {
      if (typeof Sel.Type === "number") {
        isCollapsed = (Sel.Type === 1); // wdSelectionIP
      } else {
        isCollapsed = (Sel.Start === Sel.End);
      }
    } catch (_) {
      isCollapsed = (Sel.Start === Sel.End);
    }

    if (isCollapsed && Sel.Font) {
      if (typeof Sel.Font.Position === "number" && Sel.Font.Position !== 0) {
        Sel.Font.Position = 0;
        Sel.Font.Subscript = false;
        Sel.Font.Superscript = false;
      }

      // Fix a plain-text character immediately before the cursor that leaked a
      // negative baseline from an adjacent equation run (e.g. after typing,
      // clicking, or moving with arrow keys). Skip actual equations/shapes.
      try {
        var activeDoc = wps.Application ? wps.Application.ActiveDocument : null;
        var curPos = (typeof Sel.Start === "number") ? Sel.Start : null;
        if (activeDoc && curPos !== null && curPos > 0) {
          var prevChar = activeDoc.Range(curPos - 1, curPos);
          var isEquationOrShape =
            (prevChar.InlineShapes && prevChar.InlineShapes.Count > 0) ||
            (prevChar.OMaths && prevChar.OMaths.Count > 0);
          if (!isEquationOrShape && prevChar.Font && prevChar.Font.Position !== 0) {
            prevChar.Font.Position = 0;
            prevChar.Font.Subscript = false;
            prevChar.Font.Superscript = false;
          }
        }
      } catch (_) {}

      try {
        var para = Sel.Paragraphs.Item(1);
        if (para && para.Range) {
          var pEnd = para.Range.End;
          if (pEnd > 0) {
            var activeDoc2 = wps.Application ? wps.Application.ActiveDocument : null;
            if (activeDoc2) {
              var pMark = activeDoc2.Range(pEnd - 1, pEnd);
              if (pMark && pMark.Font && pMark.Font.Position !== 0) {
                pMark.Font.Position = 0;
                pMark.Font.Subscript = false;
                pMark.Font.Superscript = false;
              }
            }
          }
        }
      } catch (_) {}
    }
  } catch (_) {}
}

function onDocumentChange() {
  if (g_latexBatchMutating) return;
  if (g_latexBatchActive) {
    g_toggleDocumentChanged = true;
    return;
  }
  try {
    var app = wps.Application;
    if (!app || !app.Selection) return;
    var sel = app.Selection;
    if (sel.Start !== sel.End) return;

    // 1. Reset the pending (not-yet-typed) character format at the cursor,
    // so the NEXT character typed does not inherit a leaked baseline.
    if (sel.Font && sel.Font.Position !== 0) {
      sel.Font.Position = 0;
      sel.Font.Subscript = false;
      sel.Font.Superscript = false;
    }

    // 2. Fix the character ALREADY typed immediately before the cursor.
    // DocumentChange fires AFTER the new character has been inserted, so by the
    // time we get here that character may have already inherited a negative
    // w:position from an adjacent equation run. Setting Selection.Font above only
    // affects future typing, not text that already exists, so we must patch it
    // directly here. Skip if it is part of an equation/shape (legitimate use).
    var doc = app.ActiveDocument;
    var pos = sel.Start;
    if (doc && pos > 0) {
      try {
        var prevChar = doc.Range(pos - 1, pos);
        var isEquationOrShape =
          (prevChar.InlineShapes && prevChar.InlineShapes.Count > 0) ||
          (prevChar.OMaths && prevChar.OMaths.Count > 0);
        if (!isEquationOrShape && prevChar.Font && prevChar.Font.Position !== 0) {
          prevChar.Font.Position = 0;
          prevChar.Font.Subscript = false;
          prevChar.Font.Superscript = false;
        }
      } catch (_) {}
    }
  } catch (_) {}
}

function initAppEventListeners() {
  if (g_eventListenerRegistered) return;
  try {
    var eventApi = wps.ApiEvent || (wps.Application && wps.Application.ApiEvent);
    if (eventApi && typeof eventApi.AddApiEventListener === "function") {
      eventApi.AddApiEventListener("WindowSelectionChange", onWindowSelectionChange);
      eventApi.AddApiEventListener("DocumentChange", onDocumentChange);
      g_eventListenerRegistered = true;
      wpsLog("Attached WindowSelectionChange and DocumentChange event listeners");
    }
  } catch (e) {
    wpsLog("initAppEventListeners error: " + e);
  }
}

function unloadWordStartupTemplate() {
  try {
    var app = (typeof wps.WpsApplication === "function") ? wps.WpsApplication() : (wps.Application || wps);
    if (app && app.AddIns) {
      for (var i = 1; i <= app.AddIns.Count; i++) {
        var item = app.AddIns.Item(i);
        if (item && item.Name && item.Name.toLowerCase().indexOf("eqntide.dotm") !== -1) {
          item.Installed = false;
        }
      }
    }
  } catch (_) {}
}

/**
 * Called when WPS loads the add-in
 */
function OnAddinLoad(ribbonUI) {
  g_ribbonUI = ribbonUI;
  console.log("EqnTide WPS JS Add-in loaded successfully.");
  unloadWordStartupTemplate();
  initAppEventListeners();
  scheduleEquationTab();
}

try {
  unloadWordStartupTemplate();
  setTimeout(initAppEventListeners, 200);
} catch (_) {}


/**
 * Provide icon images for Ribbon buttons
 */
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
 * Main Ribbon Action Dispatcher.
 * Uses setTimeout(..., 0) so the ribbon callback returns immediately to WPS,
 * preventing ribbon dispatcher deadlocks or freezes on Linux.
 */
function OnAction(control) {
  initAppEventListeners();
  var controlId = control.Id;
  setTimeout(function () {
    switch (controlId) {
      case "btnInsertEquation":
        InsertEquation();
        break;
      case "btnEditEquation":
        EditEquation();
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

/**
 * 1. Insert Equation:
 * Opens a new session in desktop editor and inserts the resulting Flat OPC XML.
 */

function isValidFontSizePt(size) {
  return typeof size === "number" && isFinite(size) && size >= 1.0 && size <= 200.0;
}

function getDocumentFontSize(range) {
  var candidates = [];
  try {
    if (range && range.Font) candidates.push(Number(range.Font.Size));
  } catch (e) {
    wpsLog("getDocumentFontSize error: " + e);
  }
  try {
    var app = (typeof wps !== "undefined" && wps)
      ? (typeof wps.WpsApplication === "function" ? wps.WpsApplication() : wps.Application)
      : null;
    if (app && app.Selection && app.Selection.Font) {
      candidates.push(Number(app.Selection.Font.Size));
    }
    if (app && app.ActiveDocument && app.ActiveDocument.ActiveWindow &&
        app.ActiveDocument.ActiveWindow.Selection &&
        app.ActiveDocument.ActiveWindow.Selection.Font) {
      candidates.push(Number(app.ActiveDocument.ActiveWindow.Selection.Font.Size));
    }
  } catch (e2) {
    wpsLog("getDocumentFontSize fallback error: " + e2);
  }
  for (var i = 0; i < candidates.length; i++) {
    if (isValidFontSizePt(candidates[i])) return candidates[i];
  }
  return 12.0;
}

// Copy only supported scalar values; host Font objects remain live during import.
function captureContinuationFont(font) {
  var snapshot = {};
  ["Name", "Size", "Bold", "Italic"].forEach(function (property) {
    try {
      var value = font[property];
      if (property === "Name" ? (typeof value === "string" && value.length > 0) :
          property === "Size" ? isValidFontSizePt(value) :
          (value === true || value === false || value === 0 || value === -1 || value === 1)) {
        snapshot[property] = value;
      }
    } catch (_) {}
  });
  return snapshot;
}

function continuationFontForRange(range, editing) {
  try {
    if (!editing) return captureContinuationFont(range.Font);
    var paragraph = range.Paragraphs.Item(1).Range;
    var doc = range.Document;
    var directions = [-1, 1];
    for (var directionIndex = 0; directionIndex < directions.length; directionIndex++) {
      var direction = directions[directionIndex];
      var offset = direction < 0 ? range.Start - 1 : range.End;
      while (offset >= paragraph.Start && offset < paragraph.End) {
        var candidate = doc.Range(offset, offset + 1);
        if (!/[\r\n\x07\u200c\u0001\u0013\u0014\u0015]/.test(candidate.Text) && candidate.Text &&
            (!candidate.InlineShapes || candidate.InlineShapes.Count === 0) &&
            (!candidate.OMaths || candidate.OMaths.Count === 0) &&
            (!candidate.Fields || candidate.Fields.Count === 0)) {
          return captureContinuationFont(candidate.Font);
        }
        // Skip complete field spans, including their textual instruction codes.
        if (candidate.Fields && candidate.Fields.Count > 0) {
          var field = candidate.Fields.Item(1);
          offset = direction < 0 ? Math.min(offset - 1, field.Code.Start - 2) :
            Math.max(offset + 1, field.Result.End + 1);
        } else {
          offset += direction;
        }
      }
    }
    var style = paragraph.Style;
    if (typeof style === "string") style = doc.Styles.Item(style);
    return captureContinuationFont(style.Font);
  } catch (_) { return {}; }
}

function restoreContinuationFont(snapshot) {
  try {
    var selection = wps.Application.Selection;
    if (!selection || selection.Start !== selection.End) return;
    Object.keys(snapshot).forEach(function (property) {
      try { selection.Font[property] = snapshot[property]; } catch (_) {}
    });
    ["Position", "Subscript", "Superscript"].forEach(function (property) {
      try { selection.Font[property] = property === "Position" ? 0 : false; } catch (_) {}
    });
  } catch (_) {}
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

function getDocEnd(doc) {
  if (!doc) return 0;
  try {
    var content = doc.Content;
    var end = content && content.End;
    if (typeof end === "number") return end;
  } catch (_) {}
  try {
    var full = doc.Range();
    var fullEnd = full && full.End;
    if (typeof fullEnd === "number") return fullEnd;
  } catch (_) {}
  return 0;
}

function trimTrailingBreaks(doc, start, end) {
  var trimmed = end;
  if (!doc || typeof start !== "number" || typeof trimmed !== "number") return trimmed;
  while (trimmed > start) {
    try {
      var ch = doc.Range(trimmed - 1, trimmed).Text;
      if (ch !== "\r" && ch !== "\n") break;
      trimmed--;
    } catch (_) {
      break;
    }
  }
  return trimmed;
}

function countLeadingBreaks(doc, pos, maxPos, limit) {
  var count = 0;
  if (!doc || typeof pos !== "number") return 0;
  while (count < limit && pos + count < maxPos) {
    try {
      var ch = doc.Range(pos + count, pos + count + 1).Text;
      if (ch !== "\r" && ch !== "\n") break;
      count++;
    } catch (_) {
      break;
    }
  }
  return count;
}

function findExactRangeInBounds(doc, fromPos, toPos, expected) {
  if (!doc || !expected || typeof fromPos !== "number" || typeof toPos !== "number") return null;
  var expectedCr = expected.indexOf("\r\n") !== -1 ? expected.replace(/\r\n/g, "\r") : null;
  var lengths = expectedCr && expectedCr.length !== expected.length
    ? [expected.length, expectedCr.length]
    : [expected.length];
  var minLen = Math.min.apply(null, lengths);
  var maxLen = Math.max.apply(null, lengths);
  if (toPos - fromPos < minLen) return null;

  var CHUNK = 512;
  var overlap = maxLen + 8;
  for (var chunkStart = fromPos; chunkStart < toPos; chunkStart += CHUNK) {
    var chunkEnd = Math.min(toPos, chunkStart + CHUNK + overlap);
    var chunkText = null;
    try {
      chunkText = doc.Range(chunkStart, chunkEnd).Text;
    } catch (_) {}

    var idx = -1;
    if (typeof chunkText === "string") {
      idx = chunkText.indexOf(expected);
      if (idx === -1 && expectedCr !== null) idx = chunkText.indexOf(expectedCr);
      if (idx === -1) {
        if (chunkEnd >= toPos) break;
        continue;
      }
      // Fast path when chunk text length matches document range span (no inline object shift inside chunk).
      if (chunkText.length === (chunkEnd - chunkStart)) {
        var fastStart = chunkStart + idx;
        var fastEnd = fastStart + expected.length;
        try {
          var ft = doc.Range(fastStart, fastEnd).Text;
          if (ft === expected || (expectedCr !== null && ft === expectedCr)) {
            return { start: fastStart, end: fastEnd };
          }
        } catch (_) {}
      }
    }

    var scanBegin = (typeof chunkText === "string" && idx >= 0 && chunkText.length <= (chunkEnd - chunkStart))
      ? (chunkStart + idx)
      : chunkStart;
    var maxDelta = (expected.indexOf("\n") !== -1 || expected.indexOf("\r") !== -1) ? 4 : 0;
    var scanLimit = Math.min(toPos - 1, chunkStart + CHUNK + overlap - minLen);
    for (var start = scanBegin; start <= scanLimit; start++) {
      for (var li = 0; li < lengths.length; li++) {
        var len = lengths[li];
        for (var delta = 0; delta <= maxDelta; delta++) {
          var end = start + len - delta;
          if (end < fromPos || end > toPos) continue;
          try {
            var rangeText = doc.Range(start, end).Text;
            if (rangeText === expected || (expectedCr !== null && rangeText === expectedCr)) {
              return { start: start, end: end };
            }
          } catch (_) {}
        }
      }
    }
    if (chunkEnd >= toPos) break;
  }
  return null;
}

function detectEnclosingLatexAtCursor(doc, selection, callback) {
  try {
    var para = selection && selection.Paragraphs ? selection.Paragraphs.Item(1) : null;
    if (!para || !para.Range) {
      callback(null, null);
      return;
    }
    var pStart = para.Range.Start;
    var pEnd = typeof para.Range.End === "number" ? para.Range.End : getDocEnd(doc);
    var curPos = selection.Start;
    var pText = para.Range.Text || "";
    var relPos = curPos - pStart;
    try {
      var beforeText = doc.Range(pStart, curPos).Text;
      if (typeof beforeText === "string") relPos = beforeText.length;
    } catch (_) {}
    if (!pText) {
      callback(null, null);
      return;
    }
    analyzeLatexRemote(pText, { mode: "caret", caret_utf16: relPos }, function (err, analysis) {
      if (err) {
        callback(err, null);
        return;
      }
      try {
        if (typeof analysis.enclosing_index !== "number" || !analysis.matches[analysis.enclosing_index]) {
          callback(null, null);
          return;
        }
        var found = analysis.matches[analysis.enclosing_index];
        var leftLen = relPos - found.utf16_start;
        var rightLen = found.utf16_end - relPos;
        var rStart = Math.max(pStart, curPos - leftLen);
        var rEnd = Math.min(pEnd, curPos + rightLen);
        try {
          if (doc.Range(rStart, rEnd).Text !== found.raw) {
            var resolved = findExactRangeInBounds(
              doc,
              Math.max(pStart, rStart - 8),
              Math.min(pEnd, rEnd + 8),
              found.raw
            );
            if (resolved) {
              rStart = resolved.start;
              rEnd = resolved.end;
            }
          }
        } catch (_) {}
        callback(null, {
          range: doc.Range(rStart, rEnd),
          start: rStart,
          end: rEnd,
          text: found.raw,
          latex: found.latex,
          strictlyInside: relPos > found.utf16_start && relPos < found.utf16_end
        });
      } catch (rangeErr) {
        wpsLog("ToggleLatex: auto-detection error: " + rangeErr);
        callback(String(rangeErr && rangeErr.message ? rangeErr.message : rangeErr), null);
      }
    });
  } catch (e) {
    wpsLog("ToggleLatex: auto-detection error: " + e);
    callback(String(e && e.message ? e.message : e), null);
  }
}

function findInsertedInlineShape(doc, range, insertPos) {
  var best = null;
  var bestDiff = 999999;
  for (var c = 0; c < 3; c++) {
    var owner = c === 0 ? range : doc;
    var shapes;
    var count;
    try {
      if (c === 2) owner = doc && doc.Content;
      shapes = owner && owner.InlineShapes;
      count = shapes && shapes.Count;
    } catch (_) {
      continue;
    }
    if (!count) continue;
    // Binary search large sorted document collections to avoid O(N^2) COM walks.
    if (count > 16) {
      var lo = 1;
      var hi = count;
      var monotonic = true;
      var prevProbe = -1;
      while (lo <= hi) {
        var mid = (lo + hi) >> 1;
        var midItem = shapes.Item(mid);
        var midRange = midItem && midItem.Range;
        var midStart = midRange && midRange.Start;
        if (typeof midStart !== "number") {
          monotonic = false;
          break;
        }
        if (prevProbe !== -1 && midStart < 0) monotonic = false;
        prevProbe = midStart;
        var midDiff = midStart - insertPos;
        if (midDiff >= 0 && midDiff <= 5 && midDiff < bestDiff) {
          bestDiff = midDiff;
          best = { shape: midItem, range: midRange, start: midStart };
          if (midDiff === 0) return best;
        }
        if (midStart < insertPos) {
          lo = mid + 1;
        } else {
          hi = mid - 1;
        }
      }
      if (best) {
        var winStart = Math.max(1, lo - 3);
        var winEnd = Math.min(count, lo + 3);
        for (var wi = winStart; wi <= winEnd; wi++) {
          var wCand = shapes.Item(wi);
          var wRange = wCand && wCand.Range;
          var wStart = wRange && wRange.Start;
          if (typeof wStart !== "number") continue;
          var wDiff = wStart - insertPos;
          if (wDiff >= 0 && wDiff <= 5 && wDiff < bestDiff) {
            bestDiff = wDiff;
            best = { shape: wCand, range: wRange, start: wStart };
            if (wDiff === 0) return best;
          }
        }
        return best;
      }
      if (monotonic) {
        var nStart = Math.max(1, lo - 3);
        var nEnd = Math.min(count, lo + 3);
        for (var ni = nStart; ni <= nEnd; ni++) {
          var nCand = shapes.Item(ni);
          var nRange = nCand && nCand.Range;
          var candidateStart = nRange && nRange.Start;
          if (typeof candidateStart !== "number") continue;
          var nDiff = candidateStart - insertPos;
          if (nDiff >= 0 && nDiff <= 5 && nDiff < bestDiff) {
            bestDiff = nDiff;
            best = { shape: nCand, range: nRange, start: candidateStart };
            if (nDiff === 0) return best;
          }
        }
        if (best) return best;
      }
    }
    for (var index = 1; index <= count; index++) {
      var candidate = shapes.Item(index);
      var candidateRange = candidate && candidate.Range;
      var start = candidateRange && candidateRange.Start;
      if (typeof start !== "number") continue;
      var diff = start - insertPos;
      if (diff >= 0 && diff <= 5 && diff < bestDiff) {
        bestDiff = diff;
        best = { shape: candidate, range: candidateRange, start: start };
        if (diff === 0) return best;
      }
    }
    if (best) return best;
  }
  return null;
}

function moveCursorAfterRange(doc, cursorTarget) {
  try {
    var app = typeof wps !== "undefined" ? wps.Application : null;
    var endRange = doc.Range(cursorTarget, cursorTarget);
    endRange.Select();
    var curSel = app ? app.Selection : null;
    if (curSel) {
      if (curSel.Font) {
        curSel.Font.Position = 0;
        curSel.Font.Subscript = false;
        curSel.Font.Superscript = false;
      }
    }
  } catch (_) {}
}

function refreshToggleScreen(doc, updateFields) {
  function redraw() {
    try {
      if (!toggleDocumentIsCurrent(doc)) return;
      var app = wps.Application;
      if (updateFields && doc.Fields && doc.Fields.Count > 1) {
        var toggledFieldCodes = false;
        try {
          var win = app && app.ActiveWindow;
          var view = win && win.View;
          if (view && typeof view.ShowFieldCodes === "boolean") {
            var pane = win.ActivePane;
            var vp = pane && typeof pane.VerticalPercentScrolled === "number" ? pane.VerticalPercentScrolled : null;
            var sel = app.Selection;
            var selStart = sel && typeof sel.Start === "number" ? sel.Start : null;
            var selEnd = sel && typeof sel.End === "number" ? sel.End : null;
            var prevUpdating = app.ScreenUpdating;
            var prevFieldCodes = view.ShowFieldCodes;
            try {
              app.ScreenUpdating = false;
              view.ShowFieldCodes = !prevFieldCodes;
              view.ShowFieldCodes = prevFieldCodes;
              toggledFieldCodes = true;
            } finally {
              try {
                if (view.ShowFieldCodes !== prevFieldCodes) view.ShowFieldCodes = prevFieldCodes;
              } catch (_) {}
              if (toggledFieldCodes) {
                try {
                  if (selStart !== null && selEnd !== null && app.Selection &&
                      (app.Selection.Start !== selStart || app.Selection.End !== selEnd)) {
                    doc.Range(selStart, selEnd).Select();
                  }
                } catch (_) {}
                try {
                  if (vp !== null && pane && pane.VerticalPercentScrolled !== vp) {
                    pane.VerticalPercentScrolled = vp;
                  }
                } catch (_) {}
              }
              try {
                if (typeof prevUpdating === "boolean") app.ScreenUpdating = prevUpdating;
              } catch (_) {}
            }
          }
        } catch (_) {}
        if (!toggledFieldCodes && typeof doc.Fields.Update === "function") {
          try { doc.Fields.Update(); } catch (_) {}
        }
      }
      if (app && typeof app.ScreenRefresh === "function") app.ScreenRefresh();
    } catch (_) {}
  }

  // Let Writer finish the import and dismiss the progress UI before painting.
  if (typeof setTimeout === "function") setTimeout(redraw, 0);
  else redraw();
}

function resetToggleCaretFormatting(doc) {
  try {
    if (!toggleDocumentIsCurrent(doc)) return;
    var selection = wps.Application.Selection;
    if (!selection || typeof selection.Start !== "number" || selection.Start !== selection.End) return;
    if (selection.Font) {
      selection.Font.Position = 0;
      selection.Font.Subscript = false;
      selection.Font.Superscript = false;
    }
  } catch (_) {}
}

function restoreDeletedLatex(doc, insertPos, replaced, originalEnd, suffix, source) {
  if (typeof suffix !== "string" || source.length !== replaced || /[\r\n]/.test(source)) return;
  try {
    if (getDocEnd(doc) === originalEnd - replaced &&
        (!suffix || doc.Range(insertPos, insertPos + suffix.length).Text === suffix)) {
      doc.Range(insertPos, insertPos).Text = source;
    }
  } catch (_) {}
}

function formatMathTypePackageForWps(xml, data, fontPt) {
  if (!isValidFontSizePt(fontPt) ||
      !isFinite(data.depth_pt) || !isFinite(data.width_pt) || !isFinite(data.height_pt)) return null;
  var width = Math.round(data.width_pt * 20);
  var height = Math.round(data.height_pt * 20);
  if (width <= 0 || height <= 0) return null;

  // Other Flat OPC layouts use the normal WPS formatting path.
  var run = /<w:r>(?:<w:rPr><w:position w:val="-?\d+"\s*\/><\/w:rPr>)?(?=<w:object[ >])/;
  var object = /<w:object w:dxaOrig="\d+" w:dyaOrig="\d+">/;
  var shape = /<v:shape (id="[^"]+" type="#_x0000_t75") style="width:[^"]+" o:ole="">/;
  if (!run.test(xml) || !object.test(xml) || !shape.test(xml)) return null;

  // Match Word's make_object_run: store the renderer depth in half-points.
  var positionHalfPoints = -Math.round(Number(data.depth_pt) * 2);
  return xml.replace(run, '<w:r><w:rPr><w:position w:val="' + positionHalfPoints + '"/></w:rPr>')
    .replace(object, '<w:object w:dxaOrig="' + width + '" w:dyaOrig="' + height + '">')
    .replace(shape, '<v:shape $1 style="width:' + (width / 20) + 'pt;height:' + (height / 20) +
      'pt" alt="EqnTide equation" o:ole="">');
}

// Only inspect the object run; a prose reset run is not equation placement.
function hasMathTypePackagePosition(xml) {
  var objectRun = /<w:r(?:\s[^>]*)?>\s*<w:rPr(?:\s[^>]*)?>((?:(?!<\/w:rPr>)[\s\S])*)<\/w:rPr>\s*<w:object[ >]/.exec(xml);
  return !!objectRun && /<w:position\b[^>]*\bw:val=["']-?\d+["']/.test(objectRun[1]);
}

// Persist host prose formatting on the generated object run, so caret re-entry
// inherits it from the document instead of reverting to the default style.
function persistMathTypeContinuation(xml, snapshot) {
  if (!snapshot || Object.keys(snapshot).length === 0) return xml;
  function escapeAttribute(value) {
    return String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;")
      .replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }
  return xml.replace(/(<w:r(?:\s[^>]*)?>)\s*(?:<w:rPr(?:\s[^>]*)?>((?:(?!<\/w:rPr>)[\s\S])*)<\/w:rPr>\s*)?(?=<w:object[ >])/g,
    function (_match, runTag, properties) {
      var content = properties || "";
      function setProperty(name, value) {
        var existing = new RegExp("<w:" + name + "(?:\\s[^>]*?)?(?:/\\s*>|>[\\s\\S]*?</w:" + name + ">)", "g");
        content = content.replace(existing, "");
        content += "<w:" + name + " w:val=\"" + value + "\"/>";
      }
      if (snapshot.Name) {
        content = content.replace(/<w:rFonts\b[^>]*(?:\/>|>[\s\S]*?<\/w:rFonts>)/g, "");
        var name = escapeAttribute(snapshot.Name);
        content = '<w:rFonts w:ascii="' + name + '" w:hAnsi="' + name +
          '" w:eastAsia="' + name + '" w:cs="' + name + '"/>' + content;
      }
      if (isValidFontSizePt(snapshot.Size)) {
        setProperty("sz", Math.round(snapshot.Size * 2));
        setProperty("szCs", Math.round(snapshot.Size * 2));
      }
      ["Bold", "Italic"].forEach(function (property) {
        if (Object.prototype.hasOwnProperty.call(snapshot, property)) {
          var tag = property === "Bold" ? "b" : "i";
          setProperty(tag, snapshot[property] ? "1" : "0");
          setProperty(tag + "Cs", snapshot[property] ? "1" : "0");
        }
      });
      var leading = "";
      ["rFonts", "b", "bCs", "i", "iCs"].forEach(function (property) {
        var tag = new RegExp("<w:" + property + "\\b[^>]*?(?:/>|>[\\s\\S]*?</w:" + property + ">)");
        var match = content.match(tag);
        if (match) {
          leading += match[0];
          content = content.replace(match[0], "");
        }
      });
      return runTag + "<w:rPr>" + leading + content + "</w:rPr>";
    });
}

function insertMathTypeAtDocRange(doc, targetRange, waitData, shouldMoveCursor, batch, continuationFont) {
  continuationFont = continuationFont || (batch && batch.continuationFont) ||
    continuationFontForRange(targetRange, false);
  var packageXml = waitData && (waitData.flat_opc || waitData.result);
  if (!doc || !targetRange || !packageXml || !/ProgID=["']Equation\./i.test(packageXml)) return null;

  var timings = batch && batch.timings;
  var replacementStarted = timings ? batchNow() : 0;
  var formattedPackage = batch && batch.direct ? formatMathTypePackageForWps(packageXml, waitData, batch.fontPt) : null;
  if (formattedPackage) packageXml = formattedPackage;
  packageXml = persistMathTypeContinuation(packageXml, continuationFont);
  var usePackagePosition = hasMathTypePackagePosition(packageXml);
  var insertPos = targetRange.Start;
  var targetEnd = trimTrailingBreaks(doc, insertPos, targetRange.End);
  if (targetEnd !== targetRange.End) {
    targetRange = doc.Range(insertPos, targetEnd);
  }

  var replaced = targetEnd - insertPos;
  var originalEnd = batch ? batch.documentEnd : getDocEnd(doc);
  var origLeadingBreaks = countLeadingBreaks(doc, targetEnd, originalEnd, 2);
  var suffix = targetEnd < originalEnd
    ? doc.Range(targetEnd, Math.min(targetEnd + 32, originalEnd)).Text
    : "";

  var insertionRange = targetRange;
  if (batch && batch.collapsedImport) {
    // On Linux keep a partial selection's XML import at a single insertion point.
    targetRange.Delete();
    if (getDocEnd(doc) !== originalEnd - replaced) {
      throw new Error("WPS could not remove the selected LaTeX before insertion.");
    }
    insertionRange = doc.Range(insertPos, insertPos);
  } else if (!(batch && batch.direct) && replaced > 0 && typeof targetRange.Delete === "function") {
    try {
      targetRange.Delete();
      insertionRange = doc.Range(insertPos, insertPos);
    } catch (delErr) {
      wpsLog("insertMathTypeAtDocRange: pre-delete fallback to direct InsertXML: " + delErr);
      insertionRange = targetRange;
    }
  }

  try {
    insertionRange.InsertXML(packageXml);
  } catch (xmlErr) {
    if (batch) restoreDeletedLatex(doc, insertPos, replaced, originalEnd, suffix, batch.source);
    wpsLog("insertMathTypeAtDocRange: InsertXML failed: " + xmlErr);
    throw xmlErr;
  } finally {
    if (timings) timings.replacementMs += batchNow() - replacementStarted;
  }

  var newEnd = getDocEnd(doc);
  if (batch && batch.collapsedImport && newEnd === originalEnd - replaced) {
    restoreDeletedLatex(doc, insertPos, replaced, originalEnd, suffix, batch.source);
    throw new Error("WPS did not insert the MathType object.");
  }
  if (batch && batch.direct && newEnd === originalEnd &&
      doc.Range(insertPos, targetEnd).Text === batch.source) return null;
  var insertedEnd = insertPos + newEnd - originalEnd + replaced;
  if (insertedEnd > newEnd) insertedEnd = newEnd;
  var removedImportedBreak = false;
  if (insertedEnd > insertPos && insertedEnd <= newEnd &&
      typeof suffix === "string" &&
      doc.Range(insertedEnd, Math.min(insertedEnd + suffix.length, newEnd)).Text === suffix) {
    for (var breaks = 0; breaks < 2 && insertedEnd > insertPos; breaks++) {
      var trailing = doc.Range(insertedEnd - 1, insertedEnd);
      if (trailing.Text !== "\r" && trailing.Text !== "\n") break;
      trailing.Delete();
      removedImportedBreak = true;
      insertedEnd--;
    }
  }
  if (removedImportedBreak) newEnd = getDocEnd(doc);
  if (insertedEnd < insertPos) insertedEnd = insertPos;
  if (insertedEnd > newEnd) insertedEnd = newEnd;

  var range = doc.Range(insertPos, insertedEnd);
  var lookupStarted = timings ? batchNow() : 0;
  var located;
  try {
    located = findInsertedInlineShape(doc, range, insertPos);
  } finally {
    if (timings) timings.lookupMs += batchNow() - lookupStarted;
  }
  if (!located) {
    if (timings) {
      timings.missingShapes++;
    } else {
      wpsLog("insertMathTypeAtDocRange: InsertXML succeeded at pos=" + insertPos +
        " (insertedEnd=" + insertedEnd + "), but no matching InlineShape was exposed for baseline formatting");
    }
    if (shouldMoveCursor) moveCursorAfterRange(doc, insertedEnd);
    return { inserted: true, shape: null };
  }
  var pic = located.shape;
  var formattingStarted = timings ? batchNow() : 0;
  if (!formattedPackage) {
    try { pic.AlternativeText = "EqnTide equation"; } catch (_) {}
  }

  try {
    if (!formattedPackage) {
      if (typeof waitData.width_pt === "number" && waitData.width_pt > 0) pic.Width = waitData.width_pt;
      if (typeof waitData.height_pt === "number" && waitData.height_pt > 0) pic.Height = waitData.height_pt;
    }

    var pictureRange = located.range;
    var pictureEnd = pictureRange.End;
    var actualStart = located.start;
    var shapeEnd = typeof pictureEnd === "number" && pictureEnd > actualStart ? pictureEnd : actualStart + 1;

    // Strip any extra paragraph break left immediately after shapeEnd by InsertXML
    // (for instance when suffix matching failed due to an adjacent OLE object).
    var curTrailingBreaks = countLeadingBreaks(doc, shapeEnd, newEnd, origLeadingBreaks + 2);
    var extraBreaks = curTrailingBreaks - origLeadingBreaks;
    for (var eb = 0; eb < extraBreaks; eb++) {
      try {
        doc.Range(shapeEnd, shapeEnd + 1).Delete();
      } catch (_) {
        break;
      }
    }

    // Set baseline position on the inserted shape range
    var shapeRange = doc.Range(actualStart, shapeEnd);
    // Preserve the shared Word XML position; the host API can lose half-points.
    if (!usePackagePosition) {
      var depthPt = (typeof waitData.depth_pt === "number") ? waitData.depth_pt : 0;
      // Match Word's half-point position without a host-specific offset.
      var pos = -Math.round(depthPt * 2) / 2;
      var shapeFont = shapeRange && shapeRange.Font;
      if (shapeFont) {
        shapeFont.Position = pos;
        if (!timings) wpsLog("insertMathTypeAtDocRange: set baseline Font.Position=" + pos + " on shapeRange [" + actualStart + ".." + shapeEnd + "] (depthPt=" + depthPt + ")");
      }
      try {
        var pictureFont = pictureRange && pictureRange.Font;
        if (pictureFont && (!timings || pictureFont.Position !== pos)) pictureFont.Position = pos;
      } catch (_) {}
    }

    // Sanitize paragraph mark
    try {
      var para = shapeRange.Paragraphs.Item(1);
      if (para && para.Range) {
        var pEnd = para.Range.End;
        if (pEnd > shapeEnd) {
          var pMark = doc.Range(pEnd - 1, pEnd);
          var markText = pMark && pMark.Text;
          var markFont = (markText === "\r" || markText === "\n") ? pMark.Font : null;
          if (markFont) {
            if (!timings || markFont.Position !== 0) markFont.Position = 0;
            if (!timings || markFont.Subscript) markFont.Subscript = false;
            if (!timings || markFont.Superscript) markFont.Superscript = false;
          }
        }
        // Fix plain text immediately following shape if it leaked negative position
        if (shapeEnd < pEnd - 1) {
          var nextChar = doc.Range(shapeEnd, shapeEnd + 1);
          var isNextShape = (nextChar.InlineShapes && nextChar.InlineShapes.Count > 0) ||
                            (nextChar.OMaths && nextChar.OMaths.Count > 0);
          if (!isNextShape && nextChar.Font && nextChar.Font.Position !== 0) {
            nextChar.Font.Position = 0;
            nextChar.Font.Subscript = false;
            nextChar.Font.Superscript = false;
          }
        }
      }
    } catch (_) {}

    if (shouldMoveCursor) {
      moveCursorAfterRange(doc, shapeEnd);
    }

    return pic;
  } catch (err) {
    wpsLog("insertMathTypeAtDocRange: formatting error: " + err);
    return pic;
  } finally {
    if (timings) timings.formattingMs += batchNow() - formattingStarted;
  }
}

function extractMetafileMtef(bytes) {
  if (!bytes || typeof bytes !== "string") return null;
  // Both supported metafile formats carry MTEF in an AppsMFCC comment.
  function uint16(offset) {
    return bytes.charCodeAt(offset) + bytes.charCodeAt(offset + 1) * 256;
  }
  function uint32(offset) {
    return uint16(offset) + uint16(offset + 2) * 65536;
  }
  function extractPayload(comment) {
    var signature = comment.indexOf("AppsMFCC");
    if (signature < 0) return null;
    var payload = comment.slice(signature + 18);
    var vendor = "Design Science, Inc.\x00";
    if (payload.indexOf(vendor) === 0) payload = payload.slice(vendor.length);
    var version = payload.charCodeAt(0);
    return (version === 3 || version === 5) ? payload : null;
  }

  if (bytes.length >= 88 && uint32(0) === 1 && bytes.slice(40, 44) === " EMF") {
    for (var pos = uint32(4); pos >= 88 && pos + 8 <= bytes.length;) {
      var kind = uint32(pos);
      var size = uint32(pos + 4);
      if (size < 8 || size % 4 || pos + size > bytes.length || kind === 14) break;
      if (kind === 70 && size >= 12) {
        var emfMtef = extractPayload(bytes.slice(pos + 12, Math.min(pos + size, pos + 12 + uint32(pos + 8))));
        if (emfMtef) return emfMtef;
      }
      pos += size;
    }
    return null;
  }

  var header = bytes.slice(0, 4) === "\xd7\xcd\xc6\x9a" ? 22 : 0;
  if (header + 18 > bytes.length || uint16(header + 2) !== 9) return null;
  for (var offset = header + 18; offset + 6 <= bytes.length;) {
    var recordSize = uint32(offset) * 2;
    if (recordSize < 6 || offset + recordSize > bytes.length) break;
    if (uint16(offset + 4) === 0x0626 && recordSize >= 10 && uint16(offset + 6) === 15) {
      var comment = bytes.slice(offset + 10, Math.min(offset + recordSize, offset + 10 + uint16(offset + 8)));
      if (comment.indexOf("AppsMFCC") === 0) {
        var wmfMtef = extractPayload(comment);
        if (wmfMtef) return wmfMtef;
      }
    }
    offset += recordSize;
  }
  return null;
}

function hasMathTypePreview(binaryData) {
  if (!binaryData || typeof atob !== "function") return false;
  var bytes;
  try { bytes = atob(binaryData.textContent.replace(/\s/g, "")); } catch (_) { return false; }
  return !!extractMetafileMtef(bytes);
}

function extractOleSignature(bytes) {
  if (!bytes || bytes.length < 512 || bytes.slice(0, 8) !== "\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
    return null;
  }
  function u16(buf, off) {
    return buf.charCodeAt(off) + buf.charCodeAt(off + 1) * 256;
  }
  function u32(buf, off) {
    return (buf.charCodeAt(off) + buf.charCodeAt(off + 1) * 256 +
      buf.charCodeAt(off + 2) * 65536 + buf.charCodeAt(off + 3) * 16777216) >>> 0;
  }
  var sectorShift = u16(bytes, 30);
  var miniShift = u16(bytes, 32);
  if (sectorShift < 7 || sectorShift > 16 || miniShift < 4 || miniShift > sectorShift) return null;
  var sectorSize = 1 << sectorShift;
  var miniSectorSize = 1 << miniShift;
  var firstDirSect = u32(bytes, 48);
  var miniCutoff = u32(bytes, 56);
  if (miniCutoff > 65536) return null;
  var firstMiniFatSect = u32(bytes, 60);
  var numMiniFatSects = u32(bytes, 64);
  var firstDifatSect = u32(bytes, 68);
  var numDifatSects = u32(bytes, 72);
  var DIFSECT = 0xFFFFFFFC;
  var ENDOFCHAIN = 0xFFFFFFFE;

  function readSector(sect) {
    var off = (sect + 1) * sectorSize;
    if (off < 0 || off + sectorSize > bytes.length) return null;
    return bytes.slice(off, off + sectorSize);
  }

  var fatSects = [];
  for (var i = 0; i < 109; i++) {
    var sect = u32(bytes, 76 + i * 4);
    if (sect < DIFSECT) fatSects.push(sect);
  }
  var difatSect = firstDifatSect;
  var maxDifat = Math.min(numDifatSects, Math.floor(bytes.length / sectorSize) + 1);
  var visitedDifat = Object.create(null);
  for (var di = 0; di < maxDifat && difatSect < DIFSECT && !visitedDifat[difatSect]; di++) {
    visitedDifat[difatSect] = true;
    var dSec = readSector(difatSect);
    if (!dSec) break;
    var dEntries = sectorSize >> 2;
    for (var j = 0; j < dEntries - 1; j++) {
      var fs = u32(dSec, j * 4);
      if (fs < DIFSECT) fatSects.push(fs);
    }
    difatSect = u32(dSec, (dEntries - 1) * 4);
  }

  var fat = [];
  for (var fi = 0; fi < fatSects.length; fi++) {
    var fSec = readSector(fatSects[fi]);
    if (!fSec) continue;
    for (var fo = 0; fo < sectorSize; fo += 4) fat.push(u32(fSec, fo));
  }
  if (!fat.length) return null;

  function readChain(startSect, maxBytes) {
    var chunks = [];
    var totalLen = 0;
    var cur = startSect;
    var limit = Math.min(fat.length, Math.floor(bytes.length / sectorSize) + 1);
    var visited = Object.create(null);
    for (var step = 0; cur < DIFSECT && step < limit && !visited[cur]; step++) {
      visited[cur] = true;
      var sec = readSector(cur);
      if (!sec) break;
      chunks.push(sec);
      totalLen += sec.length;
      if (maxBytes !== null && totalLen >= maxBytes) break;
      cur = cur < fat.length ? fat[cur] : ENDOFCHAIN;
    }
    var joined = chunks.join("");
    return (maxBytes !== null && joined.length > maxBytes) ? joined.slice(0, maxBytes) : joined;
  }

  var dirBytes = readChain(firstDirSect, bytes.length);
  if (dirBytes.length < 128) return null;
  var rootEntry = null;
  var streams = [];
  for (var off = 0; off + 128 <= dirBytes.length; off += 128) {
    var nameLen = u16(dirBytes, off + 64);
    var entryType = dirBytes.charCodeAt(off + 66);
    if (entryType === 0 || nameLen < 2 || nameLen > 64) continue;
    var u16Count = (nameLen >> 1) - 1;
    var nameChars = [];
    for (var ci = 0; ci < u16Count; ci++) {
      var ch = u16(dirBytes, off + ci * 2);
      if (ch === 0) break;
      nameChars.push(String.fromCharCode(ch));
    }
    var item = {
      name: nameChars.join(""),
      entryType: entryType,
      startSect: u32(dirBytes, off + 116),
      size: Math.min(u32(dirBytes, off + 120), bytes.length)
    };
    if (entryType === 5 && !rootEntry) rootEntry = item;
    else if (entryType === 2) streams.push(item);
  }
  if (!streams.length) return null;

  var miniStream = null;
  var miniFat = null;
  function readStreamBytes(entry) {
    if (entry.size === 0) return "";
    if (entry.size >= miniCutoff) return readChain(entry.startSect, entry.size);
    if (!rootEntry || firstMiniFatSect >= DIFSECT || numMiniFatSects === 0) return null;
    if (miniStream === null) {
      miniStream = readChain(rootEntry.startSect, rootEntry.size);
      var mfBytes = readChain(firstMiniFatSect, numMiniFatSects * sectorSize);
      miniFat = [];
      for (var mo = 0; mo + 4 <= mfBytes.length; mo += 4) miniFat.push(u32(mfBytes, mo));
    }
    var out = [];
    var collected = 0;
    var cur = entry.startSect;
    var maxSteps = Math.min(miniFat.length, Math.floor(miniStream.length / miniSectorSize) + 2);
    var visited = Object.create(null);
    for (var s = 0; cur < DIFSECT && s < maxSteps && collected < entry.size && !visited[cur]; s++) {
      visited[cur] = true;
      var mOff = cur * miniSectorSize;
      if (mOff >= miniStream.length) break;
      var piece = miniStream.slice(mOff, Math.min(miniStream.length, mOff + miniSectorSize));
      out.push(piece);
      collected += piece.length;
      cur = cur < miniFat.length ? miniFat[cur] : ENDOFCHAIN;
    }
    var raw = out.join("");
    return raw.length > entry.size ? raw.slice(0, entry.size) : raw;
  }

  var mtefNames = ["equation native", "equationnative", "equation"];
  for (var mi = 0; mi < mtefNames.length; mi++) {
    for (var si = 0; si < streams.length; si++) {
      if (streams[si].name.toLowerCase() === mtefNames[mi]) {
        var rawMtef = readStreamBytes(streams[si]);
        if (rawMtef && rawMtef.length >= 28) {
          var cbHdr = u16(rawMtef, 0);
          var cbObj = u32(rawMtef, 8);
          var payload = null;
          if (cbHdr === 28) {
            var avail = rawMtef.length - 28;
            payload = (cbObj > 0 && cbObj <= avail) ? rawMtef.slice(28, 28 + cbObj) : rawMtef.slice(28);
          } else {
            var v0 = rawMtef.charCodeAt(0);
            if (v0 === 3 || v0 === 5) payload = rawMtef;
          }
          if (payload) return { kind: "mtef", sig: "mtef:" + hashToggleSource(payload) };
        }
      }
    }
  }

  var streamSigs = [];
  for (var k = 0; k < streams.length; k++) {
    var content = readStreamBytes(streams[k]);
    if (content === null) return null;
    streamSigs.push(streams[k].name.toLowerCase() + ":" + hashToggleSource(content));
  }
  return { kind: "cfb", sig: "cfb:" + streamSigs.sort().join(",") };
}

function hasBatchEquationInXml(xml) {
  if (!xml) return false;
  var tree;
  try { tree = new DOMParser().parseFromString(xml, "application/xml"); } catch (_) { return false; }
  if (!tree.documentElement || tree.getElementsByTagName("parsererror").length) return false;

  var nsRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
  var nsPkg = tree.documentElement.namespaceURI;
  var parts = Object.create(null);
  var candidate = tree.documentElement;
  if (candidate.localName === "package") {
    var nodes = candidate.getElementsByTagNameNS(nsPkg, "part");
    for (var i = 0; i < nodes.length; i++) {
      var name = nodes[i].getAttributeNS(nsPkg, "name").replace(/^\//, "");
      parts[name] = nodes[i];
    }
    candidate = parts["word/document.xml"];
    if (!candidate) return false;
  }

  var nsMath = "http://schemas.openxmlformats.org/officeDocument/2006/math";
  if (candidate.getElementsByTagNameNS(nsMath, "oMath").length ||
      (candidate.localName === "oMath" && candidate.namespaceURI === nsMath)) {
    return true;
  }

  var oleObjects = candidate.getElementsByTagNameNS("urn:schemas-microsoft-com:office:office", "OLEObject");
  for (var j = 0; j < oleObjects.length; j++) {
    if (/^(?:equation\.|mathtype)/i.test(oleObjects[j].getAttribute("ProgID"))) return true;
  }

  var relationshipPart = parts["word/_rels/document.xml.rels"];
  if (!relationshipPart) return false;
  var imageIds = Object.create(null);
  var blips = candidate.getElementsByTagNameNS("http://schemas.openxmlformats.org/drawingml/2006/main", "blip");
  for (var k = 0; k < blips.length; k++) imageIds[blips[k].getAttributeNS(nsRel, "embed")] = true;
  var images = candidate.getElementsByTagNameNS("urn:schemas-microsoft-com:vml", "imagedata");
  for (var l = 0; l < images.length; l++) imageIds[images[l].getAttributeNS(nsRel, "id")] = true;

  var relationships = relationshipPart.getElementsByTagNameNS("http://schemas.openxmlformats.org/package/2006/relationships", "Relationship");
  for (var m = 0; m < relationships.length; m++) {
    var relationship = relationships[m];
    var id = relationship.getAttribute("Id");
    if (!id || !imageIds[id] || relationship.getAttribute("TargetMode") === "External" ||
        relationship.getAttribute("Type") !== nsRel + "/image") continue;
    var target = relationship.getAttribute("Target");
    // OPC relationship targets are resolved relative to the source document part.
    var segments = (target.charAt(0) === "/" ? target : "/word/" + target).split("/");
    var path = [];
    for (var n = 0; n < segments.length; n++) {
      if (segments[n] === "..") path.pop();
      else if (segments[n] && segments[n] !== ".") path.push(segments[n]);
    }
    var imagePart = parts[path.join("/")];
    if (imagePart && hasMathTypePreview(imagePart.getElementsByTagNameNS(nsPkg, "binaryData")[0])) return true;
  }
  return false;
}

/**
 * Scan a range for native OMath equation targets only (without touching InlineShapes).
 */
function findOmmlTargetsInRange(range) {
  var list = [];
  if (!range) return list;
  try {
    var omaths = range.OMaths;
    if ((!omaths || omaths.Count === 0) && wps.Application && wps.Application.Selection && wps.Application.Selection.OMaths) {
      omaths = wps.Application.Selection.OMaths;
    }
    if (omaths && omaths.Count > 0) {
      for (var j = 1; j <= omaths.Count; j++) {
        var omath = omaths.Item(j);
        if (!omath || !omath.Range) continue;
        try {
          var isDisp = false;
          try { isDisp = (omath.ParentOMathPara !== null && typeof omath.ParentOMathPara !== "undefined"); } catch (_) {}
          list.push({
            start: omath.Range.Start,
            end: omath.Range.End,
            sourceObject: omath,
            isDisplay: isDisp,
            isOmml: true
          });
        } catch (_) {}
      }
    }
  } catch (e) {
    wpsLog("findOmmlTargetsInRange error: " + e);
  }
  return list;
}

/**
 * Scan a range for all equation targets (InlineShapes with MathType/OMML XML and native OMaths).
 * Returns lightweight target metadata sorted by start ascending.
 */
function findAllEquationTargetsInRange(range, doc) {
  var list = [];
  if (!range) return list;

  function processShape(shape) {
    if (!shape || !shape.Range) return;
    try {
      var cls = quickClassifyShape(shape);
      if (cls < 0) return;
      var sXml = "";
      if (cls === 0) {
        try { sXml = shape.Range.WordOpenXML || ""; } catch (_) {}
      }
      if (cls === 1 || hasBatchEquationInXml(sXml)) {
        var sourceRange = shape.Range;
        var sStart = sourceRange.Start;
        var sEnd = sourceRange.End;
        list.push({
          start: sStart,
          end: Math.min(sEnd, sStart + 1),
          sourceEnd: sEnd,
          sourceObject: shape,
          isDisplay: false,
          isOmml: false
        });
      }
    } catch (_) {}
  }

  // 1. Shapes from range.InlineShapes or selection.InlineShapes
  try {
    var shapes = range.InlineShapes;
    if ((!shapes || shapes.Count === 0) && wps.Application && wps.Application.Selection && wps.Application.Selection.InlineShapes) {
      shapes = wps.Application.Selection.InlineShapes;
    }
    if (shapes && shapes.Count > 0) {
      for (var i = 1; i <= shapes.Count; i++) {
        processShape(shapes.Item(i));
      }
    }
  } catch (e) {
    wpsLog("findAllEquationTargetsInRange InlineShapes error: " + e);
  }

  // 2. OMaths from range.OMaths or selection.OMaths
  var omList = findOmmlTargetsInRange(range);
  for (var j = 0; j < omList.length; j++) {
    list.push(omList[j]);
  }

  // Sort ascending by start offset
  list.sort(function (a, b) { return a.start - b.start; });

  // Filter out duplicates (if any item shares the exact start offset)
  var uniqueList = [];
  for (var k = 0; k < list.length; k++) {
    if (k === 0 || list[k].start >= uniqueList[uniqueList.length - 1].end) {
      uniqueList.push(list[k]);
    }
  }

  return uniqueList;
}

var BATCH_DOM_CHUNK_SIZE = 10;
var g_latexBatchActive = false;
var g_latexBatchMutating = false;
var g_toggleDocumentChanged = false;

function batchNow() {
  return typeof performance !== "undefined" && typeof performance.now === "function"
    ? performance.now() : Date.now();
}

/** Apply one chunk's results progressively in small DOM slices with UI yields. */
function applyChunkProgressively(entries, applyEntry, onProgress, onDone) {
  var index = 0;
  function drainSlice() {
    try {
      var end = Math.min(entries.length, index + BATCH_DOM_CHUNK_SIZE);
      while (index < end) {
        var err = applyEntry(entries[index]);
        if (err) {
          onDone(err);
          return;
        }
        index++;
      }
      onProgress(index);
      if (index >= entries.length) {
        onDone(null);
      } else if (typeof setTimeout === "function") {
        setTimeout(drainSlice, 0);
      } else {
        drainSlice();
      }
    } catch (error) {
      onDone(String(error && error.message ? error.message : error));
    }
  }
  drainSlice();
}

// WPS can reassign part and relationship IDs when a neighboring range is
// replaced. Compare the equation data instead of the serialized package.
function toggleSourceSignature(xml, isOmml) {
  var parts = /<(?:[\w.-]+:)?part\b([^>]*)>([\s\S]*?)<\/(?:[\w.-]+:)?part\s*>/gi;
  var oleMtef = [];
  var embedded = [];
  var mediaMtef = [];
  var media = [];
  var part;
  while ((part = parts.exec(xml))) {
    var name = /\b(?:[\w.-]+:)?name=["']\/?word\/(embeddings|media)\//i.exec(part[1]);
    if (!name) continue;
    var binMatch = /<(?:[\w.-]+:)?binaryData\b[^>]*>([\s\S]*?)<\/(?:[\w.-]+:)?binaryData\s*>/i.exec(part[2]);
    if (!binMatch) continue;
    var cleanB64 = binMatch[1].replace(/\s/g, "");
    if (name[1].toLowerCase() === "embeddings") {
      var oleInfo = null;
      if (typeof atob === "function") {
        try { oleInfo = extractOleSignature(atob(cleanB64)); } catch (_) {}
      }
      if (oleInfo && oleInfo.kind === "mtef") oleMtef.push(oleInfo.sig);
      else embedded.push(oleInfo ? oleInfo.sig : hashToggleSource(cleanB64));
    } else {
      var metaMtef = null;
      if (typeof atob === "function") {
        try { metaMtef = extractMetafileMtef(atob(cleanB64)); } catch (_) {}
      }
      if (metaMtef) mediaMtef.push("mtef:" + hashToggleSource(metaMtef));
      media.push(hashToggleSource(cleanB64));
    }
  }
  if (!isOmml && oleMtef.length && !embedded.length) return oleMtef.sort().join(",");
  if (!isOmml && (oleMtef.length || embedded.length)) {
    return "ole:" + oleMtef.concat(embedded).sort().join(",");
  }
  var math = xml.match(/<(?:[\w.-]+:)?oMath(?=[\s/>])(?:[^>]*\/>|[\s\S]*?<\/(?:[\w.-]+:)?oMath\s*>)/g);
  if (math) {
    return "omml:" + hashToggleSource(math.join("").replace(/\s+(?:xmlns(?::[\w.-]+)?|[\w.-]+:rsid[\w.-]*)=["'][^"']*["']/g, ""));
  }
  if (!isOmml && mediaMtef.length) return mediaMtef.sort().join(",");
  if (!isOmml && media.length) return "media:" + media.sort().join(",");
  return "xml:" + hashToggleSource(
    xml.replace(/\s+(?:xmlns(?::[\w.-]+)?|[\w.-]+:(?:rsid[\w.-]*|paraId|textId)|ObjectID|ShapeID|id|[\w.-]+:id|[\w.-]+:embed|[\w.-]+:name)=["'][^"']*["']/gi, "")
  );
}

function hashToggleSource(text) {
  var first = 2166136261;
  var second = 0;
  for (var i = 0; i < text.length; i++) {
    var code = text.charCodeAt(i);
    first = Math.imul(first ^ code, 16777619);
    second = Math.imul(second, 31) + code | 0;
  }
  return text.length + ":" + first + ":" + second;
}

function toggleDocumentIsCurrent(doc) {
  var active = wps.Application.ActiveDocument;
  return !!active && (active === doc || (doc.FullName && active.FullName === doc.FullName));
}

var TOGGLE_PROGRESS_KEY = "eqntide.toggleProgress";
var g_toggleProgressPane = null;

function createToggleProgress(total) {
  var pane = null;
  var lastPhase = "";
  var lastUpdate = -Infinity;
  return {
    update: function (phase, count) {
      if (total < 2) return;
      var now = batchNow();
      if (lastPhase && now - lastUpdate < 500) return;
      lastPhase = phase;
      lastUpdate = now;
      try {
        wps.PluginStorage.setItem(TOGGLE_PROGRESS_KEY, phase + " (" + count + " / " + total + ")…");
        if (!pane && count === 0) {
          if (!g_toggleProgressPane) {
            g_toggleProgressPane = wps.CreateTaskPane(new URL("toggle-progress.html", location.href).href, "EqnTide");
          }
          pane = g_toggleProgressPane;
          if (pane) {
            pane.DockPosition = 3; // msoCTPDockPositionBottom
            if (pane.DockPosition === 3) {
              pane.Visible = true;
              pane.Height = 48;
            }
          }
        }
      } catch (_) {}
    },
    clear: function () {
      if (total < 2) return;
      try { if (pane) pane.Visible = false; } catch (_) { g_toggleProgressPane = null; }
      try { wps.PluginStorage.removeItem(TOGGLE_PROGRESS_KEY); } catch (_) {}
    }
  };
}

function runToggleBatch(total, runBatch) {
  if (g_latexBatchActive) return;
  g_latexBatchActive = true;
  g_toggleDocumentChanged = false;
  var progress = createToggleProgress(total);
  function finish() {
    progress.clear();
    g_latexBatchActive = false;
  }
  try {
    runBatch(progress.update, finish);
  } catch (err) {
    finish();
    throw err;
  }
}

/**
 * Batch convert multiple LaTeX formulas in a highlighted range to MathType in-place.
 */
function batchLatexToMathType(doc, selection, latexMatches, rangeInfo) {
  if (!toggleDocumentIsCurrent(doc)) return;
  runToggleBatch(latexMatches.length, function (report, finish) {
    runLatexToMathTypeBatch(doc, selection, latexMatches, rangeInfo, report, finish);
  });
}

function runLatexToMathTypeBatch(doc, selection, latexMatches, rangeInfo, report, finish) {
  var actionId = (rangeInfo && rangeInfo.actionId) || newActionId();
  var continuationFont = {};
  var preparationStarted = batchNow();
  var timings = { replacementMs: 0, lookupMs: 0, formattingMs: 0, missingShapes: 0 };
  var platform = typeof navigator !== "undefined" ? navigator.platform || "" : "";
  var useDirectReplacement = /^(linux|win)/i.test(platform);
  var baseStart = (rangeInfo && typeof rangeInfo.start === "number") ? rangeInfo.start
    : (selection && typeof selection.Start === "number" ? selection.Start
    : (selection && selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : 0));
  var selEnd = (rangeInfo && typeof rangeInfo.end === "number") ? rangeInfo.end
    : (selection && typeof selection.End === "number" ? selection.End
    : (selection && selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : getDocEnd(doc)));
  var docFontSize = (rangeInfo && isValidFontSizePt(rangeInfo.fontPt))
    ? rangeInfo.fontPt
    : getDocumentFontSize(selection && selection.Range ? selection.Range : null);
  wpsLog("batchLatexToMathType: found " + latexMatches.length + " formulas in selection [start=" + baseStart + ", end=" + selEnd + ", font_pt=" + docFontSize + "]");

  var scanPos = baseStart;
  var cumShift = 0;
  for (var idx = 0; idx < latexMatches.length; idx++) {
    var mItem = latexMatches[idx];
    var cStart = baseStart + mItem.start + cumShift;
    var cEnd = baseStart + mItem.end + cumShift;
    var matchedFast = false;
    var itemRange = null;
    try {
      if (cStart >= scanPos && cEnd <= selEnd) itemRange = doc.Range(cStart, cEnd);
      if (itemRange && itemRange.Text === mItem.raw) {
        mItem.docStart = cStart;
        mItem.docEnd = cEnd;
        scanPos = cEnd;
        matchedFast = true;
      }
    } catch (_) {}
    if (!matchedFast) {
      itemRange = null;
      var resolved = findExactRangeInBounds(doc, scanPos, selEnd, mItem.raw);
      if (resolved) {
        mItem.docStart = resolved.start;
        mItem.docEnd = resolved.end;
        scanPos = resolved.end;
        cumShift = resolved.end - (baseStart + mItem.end);
      } else {
        mItem.docStart = -1;
        continue;
      }
    }
    var itemFont = docFontSize;
    try {
      if (!itemRange) itemRange = doc.Range(mItem.docStart, mItem.docEnd);
      var font = itemRange && itemRange.Font;
      if (font) {
        var candidateSize = Number(font.Size);
        if (isValidFontSizePt(candidateSize)) itemFont = candidateSize;
      }
    } catch (_) {}
    mItem.fontPt = isValidFontSizePt(itemFont) ? itemFont : 12.0;
  }

  var total = latexMatches.length;
  var lastNon422Error = "";
  var firstUnsupported = "";
  var unsupportedCount = 0;
  var bridgeStarted = batchNow();
  var preparationMs = bridgeStarted - preparationStarted;

  var lastResponse = bridgeStarted;
  var expectedEnd = getDocEnd(doc);
  // A full-document selection can end before the final paragraph mark.
  var partialLinuxSelection = /^linux/i.test(platform) && (baseStart > 0 || selEnd < expectedEnd - 1);
  var convertedCount = 0;
  var insertionStarted = null;
  var insertionFinished = null;
  var recoveryError = "";

  report("Inserting", 0);
  latexMatches.sort(function (a, b) { return b.docStart - a.docStart; });

  var chunks = [];
  var currentChunk = [];
  var currentBytes = 128;
  for (var mIdx = 0; mIdx < latexMatches.length; mIdx++) {
    var matchItem = latexMatches[mIdx];
    if (matchItem.docStart < 0) continue;
    var payload = {
      id: String(mIdx),
      data: matchItem.latex,
      from: "latex",
      to: "mathtype",
      font_pt: matchItem.fontPt
    };
    var itemBytes = estimateSnippetItemBytes(payload);
    if (currentChunk.length > 0 &&
        (currentChunk.length >= MAX_BATCH_CHUNK_ITEMS || currentBytes + itemBytes > MAX_BATCH_CHUNK_BYTES)) {
      chunks.push(currentChunk);
      currentChunk = [];
      currentBytes = 128;
    }
    currentChunk.push({ match: matchItem, payload: payload, result: null });
    currentBytes += itemBytes;
  }
  if (currentChunk.length > 0) chunks.push(currentChunk);

  function completeBatch(error) {
    recoveryError = error || recoveryError;
    if (recoveryError) {
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "batch_latex_to_mathtype",
        message: recoveryError
      });
    }
    finish();
    if (convertedCount > 0) {
      if (!recoveryError && toggleDocumentIsCurrent(doc)) {
        resetToggleCaretFormatting(doc);
        restoreContinuationFont(continuationFont);
      }
      refreshToggleScreen(doc, true);
    }
    var skippedCount = total - convertedCount;
    wpsLog("batchLatexToMathType timing: " + JSON.stringify({
      found: total,
      converted: convertedCount,
      skipped: skippedCount,
      preparation_ms: Math.round(preparationMs),
      bridge_ms: Math.round(lastResponse - bridgeStarted),
      first_insertion_ms: insertionStarted === null ? null : Math.round(insertionStarted - bridgeStarted),
      total_ms: Math.round(batchNow() - preparationStarted),
      chunk_count: chunks.length,
      insertion_ms: insertionStarted === null ? 0 : Math.round(insertionFinished - insertionStarted),
      replacement_ms: Math.round(timings.replacementMs),
      shape_lookup_ms: Math.round(timings.lookupMs),
      formatting_ms: Math.round(timings.formattingMs),
      missing_shapes: timings.missingShapes
    }));
    wpsLog("batchLatexToMathType: converted " + convertedCount + "/" + total + " formulas" + (skippedCount > 0 ? " (" + skippedCount + " skipped)" : "") + ".");
    if (recoveryError) {
      alert(recoveryError + "\n\nFound: " + total + "\nConverted: " + convertedCount +
        "\nSkipped/Errors: " + skippedCount);
    } else if (convertedCount === 0 && lastNon422Error) {
      alert("Failed to convert LaTeX to MathType:\n" + lastNon422Error);
    } else if (unsupportedCount === total) {
      alert("No LaTeX formulas were converted.\n" +
        "Found: " + total + "\nSkipped: " + unsupportedCount + "\n\n" + firstUnsupported +
        "\n\nTo toggle existing equations to LaTeX in a mixed document, select a range without delimited LaTeX.");
    } else if (total > 1) {
      alert(
        "Toggle LaTeX Succeeded!\n\n" +
        "Found: " + total + "\n" +
        "Converted: " + convertedCount + "\n" +
        "Skipped/Errors: " + skippedCount
      );
    }
  }

  function applyMatchEntry(entry) {
    if (g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var match = entry.match;
    var data = entry.result;
    if (data && data.result) {
      if (insertionStarted === null) insertionStarted = batchNow();
      var targetRange;
      var targetText;
      var originalEnd;
      try {
        targetRange = doc.Range(match.docStart, match.docEnd);
        targetText = targetRange && targetRange.Text;
        if (targetText === match.raw || targetText === match.raw.replace(/\r\n/g, "\r")) {
          originalEnd = getDocEnd(doc);
          var collapsedImport = partialLinuxSelection &&
            !/[\r\n]/.test(targetText) && targetText.length === targetRange.End - targetRange.Start;
          g_latexBatchMutating = true;
          var itemContinuationFont = continuationFontForRange(targetRange, false);
          var pic = insertMathTypeAtDocRange(doc, targetRange, data, false, {
            timings: timings,
            documentEnd: originalEnd,
            direct: useDirectReplacement && !collapsedImport,
            collapsedImport: collapsedImport,
            fontPt: match.fontPt,
            source: targetText,
            continuationFont: itemContinuationFont
          });
          expectedEnd = getDocEnd(doc);
          if (pic) {
            convertedCount++;
            continuationFont = itemContinuationFont;
          }
        } else {
          return "The formula changed during Toggle LaTeX at " + match.docStart + ".";
        }
      } catch (insErr) {
        var insMsg = (insErr && insErr.message) ? insErr.message : String(insErr);
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "dom_insert",
          message: insMsg,
          context_preview: match.raw
        });
        if (typeof originalEnd === "number") {
          var rangeIntact = false;
          try {
            rangeIntact = getDocEnd(doc) === originalEnd &&
              doc.Range(match.docStart, match.docEnd).Text === targetText;
          } catch (_) {}
          if (!rangeIntact) {
            recoveryError = "WPS changed the document while inserting at " + match.docStart +
              ". Check that location before resuming conversion.";
          }
        }
        wpsLog("batchLatexToMathType: insert failed at " + match.docStart + ": " + insMsg);
      } finally {
        g_latexBatchMutating = false;
        insertionFinished = batchNow();
      }
    }
    return recoveryError;
  }

  var chunkCursor = 0;
  var processedCount = 0;

  function scheduleNextChunk() {
    if (chunkCursor >= chunks.length) {
      completeBatch(null);
    } else if (typeof setTimeout === "function") {
      setTimeout(runNextChunk, 0);
    } else {
      runNextChunk();
    }
  }

  function runNextChunk() {
    if (chunkCursor >= chunks.length) {
      completeBatch(null);
      return;
    }
    if (g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      completeBatch("The document changed during Toggle LaTeX.");
      return;
    }
    var chunk = chunks[chunkCursor++];
    var payloadItems = [];
    for (var i = 0; i < chunk.length; i++) {
      payloadItems.push(chunk[i].payload);
    }
    try {
      ajaxPost(
        BRIDGE_URL + "/convert/snippets",
        JSON.stringify({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "toggle_tex",
          items: payloadItems
        }),
        function (status, responseText) {
          lastResponse = batchNow();
          var parsed = null;
          try { parsed = JSON.parse(responseText); } catch (_) {}
          if (status !== 200 || !parsed || !Array.isArray(parsed.results)) {
            var errMsg = (parsed && parsed.error) || responseText || ("HTTP " + status);
            if (!lastNon422Error) lastNon422Error = errMsg;
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: "HTTP " + status + ": " + errMsg
            });
            processedCount += chunk.length;
            report("Inserting", processedCount);
            scheduleNextChunk();
            return;
          }
          var byId = Object.create(null);
          for (var rIdx = 0; rIdx < parsed.results.length; rIdx++) {
            var itemRes = parsed.results[rIdx];
            if (itemRes && itemRes.id !== undefined) byId[String(itemRes.id)] = itemRes;
          }
          for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
            var res = byId[chunk[cIdx].payload.id] || parsed.results[cIdx] || null;
            if (res && res.ok && res.status === 200 && res.result) {
              chunk[cIdx].result = res;
            } else if (res) {
              var itemErr = res.error || ("HTTP " + res.status);
              if (res.status === 422) {
                unsupportedCount++;
                if (!firstUnsupported) firstUnsupported = itemErr;
              } else if (!lastNon422Error) {
                lastNon422Error = itemErr;
              }
            }
          }
          var chunkBase = processedCount;
          applyChunkProgressively(
            chunk,
            applyMatchEntry,
            function (doneInChunk) {
              report("Inserting", chunkBase + doneInChunk);
            },
            function (domErr) {
              if (domErr) {
                completeBatch(domErr);
                return;
              }
              processedCount = chunkBase + chunk.length;
              scheduleNextChunk();
            }
          );
        },
        60000
      );
    } catch (err) {
      var submitMsg = (err && err.message) ? err.message : String(err);
      if (!lastNon422Error) lastNon422Error = "Could not submit a conversion request.";
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "convert_snippets",
        message: submitMsg
      });
      processedCount += chunk.length;
      report("Inserting", processedCount);
      scheduleNextChunk();
    }
  }

  runNextChunk();
}

/** Replace one or more math nodes in the paragraph package, not their editable contents. */
function ommlPackageToPlainText(xml, ordinalOrReplacements, latex) {
  var replacements = Array.isArray(ordinalOrReplacements)
    ? ordinalOrReplacements.slice()
    : [{ ordinal: ordinalOrReplacements, latex: latex }];
  if (replacements.length === 0) return xml;
  replacements.sort(function (a, b) { return b.ordinal - a.ordinal; });
  var nsPkg = "http://schemas.microsoft.com/office/2006/xmlPackage";
  var nsW = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
  var nsM = "http://schemas.openxmlformats.org/officeDocument/2006/math";
  var tree = new DOMParser().parseFromString(xml, "application/xml");
  if (tree.getElementsByTagName("parsererror").length) throw new Error("Invalid paragraph XML");
  var parts = tree.getElementsByTagNameNS(nsPkg, "part");
  if (!parts.length) {
    nsPkg = "http://schemas.microsoft.com/office/2006/xml/packaging";
    parts = tree.getElementsByTagNameNS(nsPkg, "part");
  }
  var documentPart = null;
  for (var i = 0; i < parts.length; i++) {
    if (parts[i].getAttributeNS(nsPkg, "name") === "/word/document.xml") documentPart = parts[i];
  }
  if (!documentPart) throw new Error("Missing paragraph document part");
  var maths = documentPart.getElementsByTagNameNS(nsM, "oMath");
  var seenOrdinals = Object.create(null);
  var deduped = [];
  for (var idx = 0; idx < replacements.length; idx++) {
    var repItem = replacements[idx];
    if (seenOrdinals[repItem.ordinal]) continue;
    seenOrdinals[repItem.ordinal] = true;
    if (!maths[repItem.ordinal]) throw new Error("Cannot locate equation in paragraph XML");
    deduped.push(repItem);
  }
  for (var k = 0; k < deduped.length; k++) {
    var rep = deduped[k];
    var math = maths[rep.ordinal];
    var run = tree.createElementNS(nsW, "w:r");
    var properties = tree.createElementNS(nsW, "w:rPr");
    for (var j = 0; j < 2; j++) {
      var property = tree.createElementNS(nsW, j === 0 ? "w:i" : "w:position");
      property.setAttributeNS(nsW, "w:val", "0");
      properties.appendChild(property);
    }
    run.appendChild(properties);
    var text = tree.createElementNS(nsW, "w:t");
    text.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
    text.appendChild(tree.createTextNode(rep.latex));
    run.appendChild(text);
    var container = math.parentNode;
    if (container.namespaceURI === nsM && container.localName === "oMathPara" &&
        container.getElementsByTagNameNS(nsM, "oMath").length === 1) {
      container.parentNode.replaceChild(run, container);
    } else {
      container.replaceChild(run, math);
    }
  }
  return new XMLSerializer().serializeToString(tree);
}

function findToggleObjectAt(collection, start) {
  if (!collection || !collection.Count) return null;
  var lo = 1, hi = collection.Count;
  while (lo <= hi) {
    var mid = (lo + hi) >> 1;
    var candidate = null;
    var position = null;
    try {
      candidate = collection.Item(mid);
      position = candidate && candidate.Range ? candidate.Range.Start : null;
    } catch (_) {}
    if (typeof position !== "number") break;
    if (position === start) return candidate;
    if (position < start) lo = mid + 1;
    else hi = mid - 1;
  }
  for (var index = 1; index <= collection.Count; index++) {
    try {
      var item = collection.Item(index);
      if (item && item.Range && item.Range.Start === start) return item;
    } catch (_) {}
  }
  return null;
}

function findToggleEquationAt(doc, target, start, collectionName) {
  // Selection and Document can expose objects that a freshly created Range
  // does not. Use the document before the fallbacks that depend on selection.
  var owners = [target, doc, wps.Application.Selection];
  for (var i = 0; i < owners.length; i++) {
    try {
      var candidate = findToggleObjectAt(owners[i][collectionName], start);
      if (candidate) return candidate;
    } catch (_) {}
  }
  return null;
}

function replaceEquationWithLatex(doc, start, end, latex, precheckedIsOmml) {
  var target = doc.Range(start, end);
  var equation = precheckedIsOmml === false ? null : findToggleEquationAt(doc, target, start, "OMaths");
  if (equation) {
    start = equation.Range.Start;
    var paragraph = target.Paragraphs.Item(1).Range;
    var maths = paragraph.OMaths;
    var ordinal = -1;
    for (var i = 1; i <= maths.Count; i++) {
      if (maths.Item(i).Range.Start === start) { ordinal = i - 1; break; }
    }
    if (ordinal < 0) throw new Error("Cannot locate equation in its paragraph");
    var xml = ommlPackageToPlainText(paragraph.WordOpenXML, ordinal, latex);
    // Replacing the enclosing paragraph exits WPS's equation editing context.
    // All other runs, equations, bookmarks and paragraph formatting stay in XML.
    var pEnd = paragraph.End;
    while (pEnd > paragraph.Start) {
      try {
        if (doc.Range(pEnd - 1, pEnd).Text !== "\u0007") break;
        pEnd--;
      } catch (_) { break; }
    }
    doc.Range(paragraph.Start, pEnd).InsertXML(xml);
  } else {
    if (precheckedIsOmml === true) {
      throw new Error("Cannot locate the native OMML container; document was not changed");
    }
    if (precheckedIsOmml !== false) {
      var nativeXml = "";
      try { nativeXml = target.WordOpenXML || ""; } catch (_) {}
      if (/<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(nativeXml)) {
        throw new Error("Cannot locate the native OMML container; document was not changed");
      }
    }
    try {
      if (target.InlineShapes && target.InlineShapes.Count === 1) {
        var shpRange = target.InlineShapes.Item(1).Range;
        if (shpRange && typeof shpRange.Start === "number" && typeof shpRange.End === "number") {
          var shpStart = shpRange.Start;
          var shpEnd = trimTrailingBreaks(doc, shpStart, shpRange.End);
          if (shpStart === start && shpEnd > shpStart) {
            start = shpStart;
            target = doc.Range(shpStart, shpEnd);
          }
        }
      }
    } catch (_) {}
    target.Text = latex;
  }
  var inserted = doc.Range(start, start + latex.length);
  if (inserted.Font) {
    inserted.Font.Position = 0;
    inserted.Font.Subscript = false;
    inserted.Font.Superscript = false;
  }
  return start + latex.length;
}

/**
 * Batch convert multiple equations in a highlighted range to LaTeX $...$ strings in-place.
 */
function batchEquationToLatex(doc, selection, eqTargets, actionId) {
  if (!toggleDocumentIsCurrent(doc)) return;
  runToggleBatch(eqTargets.length, function (report, finish) {
    runEquationToLatexBatch(doc, selection, eqTargets, report, finish, actionId);
  });
}

function readToggleEquationXml(doc, item) {
  // The marker-sized replacement range can omit the OLE embedding.
  var sourceEnd = typeof item.sourceEnd === "number" ? item.sourceEnd : item.end;
  var source;
  var xml;
  try {
    source = item.sourceObject ? item.sourceObject.Range : item.sourceRange;
    if (source && source.Start === item.start && source.End === sourceEnd) xml = source.WordOpenXML;
  } catch (_) {}
  if (!xml) {
    var fallbackRange = doc.Range(item.start, sourceEnd);
    source = fallbackRange;
    if (item.sourceObject) {
      var collection = item.isOmml ? "OMaths" : "InlineShapes";
      var liveObject = findToggleEquationAt(doc, fallbackRange, item.start, collection);
      if (!liveObject) throw new Error("The equation range changed at " + item.start + ".");
      source = liveObject.Range;
      item.sourceObject = liveObject;
      if (source && typeof source.End === "number" && source.End >= sourceEnd) {
        item.sourceEnd = source.End;
      }
    }
    try { xml = source && source.WordOpenXML; } catch (_) {}
    if (!xml && fallbackRange && source !== fallbackRange) {
      try { xml = fallbackRange.WordOpenXML; } catch (_) {}
    }
    if (!xml && item.sourceObject) {
      throw new Error("WPS returned empty equation XML at " + item.start + ".");
    }
  }
  return compactFlatOpcXml(xml || "");
}

function findOmmlParagraphOrdinal(paragraph, eqStart) {
  if (!paragraph || !paragraph.OMaths) return -1;
  var maths = paragraph.OMaths;
  for (var i = 1; i <= maths.Count; i++) {
    try {
      if (maths.Item(i).Range.Start === eqStart) return i - 1;
    } catch (_) {}
  }
  return -1;
}

function getOmmlParagraphInfo(doc, item) {
  if (!doc || !item || item.isOmml === false) return null;
  try {
    var target = doc.Range(item.start, item.end);
    var equation = findToggleEquationAt(doc, target, item.start, "OMaths");
    if (!equation || !equation.Range) return null;
    var eqStart = equation.Range.Start;
    if (!target.Paragraphs || typeof target.Paragraphs.Item !== "function") return null;
    var paraItem = target.Paragraphs.Item(1);
    var paragraph = paraItem && paraItem.Range ? paraItem.Range : null;
    if (!paragraph || typeof paragraph.Start !== "number" || typeof paragraph.End !== "number" ||
        typeof paragraph.WordOpenXML !== "string") {
      return null;
    }
    var ordinal = findOmmlParagraphOrdinal(paragraph, eqStart);
    if (ordinal < 0) return null;
    return {
      paragraph: paragraph,
      paraStart: paragraph.Start,
      paraEnd: paragraph.End,
      ordinal: ordinal,
      eqStart: eqStart
    };
  } catch (_) {
    return null;
  }
}

function trimTrailingTableMarkers(doc, paraStart, paraEnd) {
  var pEnd = paraEnd;
  while (pEnd > paraStart) {
    try {
      if (doc.Range(pEnd - 1, pEnd).Text !== "\u0007") break;
      pEnd--;
    } catch (_) { break; }
  }
  return pEnd;
}

function runEquationToLatexBatch(doc, selection, eqTargets, report, finish, actionId) {
  actionId = actionId || newActionId();
  var continuationFont = {};
  wpsLog("batchEquationToLatex: found " + eqTargets.length + " equations in selection");

  var total = eqTargets.length;
  var lastNon422Error = "";
  var firstUnsupported = "";

  var origDocEnd = getDocEnd(doc);
  var origSelStart = null;
  var origSelEnd = null;
  try {
    if (selection && typeof selection.Start === "number") origSelStart = selection.Start;
    else if (selection && selection.Range && typeof selection.Range.Start === "number") origSelStart = selection.Range.Start;
    if (selection && typeof selection.End === "number") origSelEnd = selection.End;
    else if (selection && selection.Range && typeof selection.Range.End === "number") origSelEnd = selection.Range.End;
  } catch (_) {}

  var phase1Targets = [];
  var phase2InitialTargets = [];
  for (var tIdx = 0; tIdx < eqTargets.length; tIdx++) {
    if (eqTargets[tIdx].isOmml === false) phase1Targets.push(eqTargets[tIdx]);
    else phase2InitialTargets.push(eqTargets[tIdx]);
  }
  phase1Targets.sort(function (a, b) { return b.start - a.start; });
  phase2InitialTargets.sort(function (a, b) { return b.start - a.start; });

  var expectedEnd = origDocEnd;
  var convertedCount = 0;
  var started = batchNow();
  var lastResponse = started;
  var firstWrite = null;
  var writeMs = 0;
  var chunkCount = 0;

  report("Replacing with LaTeX", 0);

  function completeBatch(error) {
    if (error) {
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "batch_equation_to_latex",
        message: error
      });
    }
    finish();
    var skippedCount = total - convertedCount;
    if (convertedCount > 0) {
      if (!error && toggleDocumentIsCurrent(doc)) {
        resetToggleCaretFormatting(doc);
        restoreContinuationFont(continuationFont);
      }
      refreshToggleScreen(doc);
    }
    wpsLog("batchEquationToLatex: converted " + convertedCount + "/" + total + " equations to LaTeX.");
    wpsLog("batchEquationToLatex timing: " + JSON.stringify({
      bridge_ms: Math.round(lastResponse - started),
      first_insertion_ms: firstWrite === null ? null : Math.round(firstWrite - started),
      replacement_ms: Math.round(writeMs),
      total_ms: Math.round(batchNow() - started),
      chunk_count: chunkCount
    }));
    if (error || total > 1 || skippedCount > 0) {
      var title = error || (convertedCount === 0 ? "Failed to convert equations to LaTeX." : "Toggle LaTeX Succeeded!");
      var reason = lastNon422Error || firstUnsupported;
      var detail = convertedCount === 0 && reason ? "\n\n" + reason : "";
      alert(
        title + "\n\n" +
        "Found: " + total + "\n" +
        "Converted: " + convertedCount + "\n" +
        "Skipped/Errors: " + skippedCount + detail
      );
    }
  }

  function cleanTrailingZwnjAndFormat(startPos, latexLen) {
    try {
      var afterPos = startPos + latexLen;
      var nextChar = doc.Range(afterPos, afterPos + 1);
      if (nextChar && nextChar.Text === "\u200c") {
        nextChar.Delete();
      }
    } catch (_) {}
    try {
      var inserted = doc.Range(startPos, startPos + latexLen);
      if (inserted && inserted.Font) {
        inserted.Font.Position = 0;
        inserted.Font.Subscript = false;
        inserted.Font.Superscript = false;
      }
    } catch (_) {}
  }

  function applySingleEquationEntry(entry) {
    if (g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var item = entry.item;
    var latex = entry.latex;
    if (latex) {
      var writeStarted = batchNow();
      try {
        var rStart = item.start;
        var rEnd = item.end;
        var latexStr = item.isDisplay ? ("$$" + latex + "$$") : ("$" + latex + "$");
        var currentXml = readToggleEquationXml(doc, item);
        var currentSignature = toggleSourceSignature(currentXml, item.isOmml);
        if (currentSignature !== entry.signature) {
          wpsLog("batchEquationToLatex: signature mismatch at " + rStart +
            " (before=" + entry.signature + ", after=" + currentSignature +
            ", xmlLen=" + (currentXml ? currentXml.length : 0) + ")");
          return "The equation changed during Toggle LaTeX at " + rStart + ".";
        }
        if (firstWrite === null) firstWrite = batchNow();
        g_latexBatchMutating = true;
        var itemContinuationFont = continuationFontForRange(doc.Range(rStart, rEnd), true);
        replaceEquationWithLatex(doc, rStart, rEnd, latexStr, item.isOmml);
        continuationFont = itemContinuationFont;

        // Check and remove adjacent trailing ZWNJ if present
        try {
          var afterPos = rStart + latexStr.length;
          var nextChar = doc.Range(afterPos, afterPos + 1);
          if (nextChar && nextChar.Text === "‌") {
            nextChar.Delete();
          }
        } catch (_) {}

        expectedEnd = getDocEnd(doc);
        convertedCount++;
      } catch (repErr) {
        var repMsg = (repErr && repErr.message) ? repErr.message : String(repErr);
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "dom_replace",
          message: repMsg
        });
        var sourceIntact = false;
        try {
          sourceIntact = getDocEnd(doc) === expectedEnd &&
            toggleSourceSignature(readToggleEquationXml(doc, item), item.isOmml) === entry.signature;
        } catch (_) {}
        if (!sourceIntact) {
          return "WPS changed the document while replacing at " + item.start + ". Check that location before resuming conversion.";
        }
        wpsLog("batchEquationToLatex: replace failed at " + item.start + ": " + repMsg);
      } finally {
        g_latexBatchMutating = false;
        writeMs += batchNow() - writeStarted;
      }
    }
    return null;
  }

  function applyParagraphOmmlGroup(group) {
    if (g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var writeStarted = batchNow();
    var firstItem = group.items[0].entry.item;
    try {
      for (var vIdx = 0; vIdx < group.items.length; vIdx++) {
        var verifyEntry = group.items[vIdx].entry;
        var currentXml = readToggleEquationXml(doc, verifyEntry.item);
        var currentSignature = toggleSourceSignature(currentXml, verifyEntry.item.isOmml);
        if (currentSignature !== verifyEntry.signature) {
          wpsLog("batchEquationToLatex: signature mismatch at " + verifyEntry.item.start +
            " (before=" + verifyEntry.signature + ", after=" + currentSignature +
            ", xmlLen=" + (currentXml ? currentXml.length : 0) + ")");
          return "The equation changed during Toggle LaTeX at " + verifyEntry.item.start + ".";
        }
      }

      var paragraph = group.paragraph;
      try {
        var liveTarget = doc.Range(firstItem.start, firstItem.end);
        if (liveTarget && liveTarget.Paragraphs && typeof liveTarget.Paragraphs.Item === "function") {
          var livePara = liveTarget.Paragraphs.Item(1);
          if (livePara && livePara.Range && typeof livePara.Range.WordOpenXML === "string") {
            paragraph = livePara.Range;
          }
        }
      } catch (_) {}

      var replacements = [];
      for (var rIdx = 0; rIdx < group.items.length; rIdx++) {
        var gEntry = group.items[rIdx].entry;
        var gInfo = group.items[rIdx].info;
        var gLatex = gEntry.item.isDisplay ? ("$$" + gEntry.latex + "$$") : ("$" + gEntry.latex + "$");
        var liveOrdinal = findOmmlParagraphOrdinal(paragraph, gInfo.eqStart);
        replacements.push({
          ordinal: liveOrdinal >= 0 ? liveOrdinal : gInfo.ordinal,
          latex: gLatex,
          start: gEntry.item.start,
          end: gEntry.item.end
        });
      }

      if (firstWrite === null) firstWrite = batchNow();
      g_latexBatchMutating = true;
      var groupContinuationFont = continuationFontForRange(doc.Range(firstItem.start, firstItem.end), true);
      var rewrittenXml = ommlPackageToPlainText(paragraph.WordOpenXML, replacements);
      var pEnd = trimTrailingTableMarkers(doc, paragraph.Start, paragraph.End);
      doc.Range(paragraph.Start, pEnd).InsertXML(rewrittenXml);
      continuationFont = groupContinuationFont;

      // Compute post-InsertXML offsets in ascending document order, then clean descending.
      var ascending = replacements.slice().sort(function (a, b) { return a.start - b.start; });
      var shift = 0;
      var postSpans = [];
      for (var aIdx = 0; aIdx < ascending.length; aIdx++) {
        var span = ascending[aIdx];
        var newStart = span.start + shift;
        postSpans.push({ start: newStart, len: span.latex.length });
        shift += span.latex.length - Math.max(0, span.end - span.start);
      }
      for (var dIdx = postSpans.length - 1; dIdx >= 0; dIdx--) {
        cleanTrailingZwnjAndFormat(postSpans[dIdx].start, postSpans[dIdx].len);
      }

      expectedEnd = getDocEnd(doc);
      convertedCount += group.items.length;
    } catch (repErr) {
      var repMsg = (repErr && repErr.message) ? repErr.message : String(repErr);
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "dom_replace",
        message: repMsg
      });
      var allIntact = getDocEnd(doc) === expectedEnd;
      if (allIntact) {
        for (var cIdx = 0; cIdx < group.items.length; cIdx++) {
          try {
            var chkEntry = group.items[cIdx].entry;
            if (toggleSourceSignature(readToggleEquationXml(doc, chkEntry.item), chkEntry.item.isOmml) !== chkEntry.signature) {
              allIntact = false;
              break;
            }
          } catch (_) {
            allIntact = false;
            break;
          }
        }
      }
      if (!allIntact) {
        return "WPS changed the document while replacing at " + firstItem.start + ". Check that location before resuming conversion.";
      }
      wpsLog("batchEquationToLatex: paragraph replace failed at " + firstItem.start + ": " + repMsg);
    } finally {
      g_latexBatchMutating = false;
      writeMs += batchNow() - writeStarted;
    }
    return null;
  }

  function buildApplyUnits(chunkEntries) {
    if (phase !== 2) {
      var singleUnits = [];
      for (var sIdx = 0; sIdx < chunkEntries.length; sIdx++) {
        singleUnits.push({ type: "single", entry: chunkEntries[sIdx], count: 1 });
      }
      return singleUnits;
    }
    var units = [];
    for (var idx = 0; idx < chunkEntries.length; idx++) {
      var entry = chunkEntries[idx];
      if (!entry.latex) {
        units.push({ type: "single", entry: entry, count: 1 });
        continue;
      }
      var info = getOmmlParagraphInfo(doc, entry.item);
      if (!info) {
        units.push({ type: "single", entry: entry, count: 1 });
        continue;
      }
      var prev = units.length > 0 ? units[units.length - 1] : null;
      if (prev && prev.type === "omml_group" &&
          prev.paraStart === info.paraStart && prev.paraEnd === info.paraEnd) {
        prev.items.push({ entry: entry, info: info });
        prev.count = prev.items.length;
      } else {
        units.push({
          type: "omml_group",
          paraStart: info.paraStart,
          paraEnd: info.paraEnd,
          paragraph: info.paragraph,
          items: [{ entry: entry, info: info }],
          count: 1
        });
      }
    }
    return units;
  }

  function applyUnit(unit) {
    if (unit.type === "omml_group" && unit.items.length > 1) {
      return applyParagraphOmmlGroup(unit);
    }
    var entry = unit.type === "omml_group" ? unit.items[0].entry : unit.entry;
    return applySingleEquationEntry(entry);
  }

  var phase = phase1Targets.length > 0 ? 1 : 2;
  var activeTargets = phase === 1 ? phase1Targets : phase2InitialTargets;
  var cursor = 0;
  var processedCount = 0;

  function transitionToPhase2() {
    if (phase2InitialTargets.length === 0) return false;
    var updatedDocEnd = getDocEnd(doc);
    var docDelta = updatedDocEnd - origDocEnd;
    var nextTargets = [];
    if (origSelStart !== null && origSelEnd !== null) {
      var updatedSelEnd = origSelEnd + docDelta;
      if (updatedDocEnd > 0 && updatedSelEnd > updatedDocEnd) updatedSelEnd = updatedDocEnd;
      if (updatedSelEnd < origSelStart) updatedSelEnd = origSelStart;
      try {
        var updatedRange = doc.Range(origSelStart, updatedSelEnd);
        if (updatedRange && typeof updatedRange.OMaths !== "undefined") {
          nextTargets = findOmmlTargetsInRange(updatedRange);
        } else {
          nextTargets = phase2InitialTargets.slice();
        }
      } catch (reErr) {
        wpsLog("batchEquationToLatex: Phase 2 re-resolve failed: " + reErr);
        nextTargets = phase2InitialTargets.slice();
      }
    }
    if (nextTargets.length === 0 && origSelStart === null && origSelEnd === null) {
      nextTargets = phase2InitialTargets.slice();
    }
    if (nextTargets.length === 0) return false;
    nextTargets.sort(function (a, b) { return b.start - a.start; });
    phase = 2;
    activeTargets = nextTargets;
    cursor = 0;
    return true;
  }

  function scheduleNextChunk() {
    if (cursor >= activeTargets.length) {
      if (phase === 1 && transitionToPhase2()) {
        if (typeof setTimeout === "function") setTimeout(runNextChunk, 0);
        else runNextChunk();
      } else {
        completeBatch(null);
      }
    } else if (typeof setTimeout === "function") {
      setTimeout(runNextChunk, 0);
    } else {
      runNextChunk();
    }
  }

  function runNextChunk() {
    if (g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      completeBatch("The document changed during Toggle LaTeX.");
      return;
    }
    if (cursor >= activeTargets.length) {
      if (phase === 1 && transitionToPhase2()) {
        runNextChunk();
      } else {
        completeBatch(null);
      }
      return;
    }

    var chunkEntries = [];
    var payloadItems = [];
    var chunkBytes = 128;

    while (cursor < activeTargets.length && chunkEntries.length < MAX_BATCH_CHUNK_ITEMS) {
      var eq = activeTargets[cursor];
      var payloadXml = null;
      try {
        payloadXml = readToggleEquationXml(doc, eq);
      } catch (readErr) {
        var readMsg = "Could not read or submit equation at " + eq.start + ": " + readErr;
        if (!lastNon422Error) lastNon422Error = readMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "read_equation_xml",
          message: readMsg
        });
        cursor++;
        processedCount++;
        continue;
      }
      if (!payloadXml) {
        var emptyMsg = "WPS returned no equation XML at " + eq.start + ".";
        if (!lastNon422Error) lastNon422Error = emptyMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "read_equation_xml",
          message: emptyMsg
        });
        cursor++;
        processedCount++;
        continue;
      }
      var itemFrom = eq.isOmml === true ? "flat_opc_omml"
        : (eq.isOmml === false ? "flat_opc_mathtype" : "auto");
      var itemPayload = {
        id: String(phase) + ":" + String(cursor),
        data: payloadXml,
        from: itemFrom,
        to: "latex",
        font_pt: 12.0
      };
      var itemBytes = estimateSnippetItemBytes(itemPayload);
      if (chunkEntries.length > 0 && chunkBytes + itemBytes > MAX_BATCH_CHUNK_BYTES) {
        payloadXml = null;
        break;
      }
      var signature = toggleSourceSignature(payloadXml, eq.isOmml);
      chunkEntries.push({ item: eq, signature: signature, id: itemPayload.id, latex: "" });
      payloadItems.push(itemPayload);
      chunkBytes += itemBytes;
      cursor++;
      payloadXml = null;
    }

    if (chunkEntries.length === 0) {
      report("Replacing with LaTeX", processedCount);
      scheduleNextChunk();
      return;
    }

    chunkCount++;
    try {
      var bodyJson = JSON.stringify({
        action_id: actionId,
        source_app: SOURCE_APP,
        operation: "toggle_tex",
        items: payloadItems
      });
      for (var pIdx = 0; pIdx < payloadItems.length; pIdx++) {
        payloadItems[pIdx].data = null;
      }
      ajaxPost(
        BRIDGE_URL + "/convert/snippets",
        bodyJson,
        function (status, responseText) {
          lastResponse = batchNow();
          var parsed = null;
          try { parsed = JSON.parse(responseText); } catch (_) {}
          if (status !== 200 || !parsed || !Array.isArray(parsed.results)) {
            var errMsg = (parsed && parsed.error) || responseText || ("HTTP " + status);
            if (!lastNon422Error) lastNon422Error = errMsg;
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: "HTTP " + status + ": " + errMsg
            });
            processedCount += chunkEntries.length;
            report("Replacing with LaTeX", processedCount);
            scheduleNextChunk();
            return;
          }
          var byId = Object.create(null);
          for (var rIdx = 0; rIdx < parsed.results.length; rIdx++) {
            var itemRes = parsed.results[rIdx];
            if (itemRes && itemRes.id !== undefined) byId[String(itemRes.id)] = itemRes;
          }
          for (var cIdx = 0; cIdx < chunkEntries.length; cIdx++) {
            var res = byId[chunkEntries[cIdx].id] || parsed.results[cIdx] || null;
            if (res && res.ok && res.status === 200 && res.result) {
              chunkEntries[cIdx].latex = String(res.result).trim();
            } else if (res) {
              var itemErr = res.error || ("HTTP " + res.status);
              if (res.status === 422 && !firstUnsupported) firstUnsupported = itemErr;
              else if (res.status !== 422 && !lastNon422Error) lastNon422Error = itemErr;
            }
          }
          var chunkBase = processedCount;
          var applyUnits = buildApplyUnits(chunkEntries);
          var doneEqs = 0;
          applyChunkProgressively(
            applyUnits,
            function (unit) {
              var err = applyUnit(unit);
              if (!err) doneEqs += unit.count;
              return err;
            },
            function () {
              report("Replacing with LaTeX", chunkBase + doneEqs);
            },
            function (domErr) {
              if (domErr) {
                completeBatch(domErr);
                return;
              }
              processedCount = chunkBase + chunkEntries.length;
              scheduleNextChunk();
            }
          );
        },
        60000
      );
    } catch (submitErr) {
      var submitMsg = (submitErr && submitErr.message) ? submitErr.message : String(submitErr);
      if (!lastNon422Error) lastNon422Error = "Could not submit a conversion request.";
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "convert_snippets",
        message: submitMsg
      });
      processedCount += chunkEntries.length;
      report("Replacing with LaTeX", processedCount);
      scheduleNextChunk();
    }
  }

  runNextChunk();
}

/**
 * 3. Toggle LaTeX:
 * Two-way conversion between LaTeX text and MathType equation in WPS.
 * Supports:
 * - Highlighting an entire paragraph / range with multiple LaTeX formulas -> batch converts to MathType equations in-place
 * - Highlighting an entire paragraph / range with multiple equations -> batch converts to LaTeX $...$ text in-place
 * - Explicitly selected equation or LaTeX at the cursor -> toggles single target
 */
function ToggleLatex() {
  var actionId = newActionId();
  try {
    if (g_latexBatchActive) return;
    wpsLog("ToggleLatex clicked");
    var app = wps.Application;
    var selection = app ? app.Selection : null;
    if (!selection) return;
    var doc = app.ActiveDocument;
    if (!doc) return;

    var selStart = (typeof selection.Start === "number") ? selection.Start
      : (selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : null);
    var selEnd = (typeof selection.End === "number") ? selection.End
      : (selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : null);
    var isRangeSelected = (selStart !== null && selEnd !== null && selStart !== selEnd);

    // ========================================================
    // CASE 1: User highlighted / selected a range (paragraph, sentence, etc.)
    // ========================================================
    if (isRangeSelected) {
      var selText = "";
      try { selText = selection.Text || ""; } catch (_) {}
      if (!selText && selection.Range) {
        try { selText = selection.Range.Text || ""; } catch (_) {}
      }
      var rangeSnapshot = {
        start: selStart,
        end: selEnd,
        fontPt: getDocumentFontSize(selection.Range),
        actionId: actionId
      };

      ensureBridgeRunning(function () {
        analyzeLatexRemote(selText, { mode: "delimited" }, function (err, analysis) {
          try {
            if (!toggleDocumentIsCurrent(doc)) return;
            if (err) {
              reportClientError({
                action_id: actionId,
                operation: "toggle_tex",
                stage: "analyze_latex",
                message: err,
                context_preview: selText
              });
              alert("Failed to analyze LaTeX in selection: " + err);
              return;
            }

            var latexMatches = analysis.matches.map(function (item) {
              return normalizeLatexMatch(item, 0);
            });

            if (latexMatches.length > 0) {
              wpsLog("ToggleLatex: range contains " + latexMatches.length + " LaTeX formulas -> converting to MathType");
              batchLatexToMathType(doc, selection, latexMatches, rangeSnapshot);
              return;
            }

            // Check for equations in the selection BEFORE bare-text LaTeX fallback so a
            // full-document selection containing prose + equations never collapses into one equation.
            var inspectRange = null;
            try { inspectRange = selection.Range || doc.Range(selStart, selEnd); } catch (_) {}
            if (!inspectRange) {
              try { inspectRange = doc.Range(selStart, selEnd); } catch (_) {}
            }
            var eqTargets = findAllEquationTargetsInRange(inspectRange, doc);
            if (eqTargets.length === 0) {
              var singleEq = findEquationTarget(selection, doc, false);
              if (singleEq) {
                var sXml = "";
                try { sXml = singleEq.WordOpenXML || ""; } catch (_) {}
                if (hasBatchEquationInXml(sXml)) {
                  var singleIsOmml = false;
                  try {
                    if ((singleEq.OMaths && singleEq.OMaths.Count > 0) ||
                        /<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(sXml)) {
                      singleIsOmml = true;
                    }
                  } catch (_) {}
                  eqTargets.push({
                    start: singleEq.Start,
                    end: singleEq.End,
                    sourceRange: singleEq,
                    isDisplay: false,
                    isOmml: singleIsOmml
                  });
                }
              }
            }

            if (eqTargets.length > 0) {
              wpsLog("ToggleLatex: range contains " + eqTargets.length + " equations -> converting to LaTeX");
              batchEquationToLatex(doc, selection, eqTargets, actionId);
              return;
            }

            function finishRangeWithBareCheck(isBare) {
              if (isBare) {
                var bareMatches = [{
                  start: 0,
                  end: selText.length,
                  raw: selText,
                  latex: selText.trim(),
                  isDisplay: false
                }];
                wpsLog("ToggleLatex: range is bare LaTeX -> converting to MathType");
                batchLatexToMathType(doc, selection, bareMatches, rangeSnapshot);
                return;
              }

              wpsLog("ToggleLatex: no equation or LaTeX found in selected range");
              alert("No equation or LaTeX code found in the selection!\n\nSelect text containing LaTeX ($...$) or an equation to convert.");
            }

            if (analysis.is_bare_latex) {
              finishRangeWithBareCheck(true);
              return;
            }
            var trimmedSel = selText.trim();
            if (!hasDelimitedLatexCue(selText) && trimmedSel.length > 0 && trimmedSel.length <= MAX_LATEX_SPAN) {
              analyzeLatexRemote(selText, { mode: "bare_check" }, function (bareErr, bareAnalysis) {
                try {
                  if (!toggleDocumentIsCurrent(doc)) return;
                  if (bareErr) {
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "analyze_latex",
                      message: bareErr,
                      context_preview: selText
                    });
                    alert("Failed to analyze LaTeX in selection: " + bareErr);
                    return;
                  }
                  finishRangeWithBareCheck(Boolean(bareAnalysis && bareAnalysis.is_bare_latex));
                } catch (bareRangeErr) {
                  var bareMsg = (bareRangeErr && bareRangeErr.message) ? bareRangeErr.message : String(bareRangeErr);
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "toggle_range",
                    message: bareMsg
                  });
                  alert("Toggle LaTeX failed: " + bareMsg);
                }
              });
              return;
            }
            finishRangeWithBareCheck(false);
          } catch (rangeErr) {
            var rangeMsg = (rangeErr && rangeErr.message) ? rangeErr.message : String(rangeErr);
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "toggle_range",
              message: rangeMsg
            });
            alert("Toggle LaTeX failed: " + rangeMsg);
          }
        });
      });
      return;
    }

    // ========================================================
    // CASE 2: Selection is collapsed (single cursor insertion point)
    // ========================================================
    ensureBridgeRunning(function () {
      if (!toggleDocumentIsCurrent(doc)) return;
      detectEnclosingLatexAtCursor(doc, selection, function (detectErr, latexAtCursor) {
        try {
          if (!toggleDocumentIsCurrent(doc)) return;
          if (detectErr) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "analyze_latex",
              message: detectErr
            });
            alert("Failed to analyze LaTeX at cursor: " + detectErr);
            return;
          }

          // WPS can expose a clicked object even when Start and End are equal.
          var eqRange = (latexAtCursor && latexAtCursor.strictlyInside) ? null : findEquationTarget(selection, doc, false);
          var eqXml = "";

          if (eqRange) {
            try {
              if (eqRange.WordOpenXML && hasEquationInXml(eqRange.WordOpenXML)) {
                eqXml = compactFlatOpcXml(eqRange.WordOpenXML);
              }
            } catch (_) {}
          }

          if (eqXml && eqRange) {
            var eqIsOmml = null;
            try {
              if (eqRange.OMaths && eqRange.OMaths.Count > 0) eqIsOmml = true;
              else if (eqRange.InlineShapes && eqRange.InlineShapes.Count > 0) eqIsOmml = false;
              else if (/<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(eqXml)) eqIsOmml = true;
              else eqIsOmml = false;
            } catch (_) {}
            var eqFrom = eqIsOmml === true ? "flat_opc_omml"
              : (eqIsOmml === false ? "flat_opc_mathtype" : "auto");
            var equationContinuationFont = continuationFontForRange(eqRange, true);
            wpsLog("ToggleLatex: converting single equation to LaTeX");
            ajaxPost(
              BRIDGE_URL + "/convert/snippet",
              JSON.stringify({
                action_id: actionId,
                source_app: SOURCE_APP,
                operation: "toggle_tex",
                data: eqXml,
                from: eqFrom,
                to: "latex"
              }),
              function (status, responseText) {
                if (status === 200) {
                  try {
                    var snip = JSON.parse(responseText);
                    if (snip && snip.result) {
                      if (!toggleDocumentIsCurrent(doc)) return;
                      var clean = snip.result.trim();
                      var isDisplay = false;
                      try {
                        if (eqRange.OMaths && eqRange.OMaths.Count > 0 && eqRange.OMaths.Item(1).ParentOMathPara) {
                          isDisplay = true;
                        }
                      } catch (_) {}

                      var latexStr = isDisplay ? ("$$" + clean + "$$") : ("$" + clean + "$");
                      var rStart = eqRange.Start;
                      var rEnd = trimTrailingBreaks(doc, rStart, eqRange.End);
                      var nextPos = replaceEquationWithLatex(doc, rStart, rEnd, latexStr, eqIsOmml === null ? undefined : eqIsOmml);

                      // Clean up any trailing ZWNJ if present
                      try {
                        var afterPos = rStart + latexStr.length;
                        var nextChar = doc.Range(afterPos, afterPos + 1);
                        if (nextChar && nextChar.Text === "‌") {
                          nextChar.Delete();
                        }
                      } catch (_) {}

                      moveCursorAfterRange(doc, nextPos);
                      restoreContinuationFont(equationContinuationFont);
                      refreshToggleScreen(doc);
                      wpsLog("ToggleLatex: converted single equation to LaTeX string successfully");
                    }
                  } catch (domErr) {
                    var domMsg = (domErr && domErr.message) ? domErr.message : String(domErr);
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "dom_replace",
                      message: domMsg
                    });
                    alert("Failed to replace equation with LaTeX: " + domMsg);
                  }
                } else {
                  var errMsg = responseText;
                  try {
                    var errObj = JSON.parse(responseText);
                    if (errObj && errObj.error) errMsg = errObj.error;
                  } catch (_) {}
                  wpsLog("ToggleLatex: equation to LaTeX skipped/failed (" + status + "): " + errMsg);
                  if (status !== 422) {
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "convert_snippet",
                      message: "HTTP " + status + ": " + errMsg
                    });
                  }
                  alert((status === 422 ? "Skipped unsupported equation: " : "Failed to convert equation to LaTeX: ") + errMsg);
                }
              }
            );
            return;
          }

          // 2.2 Cursor is collapsed inside or adjacent to LaTeX in current paragraph
          var targetLatexRange = null;
          var rawLatexText = "";
          if (latexAtCursor) {
            targetLatexRange = latexAtCursor.range;
            rawLatexText = latexAtCursor.text;
            wpsLog("ToggleLatex: auto-detected enclosing LaTeX at [" + latexAtCursor.start + ".." + latexAtCursor.end + "]: " + rawLatexText);
          }

          if (!targetLatexRange || !rawLatexText) {
            wpsLog("ToggleLatex: no equation or LaTeX found at cursor");
            alert("No equation or LaTeX code found at the cursor!\n\nPlace the cursor inside a $...$ LaTeX expression or select the text to convert.");
            return;
          }

          var cleanLatex = (latexAtCursor && latexAtCursor.latex) ? latexAtCursor.latex : rawLatexText.trim();
          var latexContinuationFont = continuationFontForRange(targetLatexRange, false);
          var docFontSize = getDocumentFontSize(targetLatexRange);
          wpsLog("ToggleLatex: converting single LaTeX '" + cleanLatex + "' to MathType");

          ajaxPost(
            BRIDGE_URL + "/convert/snippet",
            JSON.stringify({
              action_id: actionId,
              source_app: SOURCE_APP,
              operation: "toggle_tex",
              data: cleanLatex,
              from: "latex",
              to: "mathtype",
              font_pt: docFontSize
            }),
            function (status, responseText) {
              if (status === 200) {
                try {
                  var conv = JSON.parse(responseText);
                  if (conv.result) {
                    if (!toggleDocumentIsCurrent(doc)) return;
                    if (insertMathTypeAtDocRange(doc, targetLatexRange, conv, true, null, latexContinuationFont)) {
                      restoreContinuationFont(latexContinuationFont);
                      refreshToggleScreen(doc, true);
                    }
                  }
                  wpsLog("ToggleLatex: successfully converted single LaTeX to MathType equation");
                } catch (insErr) {
                  var insMsg = (insErr && insErr.message) ? insErr.message : String(insErr);
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "dom_insert",
                    message: insMsg,
                    context_preview: cleanLatex
                  });
                  alert("Failed to insert MathType equation: " + insMsg);
                }
              } else {
                var errMsg = responseText;
                try {
                  var errObj = JSON.parse(responseText);
                  if (errObj && errObj.error) errMsg = errObj.error;
                } catch (_) {}
                wpsLog("ToggleLatex: LaTeX conversion skipped/failed (" + status + "): " + errMsg);
                if (status !== 422) {
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "convert_snippet",
                    message: "HTTP " + status + ": " + errMsg,
                    context_preview: cleanLatex
                  });
                }
                alert((status === 422 ? "Skipped unsupported formula:\n" : "Failed to convert LaTeX to an equation:\n") + errMsg);
              }
            }
          );
        } catch (cursorErr) {
          var cursorMsg = (cursorErr && cursorErr.message) ? cursorErr.message : String(cursorErr);
          reportClientError({
            action_id: actionId,
            operation: "toggle_tex",
            stage: "toggle_cursor",
            message: cursorMsg
          });
          alert("Toggle LaTeX failed: " + cursorMsg);
        }
      });
    });
  } catch (err) {
    var errMsg = (err && err.message) ? err.message : String(err);
    wpsLog("ToggleLatex: unhandled error: " + errMsg);
    console.error("ToggleLatex error:", err);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "toggle_prepare",
      message: errMsg
    });
    alert("Toggle LaTeX failed: " + errMsg);
  }
}

/**
 * 4. Open Desktop Batch Converter
 */
function OpenBatchConverter() {
  LaunchDesktopEditor("batch");
}

/**
 * Import the selected output format. MathType always retains OLE plus EMF;
 * never degrade it to a standalone picture.
 */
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
function InsertOmmlToSelection(flatOpcXml, continuation) {
  try {
    var app = wps.Application;
    var doc = app ? app.ActiveDocument : null;
    var sel = app ? app.Selection : null;
    if (!doc) return;
    var range = (g_editRangeStart !== null && g_editRangeEnd !== null)
      ? doc.Range(g_editRangeStart, g_editRangeEnd)
      : (sel ? sel.Range : null);
    if (!range || typeof range.InsertXML !== "function") return;
    if (!/<(?:[A-Za-z_][\w.-]*:)?(?:package|xmlPackage)\b/.test(flatOpcXml)) {
      throw new Error("OMML insertion requires a Flat OPC package");
    }
    var start = range.Start;
    var replacedLength = range.End - start;
    var originalEnd = doc.Range().End;
    var suffix = doc.Range(range.End, Math.min(range.End + 32, originalEnd)).Text;
    range.InsertXML(flatOpcXml);
    // Follow 1bd42ab: WPS may include the paragraph mark in OMath.Range,
    // or not expose OMaths at all. Document growth defines the inserted span.
    var newDocEnd = doc.Range().End;
    var insertedEnd = start + newDocEnd - originalEnd + replacedLength;
    wpsLog("InsertOmmlToSelection: inserted span " + start + ".." + insertedEnd);
    if (insertedEnd > start && insertedEnd <= newDocEnd &&
        typeof suffix === "string" &&
        doc.Range(insertedEnd, Math.min(insertedEnd + suffix.length, newDocEnd)).Text === suffix) {
      // Only trim characters within the imported span; never the original
      // paragraph mark or text following it. Support CR, LF and CRLF.
      for (var breaks = 0; breaks < 2 && insertedEnd > start; breaks++) {
        var trailing = doc.Range(insertedEnd - 1, insertedEnd);
        if (trailing.Text !== "\r" && trailing.Text !== "\n") break;
        trailing.Delete();
        insertedEnd--;
        wpsLog("InsertOmmlToSelection: removed imported paragraph mark");
      }
      // WPS can append a normal-text spacer after imported OMML. It belongs
      // to the newly inserted span, not the original suffix (verified above).
      // Preserve intentional spaces within the incoming equation.
      var inputTree = new DOMParser().parseFromString(flatOpcXml, "application/xml");
      var mathText = inputTree.getElementsByTagNameNS(
        "http://schemas.openxmlformats.org/officeDocument/2006/math", "t");
      var lastMathText = mathText.length ? mathText[mathText.length - 1].textContent : "";
      if (insertedEnd > start && lastMathText && !/\s$/.test(lastMathText)) {
        var spacer = doc.Range(insertedEnd - 1, insertedEnd);
        if (spacer.Text === " ") {
          spacer.Delete();
          insertedEnd--;
          wpsLog("InsertOmmlToSelection: removed imported spacer");
        }
      }
    }
    g_editRangeStart = null;
    g_editRangeEnd = null;
    g_editTargetRange = null;

    // Inline formatting is best-effort; break cleanup must not depend on
    // OMaths support or the range returned by a particular WPS build.
    try {
      var equation = null;
      if (range.OMaths && range.OMaths.Count > 0) {
        equation = range.OMaths.Item(1);
      } else if (doc.OMaths) {
        for (var i = 1; i <= doc.OMaths.Count; i++) {
          var candidate = doc.OMaths.Item(i);
          if (candidate.Range.Start >= start && candidate.Range.Start <= start + 1) {
            equation = candidate;
            break;
          }
        }
      }
      if (equation) {
        equation.Type = 1; // wdOMathInline
        if (equation.Range.Font) equation.Range.Font.Position = 0;
      }
    } catch (formatError) {
      wpsLog("InsertOmmlToSelection: optional inline formatting: " + formatError);
    }
    var end = insertedEnd;
    if (typeof end === "number" && end >= start) {
      doc.Range(end, end).Select();
      if (app.Selection && app.Selection.Font) app.Selection.Font.Position = 0;
    }
    return true;
  } catch (error) {
    var errMsg = (error && error.message) ? error.message : String(error);
    wpsLog("InsertOmmlToSelection: " + errMsg);
    reportClientError({
      action_id: continuation && continuation.actionId,
      session_id: continuation && continuation.sessionId,
      operation: (continuation && continuation.operation) || "insert",
      stage: "dom_insert",
      message: errMsg
    });
    alert("Failed to insert OMML equation: " + errMsg);
  }
}

/**
 * Insert a complete MathType object: OLE/MTEF plus EMF/MTEF preview.
 */
function InsertMathTypeEquation(waitData) {
  g_lastInsertError = "";
  try {
    var app = wps.Application;
    var doc = app ? app.ActiveDocument : null;
    var sel = app ? app.Selection : null;
    if (!doc) {
      g_lastInsertError = "No active document.";
      return false;
    }

    wpsLog("InsertMathTypeEquation: start. editRangeStart=" + g_editRangeStart + ", editRangeEnd=" + g_editRangeEnd);

    var isEdit = (g_editRangeStart !== null && g_editRangeEnd !== null);
    var targetRange = null;

    if (isEdit) {
      try {
        targetRange = doc.Range(g_editRangeStart, g_editRangeEnd);
        wpsLog("InsertMathTypeEquation: targeting edit range [" + g_editRangeStart + ".." + g_editRangeEnd + "]");
      } catch (e) {
        wpsLog("InsertMathTypeEquation: error getting edit range: " + e);
      }
    }
    g_editRangeStart = null;
    g_editRangeEnd = null;
    g_editTargetRange = null;

    if (!targetRange) {
      targetRange = sel ? sel.Range : null;
    }
    if (!targetRange) {
      g_lastInsertError = "No target range or selection available.";
      return false;
    }

    var continuationFont = g_continuationSession && continuationSessionIsCurrent(g_continuationSession)
      ? g_continuationSession.font : continuationFontForRange(targetRange, isEdit);
    var pic = insertMathTypeAtDocRange(doc, targetRange, waitData, true, null, continuationFont);
    if (!pic) {
      g_lastInsertError = "Missing or invalid MathType OLE Flat OPC package.";
      return false;
    }
    refreshToggleScreen(doc, true);
    return true;
  } catch (err) {
    g_lastInsertError = (err && err.message) ? err.message : String(err);
    wpsLog("InsertMathTypeEquation: unhandled error: " + g_lastInsertError);
    return false;
  }
}

/**
 * Helper: Bring running desktop editor window to front via local HTTP bridge.
 * Instant, non-blocking, and never spawns redundant background processes.
 */
function LaunchDesktopEditor(param) {
  var sessionId = param === "batch" ? "" : (param || "");
  ajaxPost(
    BRIDGE_URL + "/window/show",
    JSON.stringify({ session_id: sessionId, tab: param === "batch" ? "batch" : "editor" }),
    function () {}
  );
}

/**
 * Helper: Cold-start desktop editor if bridge daemon is not running.
 */
function ColdStartDesktopEditor() {
  // Once the registered native desktop starts, ensureBridgeRunning retries
  // the original bridge request.
  var uri = "eqntide://open";

  // WPS exposes OAAssist on Application in some Linux builds, rather than
  // directly on wps. Resolve each supported application object separately.
  var assistants = [];
  try { assistants.push(wps.OAAssist); } catch (_) {}
  try { assistants.push(wps.Application.OAAssist); } catch (_) {}
  try { assistants.push(window.Application.OAAssist); } catch (_) {}
  try { assistants.push(wps.WpsApplication().OAAssist); } catch (_) {}
  for (var i = 0; i < assistants.length; i++) {
    try {
      if (assistants[i] && typeof assistants[i].ShellExecute === "function") {
        // The installer/portable registration owns the executable location on
        // Windows and Linux. Prefer the registered URI.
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

  // WPS may silently ignore ShellExecute on Linux. Always invoke the registered
  // URI handler too; the native desktop's single-instance IPC prevents duplicate windows.
  try {
    var a = document.createElement("a");
    a.href = uri;
    a.style.display = "none";
    document.body.appendChild(a);
    a.click();
    setTimeout(function () {
      try {
        document.body.removeChild(a);
      } catch (_) {}
    }, 1000);
  } catch (_) {}
}

/**
 * Helper: Long-poll wait for session result
 */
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

/**
 * Standard AJAX POST
 */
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
