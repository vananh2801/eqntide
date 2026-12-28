// Global WPS Ribbon entry points. Load the ordered scripts in index.html first.
EqnTideModules.register("main", "toggle");

function OnAddinLoad(ribbonUI) { return hostOnAddinLoad(ribbonUI); }
function GetImage(control) { return hostGetImage(control); }
function OnAction(control) { return hostOnAction(control); }

function GetLabel(control) { return hostGetLabel(control); }
function GetScreentip(control) { return hostGetScreentip(control); }
function GetSupertip(control) { return hostGetSupertip(control); }
