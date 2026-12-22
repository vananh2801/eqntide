// wps-docs: insertion responsibilities.

function findInsertedInlineShape(doc, range, insertPos, localOnly) {
  var best = null;
  var bestDiff = 999999;
  for (var ownerIndex = 0; ownerIndex < (localOnly ? 1 : 3); ownerIndex++) {
    var owner = ownerIndex === 0 ? range : doc;
    var shapes;
    var count;
    try {
      if (ownerIndex === 2) owner = doc && doc.Content;
      shapes = owner && owner.InlineShapes;
      count = shapes && shapes.Count;
    } catch (_) {
      continue;
    }
    if (!count) continue;
    // Binary search large sorted document collections to avoid O(N^2) COM walks.
    if (count > 16) {
      var lo = 1;
      var hi = count;
      var validSearch = true;
      while (lo <= hi) {
        var mid = (lo + hi) >> 1;
        var midItem = shapes.Item(mid);
        var midRange = midItem && midItem.Range;
        var midStart = midRange && midRange.Start;
        if (typeof midStart !== "number" || !isFinite(midStart) || midStart < 0) {
          validSearch = false;
          break;
        }
        var midDiff = midStart - insertPos;
        if (midDiff >= 0 && midDiff <= 5 && midDiff < bestDiff) {
          bestDiff = midDiff;
          best = { shape: midItem, range: midRange, start: midStart };
          if (midDiff === 0) return best;
        }
        if (midStart < insertPos) {
          lo = mid + 1;
        } else {
          hi = mid - 1;
        }
      }
      if (best) {
        var winStart = Math.max(1, lo - 3);
        var winEnd = Math.min(count, lo + 3);
        for (var wi = winStart; wi <= winEnd; wi++) {
          var wCand = shapes.Item(wi);
          var wRange = wCand && wCand.Range;
          var wStart = wRange && wRange.Start;
          if (typeof wStart !== "number") continue;
          var wDiff = wStart - insertPos;
          if (wDiff >= 0 && wDiff <= 5 && wDiff < bestDiff) {
            bestDiff = wDiff;
            best = { shape: wCand, range: wRange, start: wStart };
            if (wDiff === 0) return best;
          }
        }
        return best;
      }
      if (validSearch) {
        var nStart = Math.max(1, lo - 3);
        var nEnd = Math.min(count, lo + 3);
        for (var ni = nStart; ni <= nEnd; ni++) {
          var nCand = shapes.Item(ni);
          var nRange = nCand && nCand.Range;
          var candidateStart = nRange && nRange.Start;
          if (typeof candidateStart !== "number") continue;
          var nDiff = candidateStart - insertPos;
          if (nDiff >= 0 && nDiff <= 5 && nDiff < bestDiff) {
            bestDiff = nDiff;
            best = { shape: nCand, range: nRange, start: candidateStart };
            if (nDiff === 0) return best;
          }
        }
        if (best) return best;
        continue;
      }
    }
    for (var index = 1; index <= count; index++) {
      var candidate = shapes.Item(index);
      var candidateRange = candidate && candidate.Range;
      var start = candidateRange && candidateRange.Start;
      if (typeof start !== "number") continue;
      var diff = start - insertPos;
      if (diff >= 0 && diff <= 5 && diff < bestDiff) {
        bestDiff = diff;
        best = { shape: candidate, range: candidateRange, start: start };
        if (diff === 0) return best;
      }
    }
    if (best) return best;
  }
  return null;
}

// Resetting Selection.Font protects immediate typing only. After Left then Right,
// WPS reads the pending baseline from the hidden character at Field.Result.End.
// The picture immediately before it needs its negative position for alignment.
// Only format the terminator of the EMBED field verified inside this import.
function resetMathTypeFieldEndBaseline(doc, inserted, fallbackEnd) {
  try {
    var fields = inserted.Fields;
    if (!fields || fields.Count !== 1) return fallbackEnd;
    var field = fields.Item(1);
    var complete = mathTypeFieldRange(field, doc);
    if (!complete || complete.Start !== inserted.Start || complete.End > inserted.End ||
        complete.End !== field.Result.End + 1 || complete.Start !== field.Code.Start - 1) return fallbackEnd;
    var terminator = doc.Range(complete.End - 1, complete.End);
    terminator.Font.Position = 0;
    return complete.End;
  } catch (_) { return fallbackEnd; }
}

