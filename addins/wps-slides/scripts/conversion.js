// wps-slides: conversion responsibilities.

function newSummary() {
  return { found: 0, converted: 0, skipped: 0, errors: [] };
}

function reportSummary(summary) {
  if (summary.recoveryRequired || summary.sourceConflict) summary.skipped = Math.max(summary.skipped, summary.found - summary.converted);
  g_lastToggleSummary = summary;
  wpsLog("Toggle LaTeX: found " + summary.found + ", converted " + summary.converted + ", skipped " + summary.skipped);
  if (summary.found === 0 && summary.errors.length === 0) {
    notifyEqnTide({ code: "toggle_nothing_found", level: "info", message: "Place the cursor inside a delimited LaTeX formula or select an EqnTide equation." });
  } else if (summary.skipped > 0 || summary.errors.length > 0) {
    var stopped = summary.recoveryRequired || summary.sourceConflict;
    notifyEqnTide({
      code: stopped ? "toggle_recovery_stopped" : (summary.converted === 0 ? "toggle_failed" : "toggle_partial"),
      level: stopped || summary.converted === 0 ? "error" : "warning",
      message: stopped ? "Toggle LaTeX stopped because the slide changed or host recovery was required."
        : (summary.converted === 0 ? "Toggle LaTeX could not convert any formulas."
          : "Toggle LaTeX completed with skipped items or errors."),
      stats: { found: summary.found, converted: summary.converted, skipped: summary.skipped },
      detail: summary.errors.slice(0, 3).join("\n"),
      operation: "toggle_tex"
    });
  }
}

/** Create a source textbox at the given coordinates. */
function addSlideSourceTextbox(slide, text, left, top, width, fontPt, height) {
  var originalCount = Number(slide.Shapes.Count);
  var boxWidth = Math.max((width || 0) + 24, 140);
  var boxHeight = Math.max((height || 0) + 12, Math.max(fontPt * 1.5, 36));
  var box = slide.Shapes.AddTextbox(MSO_TEXT_ORIENTATION_HORIZONTAL, left, top, boxWidth, boxHeight);
  if (!box || Number(slide.Shapes.Count) !== originalCount + 1 || !shapeIsAt(slide, box, originalCount + 1)) {
    throw new Error("The host did not create a new text box.");
  }
  if (!isFinite(box.Left) || !isFinite(box.Top) || Math.abs(box.Left - left) > 0.5 || Math.abs(box.Top - top) > 0.5) {
    throw new Error("The replacement text box's position could not be verified.");
  }
  var normalized = String(text).replace(/\r\n|\n/g, "\r");
  box.TextFrame.TextRange.Text = normalized;
  box.TextFrame.TextRange.Font.Size = fontPt;
  var actual = String(box.TextFrame.TextRange.Text || "").replace(/\r\n|\n/g, "\r");
  if (actual !== normalized) throw new Error("The replacement text could not be verified.");
  try { box.TextFrame.WordWrap = true; } catch (_) {}
  try { box.TextFrame.AutoSize = 1; } catch (_) {}
  return box;
}

function addLatexTextbox(slide, latex, left, top, width, fontPt, height) {
  var delimiter = /[\r\n\v]/.test(latex) ? "$$" : "$";
  return addSlideSourceTextbox(slide, delimiter + latex + delimiter, left, top, width, fontPt, height);
}

function applyEquationShapeToLatex(shape, meta, latex, summary, actionId, selectBox, snapshot, actionContext) {
  if (!latex) {
    summary.skipped++;
    summary.errors.push("No LaTeX source stored for an equation shape.");
    return;
  }
  try {
    var slide = shapeSlide(shape);
    var ctx = { slide: slide, replaceShape: shape, sourceSnapshot: snapshot, actionContext: actionContext };
    var box = withSlideMutation(ctx, function () {
      return addLatexTextbox(slide, latex, shape.Left, shape.Top, shape.Width, meta.fontPt, shape.Height);
    });
    if (selectBox !== false) {
      try { box.Select(); } catch (_) {}
    }
    summary.converted++;
  } catch (error) {
    var errMsg = error && error.message ? error.message : String(error);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "shape_to_latex",
      message: errMsg,
      context_preview: latex
    });
    summary.skipped++;
    summary.errors.push(errMsg);
    if (error.eqntideRecoveryRequired) summary.recoveryRequired = true;
    if (error.eqntideSourceConflict || /Source conflict/.test(error.message)) summary.sourceConflict = true;
  }
}

function applyConvertedLatexResult(item, res, summary, actionId) {
  try { applyPreparedLatexResult(item, res, summary, actionId); }
  catch (error) {
    summary.skipped++;
    summary.errors.push(error.message || String(error));
    if (error.eqntideSourceConflict || /Source conflict/.test(error.message)) summary.sourceConflict = true;
    if (error.eqntideRecoveryRequired) summary.recoveryRequired = true;
  }
}

function applyPreparedLatexResult(item, res, summary, actionId) {
  if (!res || !res.ok || res.status !== 200) {
    summary.skipped++;
    var status = res ? res.status : 0;
    var errText = (res && res.error) || "conversion failed";
    summary.errors.push(status === 422 ? "Unsupported or invalid LaTeX: " + item.match.latex : "Bridge error " + status + ": " + errText);
    return;
  }
  var source = item.source;
  validateSlideSource(source.snapshot);
  var match = item.match;
  var fontPt = item.font_pt;
  var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
  var replacer = spanReplacer(source.full, match.start, match.raw);
  var ctx = {
    actionId: actionId,
    operation: "toggle_tex",
    suppressAlert: true,
    selectPlaced: item.selectPlaced !== false,
    slide: source.slide,
    sourceShape: source.shape,
    sourceSnapshot: source.snapshot,
    actionContext: source.actionContext,
    left: bounds.left,
    top: bounds.top,
    latex: match.latex,
    fontPt: fontPt,
    recoverySnapshot: replacer.recoverySnapshot,
    removeSpan: replacer.removeSpan,
    restoreSpan: replacer.restoreSpan,
    afterInsert: function (placed) {
      if (!placed.inline) dropEmptyTextbox(source.shape, source.full);
    }
  };
  var waitData = {
    status: "ready",
    target_mode: "mathtype",
    mathml: res.mathml,
    latex: res.latex || match.latex,
    emf_path: res.emf_path,
    png_path: res.png_path,
    pptx_path: res.pptx_path,
    width_pt: res.width_pt,
    height_pt: res.height_pt,
    depth_pt: res.depth_pt,
    font_pt: fontPt
  };
  if (HandleSessionResult(waitData, ctx)) {
    summary.converted++;
    source.snapshot.text = shapeText(source.shape);
  } else {
    summary.skipped++;
    summary.errors.push(ctx.errorMessage || ("Could not insert converted equation for: " + match.latex));
    if (ctx.recoveryRequired) summary.recoveryRequired = true;
    if (ctx.sourceConflict) summary.sourceConflict = true;
  }
}


EqnTideModules.register("conversion", "editing");
