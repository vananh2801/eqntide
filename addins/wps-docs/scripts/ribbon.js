// wps-docs: ribbon responsibilities.

function getEventApi() {
  if (typeof wps === "undefined" || !wps) return null;
  return wps.ApiEvent || (wps.Application && wps.Application.ApiEvent) || null;
}

function classifyDoubleClickEquationTarget(selection, app) {
  if (!selection) return null;
  if (selectedWriterTikzPicture(selection)) return "tikz";
  // Never intercept native OMML equations.
  try {
    if (selection.OMaths && selection.OMaths.Count > 0) return null;
    if (selection.Range && selection.Range.OMaths && selection.Range.OMaths.Count > 0) return null;
  } catch (_) {}

  var selStart = typeof selection.Start === "number"
    ? selection.Start
    : (selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : null);
  var selEnd = typeof selection.End === "number"
    ? selection.End
    : (selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : null);
  if (selStart === null || selEnd === null || selStart === selEnd) return null;

  var shapes = null;
  try { shapes = selection.InlineShapes; } catch (_) {}
  if (!shapes || shapes.Count === 0) {
    try { shapes = selection.Range && selection.Range.InlineShapes; } catch (_) {}
  }

  if (shapes && shapes.Count > 1) return null;
  if (shapes && shapes.Count === 1) {
    var picture = shapes.Item(1);
    if (!picture || !picture.Range) return null;
    var picStart = picture.Range.Start;
    var picEnd = picture.Range.End;
    if (typeof picStart === "number" && typeof picEnd === "number") {
      if (selStart > picStart || selEnd < picEnd) return null;
      if (selStart !== picStart || selEnd !== picEnd) {
        // Allow an enclosing EMBED Equation field span, but reject arbitrary text spans.
        var spanLen = selEnd - selStart;
        if (spanLen > 128) return null;
      }
    }

    var shapeType = 0;
    try {
      if (typeof picture.Type === "number") shapeType = picture.Type;
    } catch (_) {}

    // 1. Check OLE ProgID first (EqnTide MathType OLE shapes also carry alt="EqnTide equation").
    try {
      var progId = picture.OLEFormat && picture.OLEFormat.ProgID ? String(picture.OLEFormat.ProgID) : "";
      if (progId) {
        return /^(Equation\.|MathType)/i.test(progId) ? "ole" : null;
      }
    } catch (_) {}

    if (readTikzTag(picture)) return null;
    var altText = "";
    try { altText = String(picture.AlternativeText || ""); } catch (_) {}

    // Fast path for non-OLE pictures tagged by EqnTide.
    if ((shapeType === 3 || shapeType === 4) && altText === "EqnTide equation") {
      return "emf";
    }
    // Non-picture, non-OLE inline shapes (charts, controls, SmartArt) are never equations.
    if (shapeType > 0 && shapeType !== 1 && shapeType !== 2 && shapeType !== 3 && shapeType !== 4) {
      return null;
    }

    var xml = "";
    try { xml = compactFlatOpcXml(picture.Range.WordOpenXML || ""); } catch (_) {}
    if (/ProgID\s*=\s*["'](?:Equation\.|MathType)/i.test(xml)) return "ole";
    if (/ProgID\s*=\s*["'][^"']+["']/i.test(xml)) return null;
    if (altText === "EqnTide equation") return "emf";

    // Standalone AddPicture equations have no OLE object: identify embedded MathType comment.
    var binary = /<(?:[\w.-]+:)?binaryData\b[^>]*>([\s\S]*?)<\/(?:[\w.-]+:)?binaryData\s*>/g;
    var match;
    while ((match = binary.exec(xml)) !== null) {
      try {
        if (atob(match[1].replace(/\s/g, "")).indexOf("AppsMFCC") >= 0) return "emf";
      } catch (_) {}
    }
    return null;
  }

  // Fallback for reopened WPS MathType EMBED fields when InlineShapes is empty.
  if (typeof findMathTypeFieldTargetsInRange === "function") {
    try {
      var doc = app && app.ActiveDocument;
      if (doc) {
        var fieldTargets = findMathTypeFieldTargetsInRange(selection.Range || selection, doc);
        if (fieldTargets.length === 1 &&
            fieldTargets[0].sourceRange &&
            fieldTargets[0].sourceRange.Start === selStart &&
            fieldTargets[0].sourceRange.End === selEnd) {
          return "ole";
        }
      }
    } catch (_) {}
  }
  return null;
}

function onWindowBeforeDoubleClick(selection) {
  if (g_latexBatchMutating) return;
  if (typeof officeActionIsBusy === "function" && officeActionIsBusy()) return;
  if (g_currentAction && !g_currentAction.terminal) return;
  try {
    var app = wps.Application;
    var targetSelection = selection || (app && app.Selection);
    var kind = classifyDoubleClickEquationTarget(targetSelection, app);
    if (!kind) return;
    if (kind === "ole" && isMathTypeOleServerInstalledSync()) return;

    var eventApi = getEventApi();
    if (eventApi) {
      try { eventApi.Cancel = true; } catch (_) {}
    }
    if (wps && wps.ApiEvent && wps.ApiEvent !== eventApi) {
      try { wps.ApiEvent.Cancel = true; } catch (_) {}
    }

    var action = beginOfficeAction("edit");
    if (!action) return;
    try {
      captureWriterActionTarget(action, "edit", kind === "tikz" ? targetSelection : null);
    } catch (error) {
      failOfficeAction(action, error && error.message ? error.message : String(error));
      return;
    }
    setTimeout(function () {
      if (!actionIsCurrent(action)) return;
      EditEquation(action);
    }, 0);
  } catch (err) {
    wpsLog("onWindowBeforeDoubleClick error: " + (err && err.message ? err.message : String(err)));
  }
}

function onWindowSelectionChange(selection) {
  if (g_latexBatchMutating) return;
  validateActionOwner();
  if (typeof repairReopenedMathTypeFieldEndBaseline === "function") {
    repairReopenedMathTypeFieldEndBaseline(selection);
  }
}

function onWindowActivate() {
  validateActionOwner();
  refreshHostCapabilities(false);
}

function onDocumentChange() {
  if (g_latexBatchMutating) return;
  validateActionOwner();
  if (g_latexBatchActive) g_toggleDocumentChanged = true;
}

function initAppEventListeners() {
  if (g_eventListenerRegistered) return;
  try {
    var eventApi = getEventApi();
    if (eventApi && typeof eventApi.AddApiEventListener === "function") {
      eventApi.AddApiEventListener("WindowSelectionChange", onWindowSelectionChange);
      try { eventApi.AddApiEventListener("WindowBeforeDoubleClick", onWindowBeforeDoubleClick); } catch (_) {}
      eventApi.AddApiEventListener("DocumentChange", onDocumentChange);
      try { eventApi.AddApiEventListener("WindowActivate", onWindowActivate); } catch (_) {}
      try { eventApi.AddApiEventListener("WindowDeactivate", onWindowDeactivateOwnerCheck); } catch (_) {}
      try { eventApi.AddApiEventListener("DocumentBeforeClose", onActionOwnerClose); } catch (_) {}
      g_eventListenerRegistered = true;
      wpsLog("Attached WindowSelectionChange, WindowBeforeDoubleClick, and DocumentChange event listeners");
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
function hostOnAddinLoad(ribbonUI) {
  g_ribbonUI = ribbonUI;
  getEqnTideLanguage();
  if (typeof console !== "undefined" && console && typeof console.log === "function") console.log("EqnTide WPS JS Add-in loaded successfully.");
  unloadWordStartupTemplate();
  initAppEventListeners();
  refreshHostCapabilities(false);
}

try {
  unloadWordStartupTemplate();
  setTimeout(initAppEventListeners, 200);
} catch (_) {}


/**
 * Provide icon images for Ribbon buttons
 */
function hostGetImage(control) {
  var id = control && control.Id;
  switch (id) {
    case "btnInsertEquation":
      return "assets/icons/pencil-plus-32.png";
    case "btnEditEquation":
      return "assets/icons/edit-32.png";
    case "btnToggleLatex":
      return "assets/icons/tex-32.png";
    case "btnInsertTikz":
      return "assets/icons/photo-plus-32.png";
    case "btnEditTikz":
      return "assets/icons/photo-edit-32.png";
    case "btnToggleTikz":
      return "assets/icons/photo-code-32.png";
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
function hostOnAction(control) {
  initAppEventListeners();
  var controlId = control.Id;
  var operation = {
    btnInsertEquation: "insert", btnEditEquation: "edit", btnToggleLatex: "toggle_tex",
    btnInsertTikz: "insert", btnEditTikz: "edit", btnToggleTikz: "toggle_tikz"
  }[controlId];
  var action = operation ? beginOfficeAction(operation) : null;
  if (operation && !action) return;
  if (action) {
    if (controlId === "btnInsertTikz" || controlId === "btnEditTikz") action.kind = "tikz";
    try {
      if (controlId === "btnEditTikz") {
        captureWriterTikzEdit(action, wps.Application.Selection);
      } else {
        captureWriterActionTarget(action, operation);
      }
    }
    catch (error) { failOfficeAction(action, error.message || String(error)); return; }
  }
  setTimeout(function () {
    if (action && !actionIsCurrent(action)) return;
    switch (controlId) {
      case "btnInsertEquation":
        InsertEquation(action);
        break;
      case "btnEditEquation":
        EditEquation(action);
        break;
      case "btnToggleLatex":
        ToggleLatex(action);
        break;
      case "btnInsertTikz":
        InsertTikz(action);
        break;
      case "btnEditTikz":
        EditTikz(action);
        break;
      case "btnToggleTikz":
        ToggleTikz(action);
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

function OpenBatchConverter() {
  ensureBridgeRunning(function () {
    LaunchDesktopEditor("batch");
  });
}

/**
 * Import the selected output format. MathType always retains OLE plus EMF;
 * never degrade it to a standalone picture.
 */

EqnTideModules.register("ribbon", "session");
