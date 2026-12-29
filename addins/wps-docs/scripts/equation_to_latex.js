// wps-docs: equation to latex responsibilities.

function batchEquationToLatex(doc, selection, eqTargets, actionId) {
  var source = eqTargets.length ? (eqTargets[0].sourceRange ||
    (eqTargets[0].sourceObject && eqTargets[0].sourceObject.Range)) : null;
  doc = documentForSourceStory(doc, source || (selection && selection.Range));
  if (!toggleDocumentIsCurrent(doc)) return;
  runToggleBatch(eqTargets.length, function (report, finish, actionContext) {
    runEquationToLatexBatch(doc, selection, eqTargets, report, finish, actionId, actionContext);
  });
}

function runEquationToLatexBatch(doc, selection, eqTargets, report, finish, actionId, actionContext) {
  actionId = actionId || newActionId();
  var continuationFont = {};
  var continuationEnd = null;
  wpsLog("batchEquationToLatex: found " + eqTargets.length + " equations in selection");

  var total = eqTargets.length;
  var lastNon422Error = "";
  var firstUnsupported = "";

  var origDocEnd = getDocEnd(doc);
  var origSelStart = null;
  var origSelEnd = null;
  try {
    if (selection && typeof selection.Start === "number") origSelStart = selection.Start;
    else if (selection && selection.Range && typeof selection.Range.Start === "number") origSelStart = selection.Range.Start;
    if (selection && typeof selection.End === "number") origSelEnd = selection.End;
    else if (selection && selection.Range && typeof selection.Range.End === "number") origSelEnd = selection.Range.End;
  } catch (_) {}

  var phase1Targets = [];
  var phase2InitialTargets = [];
  var phase1Mutations = [];
  for (var tIdx = 0; tIdx < eqTargets.length; tIdx++) {
    if (eqTargets[tIdx].isOmml === false) phase1Targets.push(eqTargets[tIdx]);
    else phase2InitialTargets.push(eqTargets[tIdx]);
  }
  phase1Targets.sort(function (a, b) { return b.start - a.start; });
  phase2InitialTargets.sort(function (a, b) { return b.start - a.start; });

  var expectedEnd = origDocEnd;
  var convertedCount = 0;
  var started = batchNow();
  var lastResponse = started;
  var firstWrite = null;
  var writeMs = 0;
  var chunkCount = 0;

  var progressPhase = typeof tAddin === "function" ? tAddin("progress.replacing_with_latex", "Replacing with LaTeX") : "Replacing with LaTeX";
  report(progressPhase, 0);

  function releaseTarget(item) {
    if (!item) return;
    item.sourceObject = null;
    item.sourceRange = null;
    item.validationRange = null;
  }

  var batchCompleted = false;
  if (actionContext) actionContext.cancelBatch = function () { completeBatch("Source conflict: the action owner changed or the operation was cancelled."); };
  function completeBatch(error) {
    if (batchCompleted) return;
    batchCompleted = true;
    for (var p1 = 0; p1 < phase1Targets.length; p1++) releaseTarget(phase1Targets[p1]);
    for (var p2 = 0; p2 < phase2InitialTargets.length; p2++) releaseTarget(phase2InitialTargets[p2]);
    for (var act = 0; act < activeTargets.length; act++) releaseTarget(activeTargets[act]);
    phase1Targets.length = 0;
    phase2InitialTargets.length = 0;
    activeTargets.length = 0;
    if (error) {
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "batch_equation_to_latex",
        message: error
      });
    }
    finish();
    var skippedCount = total - convertedCount;
    if (convertedCount > 0) {
      if (!error && toggleDocumentIsCurrent(doc)) {
        if (resetToggleCaretFormatting(doc, continuationEnd)) restoreContinuationFont(continuationFont);
      }
      refreshToggleScreen(doc);
    }
    wpsLog("batchEquationToLatex: converted " + convertedCount + "/" + total + " equations to LaTeX.");
    wpsLog("batchEquationToLatex timing: " + JSON.stringify({
      bridge_ms: Math.round(lastResponse - started),
      first_insertion_ms: firstWrite === null ? null : Math.round(firstWrite - started),
      replacement_ms: Math.round(writeMs),
      total_ms: Math.round(batchNow() - started),
      chunk_count: chunkCount
    }));
    if (error || skippedCount > 0 || convertedCount === 0) {
      notifyEqnTide({
        code: error ? "toggle_recovery_stopped" : (convertedCount === 0 ? "toggle_failed" : "toggle_partial"),
        level: error || convertedCount === 0 ? "error" : "warning",
        message: error ? "Toggle LaTeX stopped because the document changed or host recovery was required."
          : (convertedCount === 0 ? "Toggle LaTeX could not convert any formulas." : "Toggle LaTeX completed with skipped items or errors."),
        stats: { found: total, converted: convertedCount, skipped: skippedCount },
        detail: error || lastNon422Error || firstUnsupported,
        operation: "toggle_tex",
        actionId: actionId
      });
    }
  }

  function cleanTrailingZwnjAndFormat(startPos, latexLen) {
    try {
      var afterPos = startPos + latexLen;
      var nextChar = doc.Range(afterPos, afterPos + 1);
      if (nextChar && nextChar.Text === "\u200c") {
        nextChar.Delete();
      }
    } catch (_) {}
    try {
      var inserted = doc.Range(startPos, startPos + latexLen);
      if (inserted && inserted.Font) {
        inserted.Font.Position = 0;
        inserted.Font.Subscript = false;
        inserted.Font.Superscript = false;
      }
    } catch (_) {}
  }

  function applySingleEquationEntry(entry) {
    if ((actionContext && !actionIsCurrent(actionContext)) || g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var item = entry.item;
    var latex = entry.latex;
    if (latex) {
      var writeStarted = batchNow();
      try {
        var rStart = item.start;
        var rEnd = typeof item.sourceEnd === "number" ? Math.max(item.end, item.sourceEnd) : item.end;
        var itemSource = item.sourceRange || (item.sourceObject && item.sourceObject.Range);
        var latexStr = item.isDisplay ? ("$$" + latex + "$$") : ("$" + latex + "$");
        var currentXml = readToggleEquationXml(doc, item);
        var currentSignature = toggleSourceSignature(currentXml, item.isOmml);
        if (currentSignature !== entry.signature) {
          wpsLog("batchEquationToLatex: signature mismatch at " + rStart +
            " (before=" + entry.signature + ", after=" + currentSignature +
            ", xmlLen=" + (currentXml ? currentXml.length : 0) + ")");
          return "The equation changed during Toggle LaTeX at " + rStart + ".";
        }
        if (firstWrite === null) firstWrite = batchNow();
        g_latexBatchMutating = true;
        var beforeMutationEnd = expectedEnd;
        var itemContinuationFont = continuationFontForRange(doc.Range(rStart, rEnd), true);
        continuationEnd = replaceEquationWithLatex(doc, rStart, rEnd, latexStr, item.isOmml, itemSource);
        continuationFont = itemContinuationFont;

        // Check and remove adjacent trailing ZWNJ inside the original selection if present
        if (origSelEnd === null || rEnd < origSelEnd) {
          try {
            var afterPos = continuationEnd;
            var nextChar = doc.Range(afterPos, afterPos + 1);
            if (nextChar && nextChar.Text === "\u200c") {
              nextChar.Delete();
            }
          } catch (_) {}
        }

        expectedEnd = getDocEnd(doc);
        if (phase === 1) {
          phase1Mutations.push({
            origStart: rStart,
            origEnd: rEnd,
            delta: expectedEnd - beforeMutationEnd
          });
        }
        convertedCount++;
      } catch (repErr) {
        var repMsg = (repErr && repErr.message) ? repErr.message : String(repErr);
        if (!lastNon422Error) lastNon422Error = repMsg;
        if (repErr && repErr.eqntideRecoveryRequired) return repMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "dom_replace",
          message: repMsg
        });
        var sourceIntact = false;
        try {
          sourceIntact = getDocEnd(doc) === expectedEnd &&
            toggleSourceSignature(readToggleEquationXml(doc, item, true), item.isOmml) === entry.signature;
        } catch (_) {}
        if (!sourceIntact) {
          return "WPS changed the document while replacing at " + item.start + ". Check that location before resuming conversion.";
        }
        wpsLog("batchEquationToLatex: replace failed at " + item.start + ": " + repMsg);
      } finally {
        g_latexBatchMutating = false;
        writeMs += batchNow() - writeStarted;
      }
    }
    return null;
  }

  function applyParagraphOmmlGroup(group) {
    if ((actionContext && !actionIsCurrent(actionContext)) || g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var writeStarted = batchNow();
    var firstItem = group.items[0].entry.item;
    var continuationItem = firstItem;
    try {
      for (var vIdx = 0; vIdx < group.items.length; vIdx++) {
        var verifyEntry = group.items[vIdx].entry;
        if (verifyEntry.item.start < continuationItem.start) continuationItem = verifyEntry.item;
        var currentXml = readToggleEquationXml(doc, verifyEntry.item);
        var currentSignature = toggleSourceSignature(currentXml, verifyEntry.item.isOmml);
        if (currentSignature !== verifyEntry.signature) {
          wpsLog("batchEquationToLatex: signature mismatch at " + verifyEntry.item.start +
            " (before=" + verifyEntry.signature + ", after=" + currentSignature +
            ", xmlLen=" + (currentXml ? currentXml.length : 0) + ")");
          return "The equation changed during Toggle LaTeX at " + verifyEntry.item.start + ".";
        }
      }

      var paragraph = group.paragraph;
      try {
        var liveTarget = doc.Range(firstItem.start, firstItem.end);
        if (liveTarget && liveTarget.Paragraphs && typeof liveTarget.Paragraphs.Item === "function") {
          var livePara = liveTarget.Paragraphs.Item(1);
          if (livePara && livePara.Range && typeof livePara.Range.WordOpenXML === "string") {
            paragraph = livePara.Range;
          }
        }
      } catch (_) {}

      var replacements = [];
      for (var rIdx = 0; rIdx < group.items.length; rIdx++) {
        var gEntry = group.items[rIdx].entry;
        var gInfo = group.items[rIdx].info;
        var gLatex = gEntry.item.isDisplay ? ("$$" + gEntry.latex + "$$") : ("$" + gEntry.latex + "$");
        var liveOrdinal = findOmmlParagraphOrdinal(paragraph, gInfo.eqStart, doc);
        replacements.push({
          ordinal: liveOrdinal >= 0 ? liveOrdinal : gInfo.ordinal,
          latex: gLatex,
          start: gEntry.item.start,
          end: gEntry.item.end
        });
      }

      if (firstWrite === null) firstWrite = batchNow();
      g_latexBatchMutating = true;
      var groupContinuationFont = continuationFontForRange(doc.Range(continuationItem.start, continuationItem.end), true);
      var rewrittenXml = ommlPackageToPlainText(compactFlatOpcXml(paragraph.WordOpenXML), replacements);
      replaceOmmlParagraphXml(doc, paragraph, rewrittenXml, replacements.length);
      continuationFont = groupContinuationFont;

      // Compute post-InsertXML offsets in ascending document order, then clean descending.
      var ascending = replacements.slice().sort(function (a, b) { return a.start - b.start; });
      var shift = 0;
      var postSpans = [];
      for (var aIdx = 0; aIdx < ascending.length; aIdx++) {
        var span = ascending[aIdx];
        var newStart = span.start + shift;
        postSpans.push({ start: newStart, len: span.latex.length });
        shift += span.latex.length - Math.max(0, span.end - span.start);
      }
      for (var dIdx = postSpans.length - 1; dIdx >= 0; dIdx--) {
        cleanTrailingZwnjAndFormat(postSpans[dIdx].start, postSpans[dIdx].len);
        if (doc.Range(postSpans[dIdx].start, postSpans[dIdx].start + 2).Text === "$$") {
          centerWriterParagraph(doc.Range(postSpans[dIdx].start, postSpans[dIdx].start + postSpans[dIdx].len));
        }
      }
      continuationEnd = postSpans.length ? postSpans[0].start + postSpans[0].len : null;

      expectedEnd = getDocEnd(doc);
      convertedCount += group.items.length;
    } catch (repErr) {
      var repMsg = (repErr && repErr.message) ? repErr.message : String(repErr);
      if (!lastNon422Error) lastNon422Error = repMsg;
      if (repErr && repErr.eqntideRecoveryRequired) return repMsg;
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "dom_replace",
        message: repMsg
      });
      var allIntact = getDocEnd(doc) === expectedEnd;
      if (allIntact) {
        for (var cIdx = 0; cIdx < group.items.length; cIdx++) {
          try {
            var chkEntry = group.items[cIdx].entry;
            if (toggleSourceSignature(readToggleEquationXml(doc, chkEntry.item, true), chkEntry.item.isOmml) !== chkEntry.signature) {
              allIntact = false;
              break;
            }
          } catch (_) {
            allIntact = false;
            break;
          }
        }
      }
      if (!allIntact) {
        return "WPS changed the document while replacing at " + firstItem.start + ". Check that location before resuming conversion.";
      }
      wpsLog("batchEquationToLatex: paragraph replace failed at " + firstItem.start + ": " + repMsg);
    } finally {
      g_latexBatchMutating = false;
      writeMs += batchNow() - writeStarted;
    }
    return null;
  }

  function buildApplyUnits(chunkEntries) {
    if (phase !== 2) {
      var singleUnits = [];
      for (var sIdx = 0; sIdx < chunkEntries.length; sIdx++) {
        singleUnits.push({ type: "single", entry: chunkEntries[sIdx], count: 1 });
      }
      return singleUnits;
    }
    var units = [];
    for (var idx = 0; idx < chunkEntries.length; idx++) {
      var entry = chunkEntries[idx];
      if (!entry.latex) {
        units.push({ type: "single", entry: entry, count: 1 });
        continue;
      }
      var info = getOmmlParagraphInfo(doc, entry.item);
      if (!info) {
        units.push({ type: "single", entry: entry, count: 1 });
        continue;
      }
      var prev = units.length > 0 ? units[units.length - 1] : null;
      if (prev && prev.type === "omml_group" &&
          prev.paraStart === info.paraStart && prev.paraEnd === info.paraEnd) {
        prev.items.push({ entry: entry, info: info });
        prev.count = prev.items.length;
      } else {
        units.push({
          type: "omml_group",
          paraStart: info.paraStart,
          paraEnd: info.paraEnd,
          paragraph: info.paragraph,
          items: [{ entry: entry, info: info }],
          count: 1
        });
      }
    }
    return units;
  }

  function applyUnit(unit) {
    if (unit.type === "omml_group" && unit.items.length > 1) {
      return applyParagraphOmmlGroup(unit);
    }
    var entry = unit.type === "omml_group" ? unit.items[0].entry : unit.entry;
    return applySingleEquationEntry(entry);
  }

  var phase = phase1Targets.length > 0 ? 1 : 2;
  var activeTargets = phase === 1 ? phase1Targets : phase2InitialTargets;
  var cursor = 0;
  var processedCount = 0;

  function shiftOffsetAfterPhase1(origOffset) {
    var shift = 0;
    for (var mIdx = 0; mIdx < phase1Mutations.length; mIdx++) {
      if (phase1Mutations[mIdx].origStart < origOffset) {
        shift += phase1Mutations[mIdx].delta;
      }
    }
    return origOffset + shift;
  }

  function reconcilePhase2Targets(scannedTargets) {
    var reconciled = [];
    var byStart = Object.create(null);
    for (var sIdx = 0; sIdx < scannedTargets.length; sIdx++) {
      var sItem = scannedTargets[sIdx];
      if (!byStart[sItem.start]) byStart[sItem.start] = sItem;
    }
    for (var pIdx = 0; pIdx < phase2InitialTargets.length; pIdx++) {
      var initItem = phase2InitialTargets[pIdx];
      var expectedStart = shiftOffsetAfterPhase1(initItem.start);
      var expectedEnd = shiftOffsetAfterPhase1(initItem.end);
      var matched = byStart[expectedStart];
      if (matched) {
        reconciled.push(matched);
        continue;
      }
      var liveRange = null;
      var liveObj = null;
      try {
        liveRange = doc.Range(expectedStart, expectedEnd);
        liveObj = findToggleEquationAt(doc, liveRange, expectedStart, "OMaths");
      } catch (_) {}
      var liveSource = (liveObj && liveObj.Range) || liveRange;
      reconciled.push({
        start: expectedStart,
        end: (liveSource && typeof liveSource.End === "number") ? liveSource.End : expectedEnd,
        sourceObject: liveObj || initItem.sourceObject,
        sourceRange: liveSource || initItem.sourceRange,
        isDisplay: liveSource ? isWriterCenterlineEquation(doc, liveSource, true, liveObj) : initItem.isDisplay,
        isOmml: true
      });
    }
    return reconciled;
  }

  function transitionToPhase2() {
    if (phase2InitialTargets.length === 0) return false;
    var updatedDocEnd = getDocEnd(doc);
    var docDelta = updatedDocEnd - origDocEnd;
    var nextTargets = [];
    if (origSelStart !== null && origSelEnd !== null) {
      var updatedSelEnd = origSelEnd + docDelta;
      if (updatedDocEnd > 0 && updatedSelEnd > updatedDocEnd) updatedSelEnd = updatedDocEnd;
      if (updatedSelEnd < origSelStart) updatedSelEnd = origSelStart;
      try {
        var updatedRange = doc.Range(origSelStart, updatedSelEnd);
        if (updatedRange && (hasEquationCollection(updatedRange, "OMaths") ||
            hasEquationCollection(doc, "OMaths") || hasEquationCollection(doc.Content, "OMaths"))) {
          var scanned = findOmmlTargetsInRange(updatedRange, doc);
          nextTargets = reconcilePhase2Targets(scanned);
        } else {
          nextTargets = reconcilePhase2Targets([]);
        }
      } catch (reErr) {
        wpsLog("batchEquationToLatex: Phase 2 re-resolve failed: " + reErr);
        nextTargets = reconcilePhase2Targets([]);
      }
    }
    if (nextTargets.length === 0 && origSelStart === null && origSelEnd === null) {
      nextTargets = reconcilePhase2Targets([]);
    }
    if (nextTargets.length === 0) return false;
    nextTargets.sort(function (a, b) { return b.start - a.start; });
    for (var p1 = 0; p1 < phase1Targets.length; p1++) releaseTarget(phase1Targets[p1]);
    phase1Targets.length = 0;
    phase = 2;
    activeTargets = nextTargets;
    phase2InitialTargets.length = 0;
    cursor = 0;
    return true;
  }

  function scheduleNextChunk() {
    if (cursor >= activeTargets.length) {
      if (phase === 1 && transitionToPhase2()) {
        if (typeof setTimeout === "function") setTimeout(runNextChunk, 0);
        else runNextChunk();
      } else {
        completeBatch(null);
      }
    } else if (typeof setTimeout === "function") {
      setTimeout(runNextChunk, 0);
    } else {
      runNextChunk();
    }
  }

  function runNextChunk() {
    if ((actionContext && !actionIsCurrent(actionContext)) || g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      completeBatch("The document changed during Toggle LaTeX.");
      return;
    }
    if (cursor >= activeTargets.length) {
      if (phase === 1 && transitionToPhase2()) {
        runNextChunk();
      } else {
        completeBatch(null);
      }
      return;
    }

    var chunkEntries = [];
    var payloadItems = [];
    var chunkBytes = 128;

    while (cursor < activeTargets.length && chunkEntries.length < MAX_BATCH_CHUNK_ITEMS) {
      var eq = activeTargets[cursor];
      var payloadXml = null;
      try {
        payloadXml = readToggleEquationXml(doc, eq);
      } catch (readErr) {
        var readMsg = "Could not read or submit equation at " + eq.start + ": " + readErr;
        if (/Source conflict/.test(readMsg)) { completeBatch(readMsg); return; }
        if (!lastNon422Error) lastNon422Error = readMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "read_equation_xml",
          message: readMsg
        });
        cursor++;
        processedCount++;
        continue;
      }
      if (!payloadXml) {
        var emptyMsg = "WPS returned no equation XML at " + eq.start + ".";
        if (!lastNon422Error) lastNon422Error = emptyMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "read_equation_xml",
          message: emptyMsg
        });
        cursor++;
        processedCount++;
        continue;
      }
      var itemFrom = eq.isOmml === true ? "flat_opc_omml"
        : (eq.isOmml === false ? "flat_opc_mathtype" : "auto");
      var itemPayload = {
        id: String(phase) + ":" + String(cursor),
        data: payloadXml,
        from: itemFrom,
        to: "latex",
        font_pt: 12.0
      };
      var itemBytes = estimateSnippetItemBytes(itemPayload);
      if (chunkEntries.length > 0 && chunkBytes + itemBytes > MAX_BATCH_CHUNK_BYTES) {
        payloadXml = null;
        break;
      }
      var signature = toggleSourceSignature(payloadXml, eq.isOmml);
      chunkEntries.push({ item: eq, signature: signature, id: itemPayload.id, latex: "" });
      payloadItems.push(itemPayload);
      chunkBytes += itemBytes;
      cursor++;
      payloadXml = null;
    }

    if (chunkEntries.length === 0) {
      report(progressPhase, processedCount);
      scheduleNextChunk();
      return;
    }

    chunkCount++;
    try {
      var bodyJson = JSON.stringify({
        action_id: actionId,
        source_app: SOURCE_APP,
        operation: "toggle_tex",
        items: payloadItems
      });
      for (var pIdx = 0; pIdx < payloadItems.length; pIdx++) {
        payloadItems[pIdx].data = null;
      }
      ajaxPost(
        BRIDGE_URL + "/convert/snippets",
        bodyJson,
        function (status, responseText) {
          if (actionContext && !actionIsCurrent(actionContext)) { finish(); return; }
          lastResponse = batchNow();
          var parsed = null;
          try { parsed = JSON.parse(responseText); } catch (_) {}
          if (status !== 200 || !parsed || !Array.isArray(parsed.results)) {
            var errMsg = (parsed && parsed.error) || responseText || ("HTTP " + status);
            if (!lastNon422Error) lastNon422Error = errMsg;
            reportClientError({
              action_id: actionId,
              operation: "toggle_tex",
              stage: "convert_snippets",
              message: "HTTP " + status + ": " + errMsg
            });
            processedCount += chunkEntries.length;
            report(progressPhase, processedCount);
            scheduleNextChunk();
            return;
          }
          var byId;
          try {byId = strictBatchResults(chunkEntries.map(function (entry) { return entry.id; }), parsed.results); }
          catch (error) { completeBatch(error.message); return; }
          for (var cIdx = 0; cIdx < chunkEntries.length; cIdx++) {
            var res = byId[chunkEntries[cIdx].id] || null;
            if (res && res.ok && res.status === 200 && res.result) {
              var source = String(res.result);
              chunkEntries[cIdx].latex = /[\r\n\v]/.test(source) && source.trim() ? source : source.trim();
            } else if (res) {
              var itemErr = res.error || ("HTTP " + res.status);
              if (res.status === 422 && !firstUnsupported) firstUnsupported = itemErr;
              else if (res.status !== 422 && !lastNon422Error) lastNon422Error = itemErr;
            }
          }
          var chunkBase = processedCount;
          var applyUnits = buildApplyUnits(chunkEntries);
          var doneEqs = 0;
          applyChunkProgressively(
            applyUnits,
            function (unit) {
              var err = applyUnit(unit);
              if (!err) doneEqs += unit.count;
              return err;
            },
            function () {
              report(progressPhase, chunkBase + doneEqs);
            },
            function (domErr) {
              for (var ceIdx = 0; ceIdx < chunkEntries.length; ceIdx++) {
                releaseTarget(chunkEntries[ceIdx].item);
                chunkEntries[ceIdx].item = null;
                chunkEntries[ceIdx].signature = "";
                chunkEntries[ceIdx].latex = "";
              }
              if (domErr) {
                completeBatch(domErr);
                return;
              }
              processedCount = chunkBase + chunkEntries.length;
              scheduleNextChunk();
            }
          );
        },
        60000
      );
    } catch (submitErr) {
      var submitMsg = (submitErr && submitErr.message) ? submitErr.message : String(submitErr);
      if (!lastNon422Error) lastNon422Error = "Could not submit a conversion request.";
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "convert_snippets",
        message: submitMsg
      });
      processedCount += chunkEntries.length;
      report(progressPhase, processedCount);
      scheduleNextChunk();
    }
  }

  runNextChunk();
}

/**
 * 3. Toggle LaTeX:
 * Two-way conversion between LaTeX text and MathType equation in WPS.
 * Supports:
 * - Highlighting an entire paragraph / range with multiple LaTeX formulas -> batch converts to MathType equations in-place
 * - Highlighting an entire paragraph / range with multiple equations -> batch converts to LaTeX $...$ text in-place
 * - Explicitly selected equation or LaTeX at the cursor -> toggles single target
 */

EqnTideModules.register("equation_to_latex", "replacement");