// Reopened bare <w:object>/<w:pict> MathType equations are reconstructed by WPS
// as synthetic EMBED Equation.DSMT4 fields whose hidden terminator (\x15) inherits
// the object's negative Font.Position. Strictly reset ONLY that verified terminator
// when a collapsed caret lands immediately after it, preserving ordinary prose,
// intentional +/-pt formatting, suffixes, equation alignment, and document Saved state.
function repairReopenedMathTypeFieldEndBaseline(selection) {
  if (g_latexBatchMutating || g_repairingFieldEndBaseline) return false;
  g_repairingFieldEndBaseline = true;
  try {
    var app = (typeof wps !== "undefined" && wps) ? wps.Application : null;
    var doc = app && app.ActiveDocument;
    selection = selection || (app && app.Selection);
    if (!doc || !selection || typeof selection.Start !== "number" || typeof selection.End !== "number" ||
        selection.Start !== selection.End || selection.Start < 2) {
      return false;
    }
    var sourceRange = selection.Range || selection;
    var storyDoc = documentForSourceStory(doc, sourceRange);
    if (selection.Start < getDocStart(storyDoc) + 2) return false;
    var prev = rangeInSourceStory(doc, sourceRange, selection.Start - 1, selection.Start);
    if (!prev || !prev.Fields || prev.Fields.Count !== 1) return false;
    var field = prev.Fields.Item(1);
    var complete = mathTypeFieldRange(field, storyDoc);
    if (!complete || complete.End !== selection.Start ||
        complete.End !== field.Result.End + 1 || complete.Start !== field.Code.Start - 1) {
      return false;
    }
    var terminator = rangeInSourceStory(doc, sourceRange, complete.End - 1, complete.End);
    var termPos = terminator && terminator.Font ? terminator.Font.Position : 0;
    if (typeof termPos !== "number" || !isFinite(termPos) || termPos >= 0 || termPos === 9999999) {
      return false;
    }
    var wasSaved = false;
    try { wasSaved = !!doc.Saved; } catch (_) {}
    terminator.Font.Position = 0;
    try {
      if (selection.Font && typeof selection.Font.Position === "number" &&
          isFinite(selection.Font.Position) && selection.Font.Position < 0) {
        selection.Font.Position = 0;
      }
    } catch (_) {}
    if (wasSaved) {
      try { doc.Saved = true; } catch (_) {}
    }
    return true;
  } catch (_) {
    return false;
  } finally {
    g_repairingFieldEndBaseline = false;
  }
}

function placeCaretAfterMathTypeImport(doc, inserted, fallbackEnd, context) {
  var end = resetMathTypeFieldEndBaseline(doc, inserted, fallbackEnd);
  if (context) context.committedEnd = end;
  moveCursorAfterRange(doc, end);
}

function moveCursorAfterRange(doc, cursorTarget) {
  try {
    var app = typeof wps !== "undefined" ? wps.Application : null;
    var endRange = doc.Range(cursorTarget, cursorTarget);
    endRange.Select();
    var curSel = app ? app.Selection : null;
    var hasNumericBounds = curSel && typeof curSel.Start === "number" && typeof curSel.End === "number";
    if (curSel && (!hasNumericBounds || (curSel.Start === curSel.End && curSel.Start === cursorTarget)) &&
        (!curSel.Range || sameSourceStory(curSel.Range, endRange))) {
      if (curSel.Font) {
        curSel.Font.Position = 0;
        curSel.Font.Subscript = false;
        curSel.Font.Superscript = false;
      }
    }
  } catch (_) {}
}

function refreshToggleScreen(doc, updateFields) {
  function redraw() {
    try {
      if (!toggleDocumentIsCurrent(doc)) return;
      var app = wps.Application;
      if (updateFields && doc.Fields && doc.Fields.Count > 1) {
        var toggledFieldCodes = false;
        try {
          var win = app && app.ActiveWindow;
          var view = win && win.View;
          if (view && typeof view.ShowFieldCodes === "boolean") {
            var pane = win.ActivePane;
            var vp = pane && typeof pane.VerticalPercentScrolled === "number" ? pane.VerticalPercentScrolled : null;
            var sel = app.Selection;
            var selRange = sel && sel.Range ? duplicateSourceRange(sel.Range) : null;
            var selStart = sel && typeof sel.Start === "number" ? sel.Start : null;
            var selEnd = sel && typeof sel.End === "number" ? sel.End : null;
            var prevUpdating = app.ScreenUpdating;
            var prevFieldCodes = view.ShowFieldCodes;
            try {
              app.ScreenUpdating = false;
              view.ShowFieldCodes = !prevFieldCodes;
              view.ShowFieldCodes = prevFieldCodes;
              toggledFieldCodes = true;
            } finally {
              try {
                if (view.ShowFieldCodes !== prevFieldCodes) view.ShowFieldCodes = prevFieldCodes;
              } catch (_) {}
              if (toggledFieldCodes) {
                try {
                  if (selStart !== null && selEnd !== null && app.Selection &&
                      (app.Selection.Start !== selStart || app.Selection.End !== selEnd)) {
                    if (selRange && typeof selRange.Select === "function") {
                      selRange.Select();
                    } else if (!sel || !sel.Range || sameSourceStory(sel.Range, doc.Range(selStart, selEnd))) {
                      doc.Range(selStart, selEnd).Select();
                    }
                  }
                } catch (_) {}
                try {
                  if (vp !== null && pane && pane.VerticalPercentScrolled !== vp) {
                    pane.VerticalPercentScrolled = vp;
                  }
                } catch (_) {}
              }
              try {
                if (typeof prevUpdating === "boolean") app.ScreenUpdating = prevUpdating;
              } catch (_) {}
            }
          }
        } catch (_) {}
        if (!toggledFieldCodes && typeof doc.Fields.Update === "function") {
          try { doc.Fields.Update(); } catch (_) {}
        }
      }
      if (app && typeof app.ScreenRefresh === "function") app.ScreenRefresh();
    } catch (_) {}
  }

  // Let Writer finish the import and dismiss the progress UI before painting.
  if (typeof setTimeout === "function") setTimeout(redraw, 0);
  else redraw();
}

