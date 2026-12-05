// wps-slides constants, communication bounds, and per-host state.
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

// Each host ships its own ordinary scripts; registration catches missing/reordered files.
var EqnTideModules = {
  loaded: ["state"],
  register: function (name, previous) {
    if (this.loaded[this.loaded.length - 1] !== previous) {
      throw new Error("EqnTide script order: " + name + " requires " + previous);
    }
    this.loaded.push(name);
  }
};
