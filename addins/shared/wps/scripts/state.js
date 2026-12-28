// Shared bridge bounds, action state, and load-order checks.
var BRIDGE_URL = "http://127.0.0.1:17890";
var BRIDGE_TOKEN_HEADER = "X-EqnTide-Token";
var MAX_LATEX_SPAN = 2000;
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
var g_eventListenerRegistered = false;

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