function resetToggleCaretFormatting(doc, ownedEnd) {
  try {
    if (!toggleDocumentIsCurrent(doc)) return;
    var selection = wps.Application.Selection;
    if (!selection || typeof selection.Start !== "number" || selection.Start !== selection.End) return;
    if (typeof ownedEnd !== "number" || selection.Start !== ownedEnd) return;
    if (selection.Range && !sameSourceStory(selection.Range, doc.Range(ownedEnd, ownedEnd))) return;
    if (selection.Font) {
      selection.Font.Position = 0;
      selection.Font.Subscript = false;
      selection.Font.Superscript = false;
    }
    return true;
  } catch (_) {}
}

function formatMathTypePackageForWps(xml, data, fontPt) {
  if (!isValidFontSizePt(fontPt) ||
      !isFinite(data.depth_pt) || !isFinite(data.width_pt) || !isFinite(data.height_pt)) return null;
  var width = Math.round(data.width_pt * 20);
  var height = Math.round(data.height_pt * 20);
  if (width <= 0 || height <= 0) return null;

  // Other Flat OPC layouts use the normal WPS formatting path.
  var run = /<w:r>(?:<w:rPr><w:position w:val="-?\d+"\s*\/><\/w:rPr>)?(?=<w:object[ >])/;
  var object = /<w:object w:dxaOrig="\d+" w:dyaOrig="\d+">/;
  var shape = /<v:shape (id="[^"]+" type="#[^"]+") style="width:[^"]+" o:ole="">/;
  if (!run.test(xml) || !object.test(xml) || !shape.test(xml)) return null;

  // Match Word's make_object_run: store the renderer depth in half-points.
  var positionHalfPoints = -Math.round(Number(data.depth_pt) * 2);
  return xml.replace(run, '<w:r><w:rPr><w:position w:val="' + positionHalfPoints + '"/></w:rPr>')
    .replace(object, '<w:object w:dxaOrig="' + width + '" w:dyaOrig="' + height + '">')
    .replace(shape, '<v:shape $1 style="width:' + (width / 20) + 'pt;height:' + (height / 20) +
      'pt" alt="EqnTide equation" o:ole="">');
}

