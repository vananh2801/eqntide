// Independent progress task pane.
var progress = document.getElementById("progress");
var pollTimer = null;
function stopPolling() {
  if (pollTimer !== null) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}
function refreshProgress() {
  var message = wps.PluginStorage.getItem("eqntide.toggleProgress") || "";
  if (progress.textContent !== message) progress.textContent = message;
  if (!message || (typeof document !== "undefined" && document.hidden)) {
    stopPolling();
  }
}
function startPolling() {
  refreshProgress();
  if (pollTimer === null && (wps.PluginStorage.getItem("eqntide.toggleProgress") || "") &&
      !(typeof document !== "undefined" && document.hidden)) {
    pollTimer = setInterval(refreshProgress, 250);
  }
}
startPolling();
if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
  window.addEventListener("storage", function (ev) {
    if (!ev || !ev.key || ev.key === "eqntide.toggleProgress") startPolling();
  });
  window.addEventListener("pagehide", stopPolling);
  window.addEventListener("unload", stopPolling);
}
if (typeof document !== "undefined" && typeof document.addEventListener === "function") {
  document.addEventListener("visibilitychange", function () {
    if (document.hidden) stopPolling();
    else startPolling();
  });
}
