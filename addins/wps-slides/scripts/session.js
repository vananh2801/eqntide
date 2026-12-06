// Start one editing session owned by the action captured before bridge startup.

function openSessionAndWait(payload, context) {
  context = context || beginOfficeAction(payload.operation || "insert");
  if (!context || !actionIsCurrent(context)) return;
  requestEditingSession(payload, context, function (waitData) { HandleSessionResult(waitData, context); });
}

EqnTideModules.register("session", "actions");