// Only inspect the object run; a prose reset run is not equation placement.
function hasMathTypePackagePosition(xml) {
  var objectRun = /<w:r(?:\s[^>]*)?>\s*<w:rPr(?:\s[^>]*)?>((?:(?!<\/w:rPr>)[\s\S])*)<\/w:rPr>\s*<w:object[ >]/.exec(xml);
  return !!objectRun && /<w:position\b[^>]*\bw:val=["']-?\d+["']/.test(objectRun[1]);
}

// Persist host prose formatting on the generated object run, so caret re-entry
// inherits it from the document instead of reverting to the default style.
function persistMathTypeContinuation(xml, snapshot) {
  if (!snapshot || Object.keys(snapshot).length === 0) return xml;
  function escapeAttribute(value) {
    return String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;")
      .replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }
  return xml.replace(/(<w:r(?:\s[^>]*)?>)\s*(?:<w:rPr(?:\s[^>]*)?>((?:(?!<\/w:rPr>)[\s\S])*)<\/w:rPr>\s*)?(?=<w:object[ >])/g,
    function (_match, runTag, properties) {
      var content = properties || "";
      function setProperty(name, value) {
        var existing = new RegExp("<w:" + name + "(?:\\s[^>]*?)?(?:/\\s*>|>[\\s\\S]*?</w:" + name + ">)", "g");
        content = content.replace(existing, "");
        content += "<w:" + name + " w:val=\"" + value + "\"/>";
      }
      if (snapshot.Name) {
        content = content.replace(/<w:rFonts\b[^>]*(?:\/>|>[\s\S]*?<\/w:rFonts>)/g, "");
        var name = escapeAttribute(snapshot.Name);
        content = '<w:rFonts w:ascii="' + name + '" w:hAnsi="' + name +
          '" w:eastAsia="' + name + '" w:cs="' + name + '"/>' + content;
      }
      if (isValidFontSizePt(snapshot.Size)) {
        setProperty("sz", Math.round(snapshot.Size * 2));
        setProperty("szCs", Math.round(snapshot.Size * 2));
      }
      ["Bold", "Italic"].forEach(function (property) {
        if (Object.prototype.hasOwnProperty.call(snapshot, property)) {
          var tag = property === "Bold" ? "b" : "i";
          setProperty(tag, snapshot[property] ? "1" : "0");
          setProperty(tag + "Cs", snapshot[property] ? "1" : "0");
        }
      });
      var leading = "";
      ["rFonts", "b", "bCs", "i", "iCs"].forEach(function (property) {
        var tag = new RegExp("<w:" + property + "\\b[^>]*?(?:/>|>[\\s\\S]*?</w:" + property + ">)");
        var match = content.match(tag);
        if (match) {
          leading += match[0];
          content = content.replace(match[0], "");
        }
      });
      return runTag + "<w:rPr>" + leading + content + "</w:rPr>";
    });
}

function writerDisplayLayout(doc, targetRange) {
  var firstPara = doc.Range(targetRange.Start, targetRange.Start).Paragraphs.Item(1).Range;
  var lastAnchor = Math.max(targetRange.Start, targetRange.End - 1);
  var lastPara = doc.Range(lastAnchor, targetRange.End).Paragraphs.Item(1).Range;
  var contentEnd = trimTrailingBreaks(doc, lastPara.Start, lastPara.End);
  var before = writerRangeHasContent(doc.Range(firstPara.Start, targetRange.Start));
  var after = writerRangeHasContent(doc.Range(targetRange.End, Math.max(targetRange.End, contentEnd)));
  var start = targetRange.Start;
  var end = targetRange.End;
  while (start > firstPara.Start && /^[ \t\u00a0\u200c]+$/.test(doc.Range(start - 1, start).Text)) start--;
  while (end < contentEnd && /^[ \t\u00a0\u200c]+$/.test(doc.Range(end, end + 1).Text)) end++;
  return { start: start, end: end, before: before, after: after,
    paragraphStart: firstPara.Start, format: writerParagraphFormat(firstPara) };
}

function insertMathTypeAtDocRange(doc, targetRange, waitData, shouldMoveCursor, batch, continuationFont, continuationContext, isDisplay) {
  doc = documentForSourceStory(doc, targetRange);
  var packageXml = waitData && (waitData.flat_opc || waitData.result);
  if (!doc || !targetRange || !packageXml || !/ProgID=["']Equation\./i.test(packageXml)) return null;
  var trimmedEnd = trimTrailingBreaks(doc, targetRange.Start, targetRange.End);
  if (trimmedEnd !== targetRange.End) {
    targetRange = doc.Range(targetRange.Start, trimmedEnd);
  }
  var display = isDisplay === true || !!(batch && batch.isDisplay);
  var layout = display ? writerDisplayLayout(doc, targetRange) : null;
  if (layout) targetRange = doc.Range(layout.start, layout.end);
  return withWriterMutation(doc, targetRange, function (transaction) {
    if (!layout) return importPreparedMathType(doc, targetRange, waitData, shouldMoveCursor, batch, continuationFont, transaction, continuationContext);
    var originalEnd = getDocEnd(doc);
    var result = importPreparedMathType(doc, targetRange, waitData, false, batch, continuationFont, transaction, continuationContext);
    if (!result) return null;
    var equationStart = layout.start;
    var equationEnd = layout.end + getDocEnd(doc) - originalEnd;
    // Split after import so its paragraph cleanup cannot consume our new breaks.
    if (layout.after) {
      var beforeSplitEnd = getDocEnd(doc);
      doc.Range(equationEnd, equationEnd).Text = "\r";
      if (getDocEnd(doc) !== beforeSplitEnd + 1 || doc.Range(equationEnd, equationEnd + 1).Text !== "\r") {
        throw new Error("WPS could not split the trailing display paragraph.");
      }
      applyWriterParagraphFormat(doc.Range(equationEnd + 1, equationEnd + 1), layout.format);
    }
    if (layout.before) {
      var beforeLeadingSplitEnd = getDocEnd(doc);
      doc.Range(equationStart, equationStart).Text = "\r";
      if (getDocEnd(doc) !== beforeLeadingSplitEnd + 1 || doc.Range(equationStart, equationStart + 1).Text !== "\r") {
        throw new Error("WPS could not split the leading display paragraph.");
      }
      applyWriterParagraphFormat(doc.Range(layout.paragraphStart, layout.paragraphStart), layout.format);
      equationStart++;
      equationEnd++;
    }
    centerWriterParagraph(doc.Range(equationStart, equationEnd));
    var inserted = doc.Range(equationStart, equationEnd);
    var committedEnd = resetMathTypeFieldEndBaseline(doc, inserted, equationEnd);
    var activeContext = continuationContext || (g_currentAction && g_currentAction.phase === "applying" ? g_currentAction : null);
    if (activeContext) activeContext.committedEnd = committedEnd;
    if (batch) batch.committedEnd = committedEnd;
    if (shouldMoveCursor) moveCursorAfterRange(doc, committedEnd);
    return { inserted: true, shape: result, end: committedEnd };
  });
}

function importPreparedMathType(doc, targetRange, waitData, shouldMoveCursor, batch, continuationFont, transaction, continuationContext, retryXml) {
  continuationFont = continuationFont || (batch && batch.continuationFont) ||
    continuationFontForRange(targetRange, false);
  var packageXml = waitData && (waitData.flat_opc || waitData.result);
  if (!doc || !targetRange || !packageXml || !/ProgID=["']Equation\./i.test(packageXml)) return null;

  var timings = batch && batch.timings;
  var replacementStarted = timings ? batchNow() : 0;
  var formattedPackage = batch ? formatMathTypePackageForWps(packageXml, waitData, batch.fontPt) : null;
  if (formattedPackage) packageXml = formattedPackage;
  packageXml = persistMathTypeContinuation(packageXml, continuationFont);
  if (retryXml) packageXml = retryXml;
  var usePackagePosition = hasMathTypePackagePosition(packageXml);
  var insertPos = targetRange.Start;
  var targetEnd = trimTrailingBreaks(doc, insertPos, targetRange.End);
  if (targetEnd !== targetRange.End) {
    targetRange = doc.Range(insertPos, targetEnd);
  }

  var replaced = targetEnd - insertPos;
  var originalEnd = batch && !retryXml ? batch.documentEnd : getDocEnd(doc);
  var origLeadingBreaks = countLeadingBreaks(doc, targetEnd, originalEnd, 2);
  var suffixSpan = targetEnd < originalEnd ? Math.min(32, originalEnd - targetEnd) : 0;
  var suffix = suffixSpan > 0
    ? doc.Range(targetEnd, targetEnd + suffixSpan).Text
    : "";

  var insertionRange = targetRange;
  if (batch && batch.collapsedImport && replaced > 0) {
    // On Linux keep a partial selection's XML import at a single insertion point.
    targetRange.Delete();
    if (getDocEnd(doc) !== originalEnd - replaced) {
      throw new Error("WPS could not remove the selected LaTeX before insertion.");
    }
    insertionRange = doc.Range(insertPos, insertPos);
  } else if (!(batch && batch.direct) && replaced > 0 && typeof targetRange.Delete === "function") {
    try {
      targetRange.Delete();
      insertionRange = doc.Range(insertPos, insertPos);
    } catch (delErr) {
      if (!transaction.sourceIntact()) throw delErr;
      wpsLog("insertMathTypeAtDocRange: pre-delete fallback to direct InsertXML: " + delErr);
      insertionRange = targetRange;
    }
  }

  try {
    insertionRange.InsertXML(packageXml);
  } catch (xmlErr) {
    wpsLog("insertMathTypeAtDocRange: InsertXML failed: " + xmlErr);
    throw xmlErr;
  } finally {
    if (timings) timings.replacementMs += batchNow() - replacementStarted;
  }

  var newEnd = getDocEnd(doc);
  if (newEnd === originalEnd - replaced) {
    throw new Error("WPS did not insert the MathType object.");
  }
  if (newEnd === originalEnd && transaction.sourceIntact() &&
      toggleSourceSignature(packageXml) !== toggleSourceSignature(transaction.xml || "")) {
    throw new Error("WPS did not replace the selected source.");
  }
  if (batch && batch.direct && newEnd === originalEnd &&
      doc.Range(insertPos, targetEnd).Text === batch.source) return null;
  var insertedEnd = insertPos + newEnd - originalEnd + replaced;
  if (insertedEnd > newEnd) insertedEnd = newEnd;
  var removedImportedBreak = false;
  if (insertedEnd > insertPos && insertedEnd <= newEnd &&
      typeof suffix === "string" &&
      doc.Range(insertedEnd, Math.min(insertedEnd + suffixSpan, newEnd)).Text === suffix) {
    for (var breaks = 0; breaks < 2 && insertedEnd > insertPos; breaks++) {
      var trailing = doc.Range(insertedEnd - 1, insertedEnd);
      if (trailing.Text !== "\r" && trailing.Text !== "\n") break;
      trailing.Delete();
      removedImportedBreak = true;
      insertedEnd--;
    }
  }
  if (removedImportedBreak) newEnd = getDocEnd(doc);
  if (insertedEnd < insertPos) insertedEnd = insertPos;
  if (insertedEnd > newEnd) insertedEnd = newEnd;
  if (insertedEnd <= insertPos) {
    throw new Error("WPS did not insert the MathType object in this story.");
  }
  if (doc.eqntideStoryRange) {
    var insertedStoryRange = doc.Range(insertPos, insertedEnd);
    var storyHasEq = false;
    try {
      if (insertedStoryRange.InlineShapes && insertedStoryRange.InlineShapes.Count > 0) storyHasEq = true;
    } catch (_) {}
    if (!storyHasEq) {
      try {
        if (insertedStoryRange.Fields && insertedStoryRange.Fields.Count > 0) storyHasEq = true;
      } catch (_) {}
    }
    if (!storyHasEq) {
      var storyXml = "";
      try { storyXml = insertedStoryRange.WordOpenXML || ""; } catch (_) {}
      if (storyXml) storyHasEq = hasEquationInXml(storyXml);
      else storyHasEq = true;
    }
    if (!storyHasEq) {
      throw new Error("WPS did not insert the MathType object in this story.");
    }
  }
  var activeContext = continuationContext || (g_currentAction && g_currentAction.phase === "applying" ? g_currentAction : null);
  if (activeContext) activeContext.committedEnd = insertedEnd;

  var range = doc.Range(insertPos, insertedEnd);
  var lookupStarted = timings ? batchNow() : 0;
  var located;
  try {
    // The package already contains dimensions and baseline; a stale global index adds no formatting.
    located = findInsertedInlineShape(doc, range, insertPos, !!formattedPackage);
  } finally {
    if (timings) timings.lookupMs += batchNow() - lookupStarted;
  }
  // A global lookup can find the next equation when WPS hides this one.
  if (located && (located.start < insertPos || located.start >= insertedEnd || located.range.End > insertedEnd)) located = null;
  var shape = located && located.shape;
  var visible = writerShapeSize(shape);
  var xmlVisible = !batch || visible !== true ? writerEquationXmlSize(range) : null;
  var collapsed = visible === false || xmlVisible === false;
  if (shape && writerHasEquationDimensions(waitData) &&
      (collapsed || (visible === null && !formattedPackage && xmlVisible !== true))) {
    restoreWriterEquationSize(shape, waitData);
    visible = writerShapeSize(shape);
    if (xmlVisible === false) xmlVisible = writerEquationXmlSize(doc.Range(insertPos, insertedEnd));
  }
  if (visible === false || xmlVisible === false ||
      ((collapsed || retryXml) && visible !== true && xmlVisible !== true)) {
    var fallback = !retryXml && writerWholePointPackage(packageXml, waitData);
    if (!fallback || range.Start !== insertPos || range.End !== insertedEnd || getDocEnd(doc) !== newEnd ||
        doc.Range(insertedEnd, insertedEnd + suffixSpan).Text !== suffix) {
      throw new Error("WPS could not restore a visible equation size.");
    }
    // Retry once inside the original mutation so failure restores the source.
    range.Delete();
    if (getDocEnd(doc) !== newEnd - (insertedEnd - insertPos)) {
      throw new Error("WPS could not isolate the zero-size equation for recovery.");
    }
    return importPreparedMathType(doc, doc.Range(insertPos, insertPos), waitData, shouldMoveCursor,
      batch, continuationFont, transaction, continuationContext, fallback);
  }
  if (!located) {
    if (timings) {
      timings.missingShapes++;
    } else {
      wpsLog("insertMathTypeAtDocRange: InsertXML succeeded at pos=" + insertPos +
        " (insertedEnd=" + insertedEnd + "), but no matching InlineShape was exposed for baseline formatting");
    }
    if (shouldMoveCursor) {
      try {
        placeCaretAfterMathTypeImport(doc, range, insertedEnd, activeContext);
      } catch (moveErr) {
        wpsLog("Optional cursor placement failed: " + moveErr);
      }
    }
    return { inserted: true, shape: null, end: insertedEnd };
  }
  var pic = located.shape;
  var formattingStarted = timings ? batchNow() : 0;
  if (!formattedPackage) {
    try { pic.AlternativeText = "EqnTide equation"; } catch (_) {}
  }

  try {
    var pictureRange = located.range;
    var pictureEnd = pictureRange.End;
    var actualStart = located.start;
    var shapeEnd = typeof pictureEnd === "number" && pictureEnd > actualStart ? pictureEnd : actualStart + 1;
    if (activeContext) activeContext.committedEnd = shapeEnd;

    // Strip any extra paragraph break left immediately after shapeEnd by InsertXML
    // (for instance when suffix matching failed due to an adjacent OLE object).
    var curTrailingBreaks = countLeadingBreaks(doc, shapeEnd, newEnd, origLeadingBreaks + 2);
    var extraBreaks = curTrailingBreaks - origLeadingBreaks;
    for (var eb = 0; eb < extraBreaks; eb++) {
      try {
        doc.Range(shapeEnd, shapeEnd + 1).Delete();
      } catch (_) {
        break;
      }
    }

    // Set baseline position on the inserted shape range
    var shapeRange = doc.Range(actualStart, shapeEnd);
    // Preserve the shared Word XML position; the host API can lose half-points.
    if (!usePackagePosition) {
      var depthPt = (typeof waitData.depth_pt === "number") ? waitData.depth_pt : 0;
      // Match Word's half-point position without a host-specific offset.
      var pos = -Math.round(depthPt * 2) / 2;
      var shapeFont = shapeRange && shapeRange.Font;
      if (shapeFont) {
        shapeFont.Position = pos;
        if (!timings) wpsLog("insertMathTypeAtDocRange: set baseline Font.Position=" + pos + " on shapeRange [" + actualStart + ".." + shapeEnd + "] (depthPt=" + depthPt + ")");
      }
      try {
        var pictureFont = pictureRange && pictureRange.Font;
        if (pictureFont && (!timings || pictureFont.Position !== pos)) pictureFont.Position = pos;
      } catch (_) {}
    }

    if (shouldMoveCursor) {
      placeCaretAfterMathTypeImport(doc, range, shapeEnd, activeContext);
    }

    return pic;
  } catch (err) {
    wpsLog("insertMathTypeAtDocRange: formatting error: " + err);
    return pic;
  } finally {
    if (timings) timings.formattingMs += batchNow() - formattingStarted;
  }
}

function InsertOmmlToSelection(flatOpcXml, continuation) {
  try {
    var app = wps.Application;
    var doc = (continuation && continuation.document) || (app ? app.ActiveDocument : null);
    var sel = app ? app.Selection : null;
    if (!doc) return;
    var source = (continuation && continuation.range) || (sel && sel.Range);
    doc = documentForSourceStory(doc, source);
    var range = source;
    if (!range || typeof range.InsertXML !== "function") return;
    if (!/<(?:[A-Za-z_][\w.-]*:)?(?:package|xmlPackage)\b/.test(flatOpcXml)) {
      throw new Error("OMML insertion requires a Flat OPC package");
    }
    return withWriterMutation(doc, range, function (transaction) {
      var insertedEnd = importPreparedOmml(doc, range, flatOpcXml, transaction, continuation);
      if (insertedEnd === null) throw new Error("WPS did not insert the native equation.");
      var activeContext = continuation || (g_currentAction && g_currentAction.phase === "applying" ? g_currentAction : null);
      if (activeContext) activeContext.committedEnd = insertedEnd;
      if (typeof insertedEnd === "number" && insertedEnd >= range.Start) {
        moveCursorAfterRange(doc, insertedEnd);
      }
      return true;
    });
  } catch (error) {
    var errMsg = (error && error.message) ? error.message : String(error);
    wpsLog("InsertOmmlToSelection: " + errMsg);
    reportClientError({
      action_id: continuation && continuation.actionId,
      session_id: continuation && continuation.sessionId,
      operation: (continuation && continuation.operation) || "insert",
      stage: "dom_insert",
      message: errMsg
    });
    notifyEqnTide({ code: "insert_failed", level: "error", message: "Failed to insert equation.", detail: errMsg });
  }
}

function importPreparedOmml(doc, range, flatOpcXml, transaction) {
  var start = range.Start;
  var replacedLength = range.End - start;
  var originalEnd = doc.Range().End;
  var suffix = doc.Range(range.End, Math.min(range.End + 32, originalEnd)).Text;
  range.InsertXML(flatOpcXml);
  if (transaction && transaction.sourceIntact()) return null;
  // Follow 1bd42ab: WPS may include the paragraph mark in OMath.Range,
  // or not expose OMaths at all. Document growth defines the inserted span.
  var newDocEnd = doc.Range().End;
  var insertedEnd = start + newDocEnd - originalEnd + replacedLength;
  wpsLog("InsertOmmlToSelection: inserted span " + start + ".." + insertedEnd);
  if (insertedEnd > start && insertedEnd <= newDocEnd &&
      typeof suffix === "string" &&
      doc.Range(insertedEnd, Math.min(insertedEnd + suffix.length, newDocEnd)).Text === suffix) {
    // Only trim characters within the imported span; never the original
    // paragraph mark or text following it. Support CR, LF and CRLF.
    for (var breaks = 0; breaks < 2 && insertedEnd > start; breaks++) {
      var trailing = doc.Range(insertedEnd - 1, insertedEnd);
      if (trailing.Text !== "\r" && trailing.Text !== "\n") break;
      trailing.Delete();
      insertedEnd--;
      wpsLog("InsertOmmlToSelection: removed imported paragraph mark");
    }
    // WPS can append a normal-text spacer after imported OMML. It belongs
    // to the newly inserted span, not the original suffix (verified above).
    // Preserve intentional spaces within the incoming equation.
    var inputTree = new DOMParser().parseFromString(flatOpcXml, "application/xml");
    var mathText = inputTree.getElementsByTagNameNS(
      "http://schemas.openxmlformats.org/officeDocument/2006/math", "t");
    var lastMathText = mathText.length ? mathText[mathText.length - 1].textContent : "";
    if (insertedEnd > start && lastMathText && !/\s$/.test(lastMathText)) {
      var spacer = doc.Range(insertedEnd - 1, insertedEnd);
      if (spacer.Text === " ") {
        spacer.Delete();
        insertedEnd--;
        wpsLog("InsertOmmlToSelection: removed imported spacer");
      }
    }
  }

  // Inline formatting is best-effort; break cleanup must not depend on
  // OMaths support or the range returned by a particular WPS build.
  try {
    var equation = null;
    if (range.OMaths && range.OMaths.Count > 0) {
      equation = range.OMaths.Item(1);
    } else if (doc.OMaths) {
      for (var i = 1; i <= doc.OMaths.Count; i++) {
        var candidate = doc.OMaths.Item(i);
        if (candidate.Range.Start >= start && candidate.Range.Start <= start + 1) {
          equation = candidate;
          break;
        }
      }
    }
    if (equation) {
      equation.Type = 1; // wdOMathInline
      if (equation.Range.Font) equation.Range.Font.Position = 0;
    }
  } catch (formatError) {
    wpsLog("InsertOmmlToSelection: optional inline formatting: " + formatError);
  }
  return insertedEnd;
}

/**
 * Insert a complete MathType object: OLE/MTEF plus EMF/MTEF preview.
 */
function InsertMathTypeEquation(waitData, continuation) {
  g_lastInsertError = "";
  try {
    var app = wps.Application;
    var ctx = continuation || g_currentAction;
    var doc = (ctx && ctx.document) || (app ? app.ActiveDocument : null);
    var sel = app ? app.Selection : null;
    if (!doc) {
      g_lastInsertError = "No active document.";
      return false;
    }

    var isEdit = !!(ctx && ctx.operation === "edit");
    var source = (ctx && ctx.range) || (sel && sel.Range);
    doc = documentForSourceStory(doc, source);
    var targetRange = source;
    if (!targetRange) {
      g_lastInsertError = "No target range or selection available.";
      return false;
    }

    var continuationFont = ctx && continuationSessionIsCurrent(ctx)
      ? ctx.font : continuationFontForRange(targetRange, isEdit);
    var pic = insertMathTypeAtDocRange(doc, targetRange, waitData, true, null, continuationFont, ctx);
    if (!pic) {
      g_lastInsertError = "Missing or invalid MathType OLE Flat OPC package.";
      return false;
    }
    refreshToggleScreen(doc, true);
    return true;
  } catch (err) {
    g_lastInsertError = (err && err.message) ? err.message : String(err);
    wpsLog("InsertMathTypeEquation: unhandled error: " + g_lastInsertError);
    return false;
  }
}

/**
 * Helper: Bring running desktop editor window to front via local HTTP bridge.
 * Instant, non-blocking, and never spawns redundant background processes.
 */

EqnTideModules.register("insertion", "commands");
