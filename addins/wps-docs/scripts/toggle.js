// wps-docs: toggle responsibilities.

function ToggleLatex(captured) {
  var actionId = captured ? captured.actionId : newActionId();
  var action = captured || null;
  try {
    if (!captured && officeActionIsBusy()) { alert("An equation conversion is already running. Wait for it to finish."); return; }
    wpsLog("ToggleLatex clicked");
    var app = wps.Application;
    var selection = captured && captured.clickRange ? captured.clickRange : (app ? app.Selection : null);
    if (!selection) return;
    var doc = (captured && captured.document) || (app && app.ActiveDocument);
    if (!doc) return;
    doc = documentForSourceStory(doc, selection.Range || selection);
    action = beginOfficeAction("toggle_tex", captured);
    if (!action) return;
    if (!action.clickRange) captureWriterActionTarget(action, "toggle_tex");
    selection = action.clickRange;
    actionId = action.actionId;

    var selStart = (typeof selection.Start === "number") ? selection.Start
      : (selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : null);
    var selEnd = (typeof selection.End === "number") ? selection.End
      : (selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : null);
    var isRangeSelected = (selStart !== null && selEnd !== null && selStart !== selEnd);

    // ========================================================
    // CASE 1: User highlighted / selected a range (paragraph, sentence, etc.)
    // ========================================================
    if (isRangeSelected) {
      var selText = "";
      try { selText = selection.Text || ""; } catch (_) {}
      if (!selText && selection.Range) {
        try { selText = selection.Range.Text || ""; } catch (_) {}
      }
      var rangeSnapshot = {
        start: selStart,
        end: selEnd,
        fontPt: action.clickFont && isValidFontSizePt(action.clickFont.Size) ? action.clickFont.Size : getDocumentFontSize(selection.Range || selection),
        actionId: actionId,
        sourceRange: duplicateSourceRange(selection.Range || selection)
      };

      ensureBridgeRunning(guardOfficeCallback(action, function () {
        analyzeLatexRemote(selText, { mode: "delimited" }, guardOfficeCallback(action, function (err, analysis) {
          try {
            if (!toggleDocumentIsCurrent(doc)) return;
            if (err) {
              reportClientError({
                action_id: actionId,
                operation: "toggle_tex",
                stage: "analyze_latex",
                message: err,
                context_preview: selText
              });
              alert("Failed to analyze LaTeX in selection: " + err);
              return;
            }

            var latexMatches = analysis.matches.map(function (item) {
              return normalizeLatexMatch(item, 0);
            });

            if (latexMatches.length > 0) {
              wpsLog("ToggleLatex: range contains " + latexMatches.length + " LaTeX formulas -> converting to MathType");
              batchLatexToMathType(doc, selection, latexMatches, rangeSnapshot);
              return;
            }

            // Check for equations in the selection BEFORE bare-text LaTeX fallback so a
            // full-document selection containing prose + equations never collapses into one equation.
            var inspectRange = null;
            try { inspectRange = selection.Range || selection; } catch (_) {}
            if (!inspectRange) {
              try { inspectRange = doc.Range(selStart, selEnd); } catch (_) {}
            }
            var discoveryStarted = batchNow();
            var eqTargets = findAllEquationTargetsInRange(inspectRange, doc);
            wpsLog("ToggleLatex: equation discovery_ms=" + Math.round(batchNow() - discoveryStarted));
            if (eqTargets.length === 0) {
              var singleEq = findEquationTarget(selection, doc, false);
              if (singleEq) {
                var sXml = "";
                try { sXml = singleEq.WordOpenXML || ""; } catch (_) {}
                if (hasBatchEquationInXml(sXml)) {
                  var singleIsOmml = false;
                  var singleIsDisplay = false;
                  try {
                    if (singleEq.OMaths && singleEq.OMaths.Count > 0) {
                      singleIsOmml = true;
                      if (singleEq.OMaths.Item(1).ParentOMathPara) singleIsDisplay = true;
                    } else if (/<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(sXml)) {
                      singleIsOmml = true;
                      if (/<(?:[A-Za-z_][\w.-]*:)?oMathPara(?:\s|>)/.test(sXml)) singleIsDisplay = true;
                    }
                  } catch (_) {}
                  eqTargets.push({
                    start: singleEq.Start,
                    end: singleEq.End,
                    sourceRange: singleEq,
                    isDisplay: singleIsDisplay,
                    isOmml: singleIsOmml
                  });
                }
              }
            }

            if (eqTargets.length > 0) {
              wpsLog("ToggleLatex: range contains " + eqTargets.length + " equations -> converting to LaTeX");
              batchEquationToLatex(doc, selection, eqTargets, actionId);
              return;
            }

            function finishRangeWithBareCheck(isBare) {
              if (isBare) {
                var bareMatches = [{
                  start: 0,
                  end: selText.length,
                  raw: selText,
                  latex: selText.trim(),
                  isDisplay: false
                }];
                wpsLog("ToggleLatex: range is bare LaTeX -> converting to MathType");
                rangeSnapshot.moveCursorAfter = true;
                batchLatexToMathType(doc, selection, bareMatches, rangeSnapshot);
                return;
              }

              wpsLog("ToggleLatex: no equation or LaTeX found in selected range");
              var inventory = {};
              [inspectRange, doc].forEach(function (owner, ownerIndex) {
                ["InlineShapes", "OMaths", "Fields"].forEach(function (name) {
                  var key = (ownerIndex === 0 ? "range." : "document.") + name;
                  try {
                    var collection = owner && owner[name];
                    inventory[key] = collection ? Number(collection.Count) : "unavailable";
                  } catch (_) { inventory[key] = "unavailable"; }
                });
              });
              wpsLog("ToggleLatex: equation collection counts " + JSON.stringify(inventory));
              logMathTypeFieldDiagnostics(doc);
              alert("No equation or LaTeX code found in the selection!\n\nSelect text containing LaTeX ($...$) or an equation to convert.");
            }

            if (analysis.is_bare_latex) {
              finishRangeWithBareCheck(true);
              return;
            }
            var trimmedSel = selText.trim();
            if (!hasDelimitedLatexCue(selText) && trimmedSel.length > 0 && trimmedSel.length <= MAX_LATEX_SPAN) {
              analyzeLatexRemote(selText, { mode: "bare_check" }, guardOfficeCallback(action, function (bareErr, bareAnalysis) {
                try {
                  if (!toggleDocumentIsCurrent(doc)) return;
                  if (bareErr) {
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "analyze_latex",
                      message: bareErr,
                      context_preview: selText
                    });
                    alert("Failed to analyze LaTeX in selection: " + bareErr);
                    return;
                  }
                  finishRangeWithBareCheck(Boolean(bareAnalysis && bareAnalysis.is_bare_latex));
                } catch (bareRangeErr) {
                  var bareMsg = (bareRangeErr && bareRangeErr.message) ? bareRangeErr.message : String(bareRangeErr);
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "toggle_range",
                    message: bareMsg
                  });
                  alert("Toggle LaTeX failed: " + bareMsg);
                }
              }));
              return;
            }
            finishRangeWithBareCheck(false);
          } catch (rangeErr) {
            var rangeMsg = (rangeErr && rangeErr.message) ? rangeErr.message : String(rangeErr);
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "toggle_range",
              message: rangeMsg
            });
            alert("Toggle LaTeX failed: " + rangeMsg);
          }
        }));
      }), action);
      return;
    }

    // ========================================================
    // CASE 2: Selection is collapsed (single cursor insertion point)
    // ========================================================
    ensureBridgeRunning(guardOfficeCallback(action, function () {
      if (!toggleDocumentIsCurrent(doc)) return;
      detectEnclosingLatexAtCursor(doc, selection, guardOfficeCallback(action, function (detectErr, latexAtCursor) {
        try {
          if (!toggleDocumentIsCurrent(doc)) return;
          if (detectErr) {
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "analyze_latex",
              message: detectErr
            });
            alert("Failed to analyze LaTeX at cursor: " + detectErr);
            return;
          }

          // WPS can expose a clicked object even when Start and End are equal.
          var eqRange = (latexAtCursor && latexAtCursor.strictlyInside) ? null : (action.clickEquationTarget || findEquationTarget(selection, doc, false));
          var eqXml = "";

          if (eqRange) {
            try {
              if (eqRange.WordOpenXML && isEquationFlatOpcXml(eqRange.WordOpenXML)) {
                eqXml = compactFlatOpcXml(eqRange.WordOpenXML);
              }
            } catch (_) {}
          }

          if (eqXml && eqRange) {
            var eqIsOmml = null;
            try {
              if (eqRange.OMaths && eqRange.OMaths.Count > 0) eqIsOmml = true;
              else if (eqRange.InlineShapes && eqRange.InlineShapes.Count > 0) eqIsOmml = false;
              else if (/<(?:[A-Za-z_][\w.-]*:)?oMath(?:\s|>)/.test(eqXml)) eqIsOmml = true;
              else eqIsOmml = false;
            } catch (_) {}
            var eqFrom = eqIsOmml === true ? "flat_opc_omml"
              : (eqIsOmml === false ? "flat_opc_mathtype" : "auto");
            var equationSource = action.clickEquationSource || captureWriterSource(eqRange, action.document);
            var equationContinuationFont = continuationFontForRange(eqRange, true);
            wpsLog("ToggleLatex: converting single equation to LaTeX");
            ajaxPost(
              BRIDGE_URL + "/convert/snippet",
              JSON.stringify({
                action_id: actionId,
                source_app: SOURCE_APP,
                operation: "toggle_tex",
                data: eqXml,
                from: eqFrom,
                to: "latex"
              }),
              guardOfficeCallback(action, function (status, responseText) {
                if (status === 200) {
                  try {
                    var snip = JSON.parse(responseText);
                    if (!snip || !snip.result) {
                      throw new Error("The bridge returned an empty LaTeX result.");
                    }
                    if (!toggleDocumentIsCurrent(doc)) return;
                    validateWriterSource(equationSource, action.document);
                    var clean = snip.result.trim();
                    var isDisplay = false;
                    try {
                      if (eqRange.OMaths && eqRange.OMaths.Count > 0) {
                        isDisplay = isDisplayOmml(eqRange.OMaths.Item(1), eqRange);
                      } else if (eqIsOmml) {
                        isDisplay = isDisplayOmml(null, eqRange);
                      }
                    } catch (_) {}

                    var latexStr = isDisplay ? ("$$" + clean + "$$") : ("$" + clean + "$");
                    var rStart = eqRange.Start;
                    var rEnd = trimTrailingBreaks(doc, rStart, eqRange.End);
                    var nextPos = replaceEquationWithLatex(doc, rStart, rEnd, latexStr, eqIsOmml === null ? undefined : eqIsOmml);

                    // Clean up any trailing ZWNJ if present
                    try {
                      var afterPos = nextPos;
                      var nextChar = doc.Range(afterPos, afterPos + 1);
                      if (nextChar && nextChar.Text === "\u200c") {
                        nextChar.Delete();
                      }
                    } catch (_) {}

                    moveCursorAfterRange(doc, nextPos);
                    if (resetToggleCaretFormatting(doc, nextPos)) restoreContinuationFont(equationContinuationFont);
                    refreshToggleScreen(doc);
                    wpsLog("ToggleLatex: converted single equation to LaTeX string successfully");
                  } catch (domErr) {
                    var domMsg = (domErr && domErr.message) ? domErr.message : String(domErr);
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "dom_replace",
                      message: domMsg
                    });
                    alert("Failed to replace equation with LaTeX: " + domMsg);
                  }
                } else {
                  var errMsg = responseText;
                  try {
                    var errObj = JSON.parse(responseText);
                    if (errObj && errObj.error) errMsg = errObj.error;
                  } catch (_) {}
                  wpsLog("ToggleLatex: equation to LaTeX skipped/failed (" + status + "): " + errMsg);
                  if (status !== 422) {
                    reportClientError({
                      action_id: actionId,
                      operation: "toggle_tex",
                      stage: "convert_snippet",
                      message: "HTTP " + status + ": " + errMsg
                    });
                  }
                  alert((status === 422 ? "Skipped unsupported equation: " : "Failed to convert equation to LaTeX: ") + errMsg);
                }
              }),
              60000
            );
            return;
          }

          // 2.2 Cursor is collapsed inside or adjacent to LaTeX in current paragraph
          var targetLatexRange = null;
          var rawLatexText = "";
          if (latexAtCursor) {
            targetLatexRange = latexAtCursor.range;
            rawLatexText = latexAtCursor.text;
            wpsLog("ToggleLatex: auto-detected enclosing LaTeX at [" + latexAtCursor.start + ".." + latexAtCursor.end + "]: " + rawLatexText);
          }

          if (!targetLatexRange || !rawLatexText) {
            wpsLog("ToggleLatex: no equation or LaTeX found at cursor");
            alert("No equation or LaTeX code found at the cursor!\n\nPlace the cursor inside a $...$ LaTeX expression or select the text to convert.");
            return;
          }

          var latexSource = captureWriterSource(targetLatexRange, action.document);
          var cleanLatex = (latexAtCursor && latexAtCursor.latex) ? latexAtCursor.latex : rawLatexText.trim();
          var latexContinuationFont = continuationFontForRange(targetLatexRange, false);
          var docFontSize = getDocumentFontSize(targetLatexRange);
          wpsLog("ToggleLatex: converting single LaTeX '" + cleanLatex + "' to MathType");

          ajaxPost(
            BRIDGE_URL + "/convert/snippet",
            JSON.stringify({
              action_id: actionId,
              source_app: SOURCE_APP,
              operation: "toggle_tex",
              data: cleanLatex,
              from: "latex",
              to: "mathtype",
              font_pt: docFontSize
            }),
            guardOfficeCallback(action, function (status, responseText) {
              if (status === 200) {
                try {
                  var conv = JSON.parse(responseText);
                  if (!conv || !conv.result) {
                    throw new Error("The bridge returned an empty equation package.");
                  }
                  if (!toggleDocumentIsCurrent(doc)) return;
                  validateWriterSource(latexSource, action.document);
                  var inserted = insertMathTypeAtDocRange(doc, targetLatexRange, conv, true, null, latexContinuationFont, action);
                  if (!inserted) {
                    throw new Error("Missing or invalid MathType OLE Flat OPC package.");
                  }
                  var insertedEnd = (inserted && typeof inserted.end === "number")
                    ? inserted.end
                    : (inserted && inserted.Range && typeof inserted.Range.End === "number" ? inserted.Range.End : action.committedEnd);
                  if (typeof insertedEnd === "number") {
                    if (resetToggleCaretFormatting(doc, insertedEnd)) restoreContinuationFont(latexContinuationFont);
                  } else {
                    restoreContinuationFont(latexContinuationFont);
                  }
                  refreshToggleScreen(doc, true);
                  wpsLog("ToggleLatex: successfully converted single LaTeX to MathType equation");
                } catch (insErr) {
                  var insMsg = (insErr && insErr.message) ? insErr.message : String(insErr);
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "dom_insert",
                    message: insMsg,
                    context_preview: cleanLatex
                  });
                  alert("Failed to insert MathType equation: " + insMsg);
                }
              } else {
                var errMsg = responseText;
                try {
                  var errObj = JSON.parse(responseText);
                  if (errObj && errObj.error) errMsg = errObj.error;
                } catch (_) {}
                wpsLog("ToggleLatex: LaTeX conversion skipped/failed (" + status + "): " + errMsg);
                if (status !== 422) {
                  reportClientError({
                    action_id: actionId,
                    operation: "toggle_tex",
                    stage: "convert_snippet",
                    message: "HTTP " + status + ": " + errMsg,
                    context_preview: cleanLatex
                  });
                }
                alert((status === 422 ? "Skipped unsupported formula:\n" : "Failed to convert LaTeX to an equation:\n") + errMsg);
              }
            }),
            60000
          );
        } catch (cursorErr) {
          var cursorMsg = (cursorErr && cursorErr.message) ? cursorErr.message : String(cursorErr);
          reportClientError({
            action_id: actionId,
            operation: "toggle_tex",
            stage: "toggle_cursor",
            message: cursorMsg
          });
          alert("Toggle LaTeX failed: " + cursorMsg);
        }
      }));
    }), action);
  } catch (err) {
    if (action && !action.terminal) finishOfficeAction(action, "failed", false);
    var errMsg = (err && err.message) ? err.message : String(err);
    wpsLog("ToggleLatex: unhandled error: " + errMsg);
    console.error("ToggleLatex error:", err);
    reportClientError({
      action_id: actionId,
      operation: "toggle_tex",
      stage: "toggle_prepare",
      message: errMsg
    });
    alert("Toggle LaTeX failed: " + errMsg);
  } finally {
    settleToggleAction(action);
  }
}

/**
 * 4. Open Desktop Batch Converter
 */

EqnTideModules.register("toggle", "equation_to_latex");
