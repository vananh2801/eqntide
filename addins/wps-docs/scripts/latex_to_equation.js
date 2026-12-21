// wps-docs: latex to equation responsibilities.

function batchLatexToMathType(doc, selection, latexMatches, rangeInfo) {
  doc = documentForSourceStory(doc, (rangeInfo && rangeInfo.sourceRange) || (selection && selection.Range));
  if (rangeInfo && rangeInfo.sourceRange) rangeInfo.sourceRange = null;
  if (!toggleDocumentIsCurrent(doc)) return;
  runToggleBatch(latexMatches.length, function (report, finish, actionContext) {
    runLatexToMathTypeBatch(doc, selection, latexMatches, rangeInfo, report, finish, actionContext);
  });
}

function runLatexToMathTypeBatch(doc, selection, latexMatches, rangeInfo, report, finish, actionContext) {
  var actionId = (rangeInfo && rangeInfo.actionId) || newActionId();
  var continuationFont = {};
  var continuationEnd = null;
  var preparationStarted = batchNow();
  var timings = { replacementMs: 0, lookupMs: 0, formattingMs: 0, missingShapes: 0 };
  var platform = typeof navigator !== "undefined" ? navigator.platform || "" : "";
  var useDirectReplacement = /^(linux|win)/i.test(platform);
  var baseStart = (rangeInfo && typeof rangeInfo.start === "number") ? rangeInfo.start
    : (selection && typeof selection.Start === "number" ? selection.Start
    : (selection && selection.Range && typeof selection.Range.Start === "number" ? selection.Range.Start : 0));
  var selEnd = (rangeInfo && typeof rangeInfo.end === "number") ? rangeInfo.end
    : (selection && typeof selection.End === "number" ? selection.End
    : (selection && selection.Range && typeof selection.Range.End === "number" ? selection.Range.End : getDocEnd(doc)));
  var docFontSize = (rangeInfo && isValidFontSizePt(rangeInfo.fontPt))
    ? rangeInfo.fontPt
    : getDocumentFontSize(selection && selection.Range ? selection.Range : null);
  wpsLog("batchLatexToMathType: found " + latexMatches.length + " formulas in selection [start=" + baseStart + ", end=" + selEnd + ", font_pt=" + docFontSize + "]");

  if (actionContext && actionContext.sourceSnapshot) validateWriterSource(actionContext.sourceSnapshot, actionContext.document);
  var scanPos = baseStart;
  var cumShift = 0;
  for (var idx = 0; idx < latexMatches.length; idx++) {
    var mItem = latexMatches[idx];
    var cStart = baseStart + mItem.start + cumShift;
    var cEnd = baseStart + mItem.end + cumShift;
    var matchedFast = false;
    var itemRange = null;
    try {
      if (cStart >= scanPos && cEnd <= selEnd) itemRange = doc.Range(cStart, cEnd);
      if (itemRange && itemRange.Text === mItem.raw) {
        mItem.docStart = cStart;
        mItem.docEnd = cEnd;
        scanPos = cEnd;
        matchedFast = true;
      }
    } catch (_) {}
    if (!matchedFast) {
      itemRange = null;
      // Initial field-coordinate mapping is allowed only within the unchanged captured scope.
      // Once resolved, batch application uses these bounds and never searches again.
      var resolved = findExactRangeInBounds(doc, scanPos, selEnd, mItem.raw);
      if (resolved) {
        mItem.docStart = resolved.start;
        mItem.docEnd = resolved.end;
        scanPos = resolved.end;
        cumShift = resolved.end - (baseStart + mItem.end);
      } else {
        throw new Error("Source conflict: the formula changed before conversion at " + cStart + ".");
      }
    }
    var itemFont = docFontSize;
    try {
      if (!itemRange) itemRange = doc.Range(mItem.docStart, mItem.docEnd);
      var font = itemRange && itemRange.Font;
      if (font) {
        var candidateSize = Number(font.Size);
        if (isValidFontSizePt(candidateSize)) itemFont = candidateSize;
      }
    } catch (_) {}
    mItem.fontPt = isValidFontSizePt(itemFont) ? itemFont : 12.0;
  }

  var total = latexMatches.length;
  var lastNon422Error = "";
  var firstUnsupported = "";
  var unsupportedCount = 0;
  var bridgeStarted = batchNow();
  var preparationMs = bridgeStarted - preparationStarted;

  var lastResponse = bridgeStarted;
  var expectedEnd = getDocEnd(doc);
  // A full-document selection can end before the final paragraph mark.
  var partialLinuxSelection = /^linux/i.test(platform) && (baseStart > 0 || selEnd < expectedEnd - 1);
  var convertedCount = 0;
  var insertionStarted = null;
  var insertionFinished = null;
  var recoveryError = "";

  report("Inserting", 0);
  latexMatches.sort(function (a, b) { return b.docStart - a.docStart; });

  var chunks = [];
  var currentChunk = [];
  var currentBytes = 128;
  for (var mIdx = 0; mIdx < latexMatches.length; mIdx++) {
    var matchItem = latexMatches[mIdx];
    if (matchItem.docStart < 0) continue;
    var payload = {
      id: String(mIdx),
      data: matchItem.latex,
      from: "latex",
      to: "mathtype",
      font_pt: matchItem.fontPt
    };
    var itemBytes = estimateSnippetItemBytes(payload);
    if (currentChunk.length > 0 &&
        (currentChunk.length >= MAX_BATCH_CHUNK_ITEMS || currentBytes + itemBytes > MAX_BATCH_CHUNK_BYTES)) {
      chunks.push(currentChunk);
      currentChunk = [];
      currentBytes = 128;
    }
    currentChunk.push({ match: matchItem, payload: payload, result: null });
    currentBytes += itemBytes;
  }
  if (currentChunk.length > 0) chunks.push(currentChunk);

  function releaseChunkEntry(entry) {
    if (!entry) return;
    entry.result = null;
    entry.match = null;
    if (entry.payload) {
      entry.payload.data = null;
      entry.payload = null;
    }
  }

  var batchCompleted = false;
  if (actionContext) actionContext.cancelBatch = function () { completeBatch("Source conflict: the action owner changed or the operation was cancelled."); };
  function completeBatch(error) {
    if (batchCompleted) return;
    batchCompleted = true;
    for (var chIdx = 0; chIdx < chunks.length; chIdx++) {
      var leftover = chunks[chIdx];
      if (leftover) {
        for (var eIdx = 0; eIdx < leftover.length; eIdx++) releaseChunkEntry(leftover[eIdx]);
        chunks[chIdx] = null;
      }
    }
    chunks.length = 0;
    latexMatches.length = 0;
    recoveryError = error || recoveryError;
    if (recoveryError) {
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "batch_latex_to_mathtype",
        message: recoveryError
      });
    }
    finish();
    if (convertedCount > 0) {
      if (!recoveryError && toggleDocumentIsCurrent(doc)) {
        if (resetToggleCaretFormatting(doc, continuationEnd)) restoreContinuationFont(continuationFont);
      }
      refreshToggleScreen(doc, true);
    }
    var skippedCount = total - convertedCount;
    wpsLog("batchLatexToMathType timing: " + JSON.stringify({
      found: total,
      converted: convertedCount,
      skipped: skippedCount,
      preparation_ms: Math.round(preparationMs),
      bridge_ms: Math.round(lastResponse - bridgeStarted),
      first_insertion_ms: insertionStarted === null ? null : Math.round(insertionStarted - bridgeStarted),
      total_ms: Math.round(batchNow() - preparationStarted),
      chunk_count: chunks.length,
      insertion_ms: insertionStarted === null ? 0 : Math.round(insertionFinished - insertionStarted),
      replacement_ms: Math.round(timings.replacementMs),
      shape_lookup_ms: Math.round(timings.lookupMs),
      formatting_ms: Math.round(timings.formattingMs),
      missing_shapes: timings.missingShapes
    }));
    wpsLog("batchLatexToMathType: converted " + convertedCount + "/" + total + " formulas" + (skippedCount > 0 ? " (" + skippedCount + " skipped)" : "") + ".");
    if (recoveryError) {
      alert(recoveryError + "\n\nFound: " + total + "\nConverted: " + convertedCount +
        "\nSkipped/Errors: " + skippedCount);
    } else if (convertedCount === 0 && lastNon422Error) {
      alert("Failed to convert LaTeX to MathType:\n" + lastNon422Error +
        "\n\nFound: " + total + "\nConverted: 0\nSkipped/Errors: " + skippedCount);
    } else if (unsupportedCount === total) {
      alert("No LaTeX formulas were converted.\n" +
        "Found: " + total + "\nSkipped: " + unsupportedCount + "\n\n" + firstUnsupported +
        "\n\nTo toggle existing equations to LaTeX in a mixed document, select a range without delimited LaTeX.");
    } else if (skippedCount > 0) {
      var partialReason = lastNon422Error || firstUnsupported;
      alert(
        "Toggle LaTeX completed with errors.\n\n" +
        "Found: " + total + "\n" +
        "Converted: " + convertedCount + "\n" +
        "Skipped/Errors: " + skippedCount +
        (partialReason ? "\n\n" + partialReason : "")
      );
    } else if (total > 1) {
      alert(
        "Toggle LaTeX Succeeded!\n\n" +
        "Found: " + total + "\n" +
        "Converted: " + convertedCount + "\n" +
        "Skipped/Errors: " + skippedCount
      );
    }
  }

  function applyMatchEntry(entry) {
    if ((actionContext && !actionIsCurrent(actionContext)) || g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      return "The document changed during Toggle LaTeX.";
    }
    var match = entry.match;
    var data = entry.result;
    if (data && data.result) {
      if (insertionStarted === null) insertionStarted = batchNow();
      var targetRange;
      var targetText;
      var originalEnd;
      try {
        targetRange = doc.Range(match.docStart, match.docEnd);
        targetText = targetRange && targetRange.Text;
        if (targetText === match.raw || targetText === match.raw.replace(/\r\n/g, "\r")) {
          originalEnd = getDocEnd(doc);
          var collapsedImport = partialLinuxSelection &&
            !/[\r\n]/.test(targetText) && targetText.length === targetRange.End - targetRange.Start;
          g_latexBatchMutating = true;
          var itemContinuationFont = continuationFontForRange(targetRange, false);
          var moveAfter = Boolean(rangeInfo && rangeInfo.moveCursorAfter && total === 1);
          var pic = insertMathTypeAtDocRange(doc, targetRange, data, moveAfter, {
            isDisplay: match.delimiter === "$$" || match.delimiter === "\\[" || match.isDisplay === true,
            timings: timings,
            documentEnd: originalEnd,
            direct: useDirectReplacement && !collapsedImport,
            collapsedImport: collapsedImport,
            fontPt: match.fontPt,
            source: targetText,
            continuationFont: itemContinuationFont
          });
          expectedEnd = getDocEnd(doc);
          if (pic) {
            convertedCount++;
            continuationFont = itemContinuationFont;
            continuationEnd = typeof pic.end === "number" ? pic.end : match.docStart + expectedEnd - originalEnd + (match.docEnd - match.docStart);
          }
        } else {
          return "The formula changed during Toggle LaTeX at " + match.docStart + ".";
        }
      } catch (insErr) {
        var insMsg = (insErr && insErr.message) ? insErr.message : String(insErr);
        if (!lastNon422Error) lastNon422Error = insMsg;
        if (insErr && insErr.eqntideRecoveryRequired) recoveryError = insMsg;
        reportClientError({
          action_id: actionId,
          operation: "toggle_tex",
          stage: "dom_insert",
          message: insMsg,
          context_preview: match.raw
        });
        if (typeof originalEnd === "number") {
          var rangeIntact = false;
          try {
            rangeIntact = getDocEnd(doc) === originalEnd &&
              doc.Range(match.docStart, match.docEnd).Text === targetText;
          } catch (_) {}
          if (!rangeIntact && !recoveryError) {
            recoveryError = "WPS changed the document while inserting at " + match.docStart +
              ". Check that location before resuming conversion.";
          }
        }
        wpsLog("batchLatexToMathType: insert failed at " + match.docStart + ": " + insMsg);
      } finally {
        g_latexBatchMutating = false;
        insertionFinished = batchNow();
      }
    }
    return recoveryError;
  }

  var chunkCursor = 0;
  var processedCount = 0;

  function scheduleNextChunk() {
    if (chunkCursor >= chunks.length) {
      completeBatch(null);
    } else if (typeof setTimeout === "function") {
      setTimeout(runNextChunk, 0);
    } else {
      runNextChunk();
    }
  }

  function runNextChunk() {
    if (chunkCursor >= chunks.length) {
      completeBatch(null);
      return;
    }
    if ((actionContext && !actionIsCurrent(actionContext)) || g_toggleDocumentChanged || !toggleDocumentIsCurrent(doc) || getDocEnd(doc) !== expectedEnd) {
      completeBatch("The document changed during Toggle LaTeX.");
      return;
    }
    var chunk = chunks[chunkCursor++];
    var payloadItems = [];
    for (var i = 0; i < chunk.length; i++) {
      payloadItems.push(chunk[i].payload);
    }
    try {
      ajaxPost(
        BRIDGE_URL + "/convert/snippets",
        JSON.stringify({
          action_id: actionId,
          source_app: SOURCE_APP,
          operation: "toggle_tex",
          items: payloadItems
        }),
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
            processedCount += chunk.length;
            report("Inserting", processedCount);
            scheduleNextChunk();
            return;
          }
          var byId;
          try {byId = strictBatchResults(chunk.map(function (entry) { return entry.payload.id; }), parsed.results); }
          catch (error) { completeBatch(error.message); return; }
          for (var cIdx = 0; cIdx < chunk.length; cIdx++) {
            var res = byId[chunk[cIdx].payload.id] || null;
            if (res && res.ok && res.status === 200 && res.result) {
              chunk[cIdx].result = res;
            } else if (res) {
              var itemErr = res.error || ("HTTP " + res.status);
              if (res.status === 422) {
                unsupportedCount++;
                if (!firstUnsupported) firstUnsupported = itemErr;
              } else if (!lastNon422Error) {
                lastNon422Error = itemErr;
              }
            }
          }
          var chunkBase = processedCount;
          var activeChunkIndex = chunkCursor - 1;
          applyChunkProgressively(
            chunk,
            applyMatchEntry,
            function (doneInChunk) {
              report("Inserting", chunkBase + doneInChunk);
            },
            function (domErr) {
              for (var rIdx = 0; rIdx < chunk.length; rIdx++) releaseChunkEntry(chunk[rIdx]);
              if (activeChunkIndex >= 0 && activeChunkIndex < chunks.length) chunks[activeChunkIndex] = null;
              if (domErr) {
                completeBatch(domErr);
                return;
              }
              processedCount = chunkBase + chunk.length;
              scheduleNextChunk();
            }
          );
        },
        60000
      );
    } catch (err) {
      var submitMsg = (err && err.message) ? err.message : String(err);
      if (!lastNon422Error) lastNon422Error = "Could not submit a conversion request.";
      reportClientError({
        action_id: actionId,
        operation: "toggle_tex",
        stage: "convert_snippets",
        message: submitMsg
      });
      processedCount += chunk.length;
      report("Inserting", processedCount);
      scheduleNextChunk();
    }
  }

  runNextChunk();
}

/** Replace one or more math nodes in the paragraph package, not their editable contents. */

EqnTideModules.register("latex_to_equation", "batch");
