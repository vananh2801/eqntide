// wps-docs constants, communication bounds, and per-host state.
var BRIDGE_URL = "http://127.0.0.1:17890";
var BRIDGE_TOKEN_HEADER = "X-EqnTide-Token";
var SOURCE_APP = "wps_writer";
var MAX_BATCH_CHUNK_ITEMS = 8;
var MAX_BATCH_CHUNK_BYTES = 1024 * 1024;
var MAX_LATEX_SPAN = 2000;
var g_bridgeToken = null;
var g_ribbonUI = null;
var g_lastInsertError = "";
var SESSION_WAIT_TIMEOUT_SECONDS = 300;
var SESSION_WAIT_XHR_TIMEOUT_MS = 315000;
var MAX_SESSION_TRANSPORT_RETRIES = 3;
var SESSION_RETRY_BACKOFF_MS = [250, 1000, 2000];
var g_actionGeneration = 0;
var g_currentAction = null;
var g_currentBatchAction = null;
var g_currentSessionId = null;
var g_currentWaitXhr = null;
var g_eventListenerRegistered = false;
var g_equationTabTimer = null;
var g_lastEquationTabSelection = null;
var g_activatingEquationTab = false;
var BATCH_DOM_CHUNK_SIZE = 10;
var g_latexBatchActive = false;
var g_latexBatchMutating = false;
var g_toggleDocumentChanged = false;
var g_writerRecoveryRequired = null;
var TOGGLE_PROGRESS_KEY = "eqntide.toggleProgress";
var g_toggleProgressPane = null;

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
