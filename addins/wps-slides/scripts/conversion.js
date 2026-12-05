// wps-slides: conversion responsibilities.

function newSummary() {
  return { found: 0, converted: 0, skipped: 0, errors: [] };
}

function reportSummary(summary) {
  g_lastToggleSummary = summary;
  wpsLog("Toggle LaTeX: found " + summary.found + ", converted " + summary.converted + ", skipped " + summary.skipped);
  if (summary.found === 0) {
    alert("No EqnTide equations or LaTeX formulas found in the selection.");
  } else if (summary.skipped > 0) {
    alert(
      "Toggle LaTeX summary: found " + summary.found + ", converted " + summary.converted + ", skipped " + summary.skipped + ".\n" +
      "Formulas that could not be converted were left unchanged.\n" + summary.errors.slice(0, 3).join("\n")
    );
  }
}

/** Create a `$latex$` textbox at the given coordinates. */
function addLatexTextbox(slide, latex, left, top, width, fontPt) {
  var box = slide.Shapes.AddTextbox(MSO_TEXT_ORIENTATION_HORIZONTAL, left, top, Math.max(width || 0, 120), Math.max(fontPt * 1.5, 24));
  box.TextFrame.TextRange.Text = "$" + latex + "$";
  try { box.TextFrame.TextRange.Font.Size = fontPt; } catch (_) {}
  try { box.TextFrame.WordWrap = false; } catch (_) {}
  return box;
}

function applyEquationShapeToLatex(shape, meta, latex, summary, actionId, selectBox) {
  if (!latex) {
    summary.skipped++;
    summary.errors.push("No LaTeX source stored for an equation shape.");
    return;
  }
  try {
    var slide = shapeSlide(shape);
    var box = addLatexTextbox(slide, latex, shape.Left, shape.Top, shape.Width, meta.fontPt);
    shape.Delete();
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
  }
}

function applyConvertedLatexResult(item, res, summary, actionId) {
  if (!res || !res.ok || res.status !== 200) {
    summary.skipped++;
    var status = res ? res.status : 0;
    var errText = (res && res.error) || "conversion failed";
    summary.errors.push(status === 422 ? "Unsupported or invalid LaTeX: " + item.match.latex : "Bridge error " + status + ": " + errText);
    return;
  }
  var source = item.source;
  var match = item.match;
  var fontPt = item.font_pt;
  var bounds = boundOf(charactersRange(source.full, match.start, match.end - match.start), source.shape);
  var replacer = spanReplacer(source.full, match.start, match.raw);
  var ctx = {
    actionId: actionId,
    operation: "toggle_tex",
    suppressAlert: true,
    slide: source.slide,
    left: bounds.left,
    top: bounds.top,
    latex: match.latex,
    fontPt: fontPt,
    removeSpan: function () {
      replacer.removeSpan();
      ctx.inlineRange = charactersRange(source.full, match.start, 0);
    },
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
  } else {
    summary.skipped++;
    summary.errors.push("Could not insert converted equation for: " + match.latex);
  }
}


EqnTideModules.register("conversion", "editing");
