// Independent progress task pane.
var progress = document.getElementById("progress");
function refreshProgress() {
  var message = wps.PluginStorage.getItem("eqntide.toggleProgress") || "";
  if (progress.textContent !== message) progress.textContent = message;
}
refreshProgress();
setInterval(refreshProgress, 250);
