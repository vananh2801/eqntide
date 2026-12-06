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
var SESSION_WAIT_TIMEOUT_SECONDS = 300;
var SESSION_WAIT_XHR_TIMEOUT_MS = 315000;
var MAX_SESSION_TRANSPORT_RETRIES = 3;
var SESSION_RETRY_BACKOFF_MS = [250, 1000, 2000];
var g_actionGeneration = 0;
var g_currentAction = null;
var g_currentBatchAction = null;
var g_currentSessionId = null;
var g_currentWaitXhr = null;
var g_lastToggleSummary = null;
var g_toggleBatchActive = false;
var g_slideMutating = false;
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
