// Resolve EqnTide data files in the order used by the host.

function getWpsEnvironmentPaths() {
  var env = typeof wps !== "undefined" && wps && wps.Env;
  var paths = { home: "", temp: "" };
  if (!env) return paths;
  try {
    if (typeof env.GetHomePath === "function") paths.home = String(env.GetHomePath() || "");
  } catch (_) {}
  try {
    if (typeof env.GetTempPath === "function") paths.temp = String(env.GetTempPath() || "");
  } catch (_) {}
  return paths;
}

function isWindowsWpsHost(paths) {
  try {
    if (typeof navigator !== "undefined" && /win/i.test(navigator.platform || "")) return true;
  } catch (_) {}
  try {
    paths = paths || getWpsEnvironmentPaths();
    return /^[A-Za-z]:[\\/]/.test(paths.home) || /^[A-Za-z]:[\\/]/.test(paths.temp);
  } catch (_) { return false; }
}

function getEqnTideDataFileCandidates(filename) {
  var paths = getWpsEnvironmentPaths();
  var homePath = paths.home;
  var tempPath = paths.temp;
  var candidates = [];
  function pushCandidate(candidatePath) {
    if (candidates.indexOf(candidatePath) === -1) candidates.push(candidatePath);
  }
  if (homePath) {
    homePath = homePath.replace(/\/+$/, "");
    var macPath = homePath + "/Library/Application Support/com.eqntide.EqnTide/" + filename;
    if (typeof navigator !== "undefined" && /mac/i.test(navigator.platform || "")) pushCandidate(macPath);
    pushCandidate(homePath + "/.local/share/eqntide/" + filename);
    pushCandidate(macPath);
  }
  if (isWindowsWpsHost(paths)) {
    if (tempPath) {
      var localApp = tempPath.replace(/[\\/]+Temp[\\/]?$/i, "");
      if (localApp && localApp !== tempPath) {
        pushCandidate(localApp.replace(/\//g, "\\") + "\\eqntide\\EqnTide\\data\\" + filename);
      }
    }
    if (homePath) {
      var winHome = homePath.replace(/[\\/]+$/, "").replace(/\//g, "\\");
      if (winHome) pushCandidate(winHome + "\\AppData\\Local\\eqntide\\EqnTide\\data\\" + filename);
    }
  }
  return candidates;
}

EqnTideModules.register("data_paths", "state");
