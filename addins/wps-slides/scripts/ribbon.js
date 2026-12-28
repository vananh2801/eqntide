// wps-slides: ribbon responsibilities.

/** Validate active action ownership without switching the active Ribbon tab. */
function onWindowSelectionChange() {
  if (g_slideMutating) return;
  validateActionOwner();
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
  getEqnTideLanguage();
  initAppEventListeners();
  if (typeof console !== "undefined" && console && typeof console.log === "function") console.log("EqnTide WPS Slides JS Add-in loaded successfully.");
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
 * Main Ribbon action dispatcher. Uses setTimeout(..., 0) so the ribbon callback
 * returns immediately to WPS and never blocks the Ribbon thread.
 */
function hostOnAction(control) {
  var controlId = control && control.Id;
  var operation = {
    btnInsertEquation: "insert", btnEditEquation: "edit", btnToggleLatex: "toggle_tex",
    btnInsertTikz: "insert", btnEditTikz: "edit", btnToggleTikz: "toggle_tikz"
  }[controlId];
  var action = operation ? beginOfficeAction(operation) : null;
  if (operation && !action) return;
  var editSelection = null;
  try {
    if (controlId === "btnInsertEquation") {
      var insertContext = captureInsertContext();
      Object.keys(insertContext).forEach(function (name) { action[name] = insertContext[name]; });
    } else if (controlId === "btnInsertTikz") {
      captureSlideTikzInsert(action);
    } else if (controlId === "btnEditEquation" || controlId === "btnEditTikz" ||
               controlId === "btnToggleLatex" || controlId === "btnToggleTikz") {
      if (controlId === "btnEditTikz") action.kind = "tikz";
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

// ---------------------------------------------------------------------------
// Equation insertion (picture / OMML)
// ---------------------------------------------------------------------------

function OpenBatchConverter() {
  ensureBridgeRunning(function () {
    LaunchDesktopEditor("batch");
  });
}

EqnTideModules.register("ribbon", "metadata");
