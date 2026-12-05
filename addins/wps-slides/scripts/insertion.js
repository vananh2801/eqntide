// wps-slides: insertion responsibilities.

function addPictureShape(slide, path, left, top, width, height) {
  return slide.Shapes.AddPicture(path, false, true, left, top, width, height);
}

/** Insert a floating picture: emf_path first, png_path as automatic fallback. */
function insertPictureEquation(waitData, slide, left, top) {
  var width = typeof waitData.width_pt === "number" ? waitData.width_pt : -1;
  var height = typeof waitData.height_pt === "number" ? waitData.height_pt : -1;
  var candidates = [];
  if (waitData.emf_path) candidates.push(waitData.emf_path);
  if (waitData.png_path) candidates.push(waitData.png_path);
  var shape = null;
  var lastError = "";
  for (var i = 0; i < candidates.length && !shape; i++) {
    try {
      shape = addPictureShape(slide, candidates[i], left, top, width, height);
    } catch (error) {
      lastError = String(error);
      shape = null;
      wpsLog("AddPicture failed for " + candidates[i] + ": " + lastError);
    }
  }
  if (!shape) {
    throw new Error(lastError || "No picture path returned by EqnTide.");
  }
  try {
    if (typeof waitData.width_pt === "number") shape.Width = waitData.width_pt;
    if (typeof waitData.height_pt === "number") shape.Height = waitData.height_pt;
  } catch (_) {}
  applyMeta(shape, {
    mode: "mathtype",
    mathml: waitData.mathml,
    latex: waitData.latex,
    fontPt: waitData.font_pt,
    depthPt: waitData.depth_pt
  });
  cleanupTempFiles([waitData.emf_path, waitData.png_path]);
  return shape;
}

function insertEquationResult(waitData, ctx) {
  var slide = ctx.slide || currentSlide();
  if (!slide) throw new Error("No active slide.");
  var left = ctx.left;
  var top = ctx.top;
  if (typeof left !== "number" || typeof top !== "number") {
    var size = slideSize();
    left = typeof left === "number" ? left : size.width / 4;
    top = typeof top === "number" ? top : size.height / 3;
  }
  var mode = waitData.target_mode || (waitData.pptx_path || waitData.omml ? "omml" : "mathtype");
  var placed;
  if (mode === "omml") {
    throw new Error("OMML insertion is not supported in WPS Slides.");
  } else {
    placed = { inline: false, shape: insertPictureEquation(waitData, slide, left, top) };
  }
  if (placed.shape) {
    try { placed.shape.Select(); } catch (_) {}
  }
  return placed;
}

/** Apply a ready session result to the slide (insert, or replace the edited object). */
function HandleSessionResult(waitData, ctx) {
  if (!waitData || waitData.status !== "ready") return false;
  ctx = ctx || {};
  try {
    if (!waitData.target_mode) {
      waitData.target_mode = waitData.pptx_path || (waitData.omml && !waitData.emf_path) ? "omml" : "mathtype";
    }
    if (!waitData.latex && ctx.latex) waitData.latex = ctx.latex;
    if (!waitData.mathml && ctx.mathml) waitData.mathml = ctx.mathml;
    if (typeof waitData.font_pt !== "number" && typeof ctx.fontPt === "number") waitData.font_pt = ctx.fontPt;
    if (waitData.target_mode === "mathtype" && !waitData.emf_path && !waitData.png_path) {
      reportClientError({
        action_id: ctx.actionId,
        session_id: ctx.sessionId,
        operation: ctx.operation || "insert",
        stage: "handle_session_result",
        message: "EqnTide did not return an equation picture to insert.",
        context_preview: waitData.latex
      });
      if (!ctx.suppressAlert) alert("EqnTide did not return an equation picture to insert.");
      return false;
    }
    if (waitData.target_mode === "omml") {
      reportClientError({
        action_id: ctx.actionId,
        session_id: ctx.sessionId,
        operation: ctx.operation || "insert",
        stage: "handle_session_result",
        message: "OMML insertion is not supported in WPS Slides.",
        context_preview: waitData.latex
      });
      if (!ctx.suppressAlert) alert("OMML insertion is not supported in WPS Slides.");
      cleanupTempFiles([waitData.pptx_path]);
      return false;
    }
    if (ctx.removeSpan) ctx.removeSpan();
    var placed = insertEquationResult(waitData, ctx);
    ctx.placed = placed;
    if (ctx.replaceShape && (placed.shape || placed.inline)) deleteShapeQuietly(ctx.replaceShape);
    if (typeof ctx.afterInsert === "function") ctx.afterInsert(placed);
    return true;
  } catch (error) {
    if (ctx.restoreSpan) {
      try { ctx.restoreSpan(); } catch (_) {}
    }
    var errMsg = error && error.message ? error.message : String(error);
    wpsLog("HandleSessionResult: " + errMsg);
    reportClientError({
      action_id: ctx.actionId,
      session_id: ctx.sessionId,
      operation: ctx.operation || "insert",
      stage: "dom_insert",
      message: errMsg,
      context_preview: waitData.latex
    });
    if (!ctx.suppressAlert) alert("Failed to insert EqnTide equation: " + errMsg);
    return false;
  }
}

// ---------------------------------------------------------------------------
// Bridge LaTeX analysis & chunked batch conversion
// ---------------------------------------------------------------------------


EqnTideModules.register("insertion", "ribbon");
