// wps-slides: ribbon responsibilities.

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
  if (g_slideMutating) return;
  validateActionOwner();
  if (g_activatingEquationTab) return;
  if (g_equationTabTimer !== null) clearTimeout(g_equationTabTimer);
  g_equationTabTimer = null;
  try {
    var key = equationTabSelectionKey(selection || getSelection());
    if (key !== g_lastEquationTabSelection) g_lastEquationTabSelection = null;
    if (!key || key === g_lastEquationTabSelection) return;
    g_equationTabTimer = setTimeout(function () {
      g_equationTabTimer = null;
      if (g_slideMutating) return;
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
      try { eventApi.AddApiEventListener("WindowActivate", validateActionOwner); } catch (_) {}
      try { eventApi.AddApiEventListener("WindowDeactivate", onWindowDeactivateOwnerCheck); } catch (_) {}
      try { eventApi.AddApiEventListener("PresentationOpen", validateActionOwner); } catch (_) {}
      try { eventApi.AddApiEventListener("PresentationClose", onActionOwnerClose); } catch (_) {}
      g_eventListenerRegistered = true;
    }
  } catch (_) {}
}

function hostOnAddinLoad(ribbonUI) {
  g_ribbonUI = ribbonUI;
  initAppEventListeners();
  console.log("EqnTide WPS Slides JS Add-in loaded successfully.");
}

/** Provide icon images for Ribbon buttons. */
function hostGetImage(control) {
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
function hostOnAction(control) {
  var controlId = control && control.Id;
  var operation = controlId === "btnInsertEquation" ? "insert" : controlId === "btnEditEquation" ? "edit" : controlId === "btnToggleLatex" ? "toggle_tex" : null;
  var action = operation ? beginOfficeAction(operation) : null;
  if (operation && !action) return;
  var editSelection = null;
  try {
    if (controlId === "btnInsertEquation") {
      var insertContext = captureInsertContext();
      Object.keys(insertContext).forEach(function (name) { action[name] = insertContext[name]; });
    } else if (controlId === "btnEditEquation" || controlId === "btnToggleLatex") {
      editSelection = captureEditSelection();
      action.slide = currentSlide() || (editSelection.text && editSelection.text.slide) ||
        (editSelection.shapes && editSelection.shapes.length > 0 && shapeSlide(editSelection.shapes[0])) || null;
      editSelection.actionContext = action;
      action.clickSelection = editSelection;
    }
  } catch (error) {
    failOfficeAction(action, error && error.message ? error.message : String(error));
    return;
  }
  setTimeout(function () {
    if (action && !actionIsCurrent(action)) return;
    switch (controlId) {
      case "btnInsertEquation":
        InsertEquation(action);
        break;
      case "btnEditEquation":
        EditEquation(editSelection);
        break;
      case "btnToggleLatex":
        ToggleLatex(action);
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

function OpenBatchConverter() {
  ensureBridgeRunning(function () {
    LaunchDesktopEditor("batch");
  });
}

EqnTideModules.register("ribbon", "metadata");
