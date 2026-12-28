// Recover only changes owned by one synchronous replacement in its source story.

var WRITER_RECOVERY_RETENTION_MS = 15 * 60 * 1000;
var g_writerRecoveryTimer = null;

function writerFontPropEqual(name, left, right) {
  if (left === right) return true;
  if (name === "Bold" || name === "Italic" || name === "Subscript" || name === "Superscript") {
    var leftFlag = left === true || left === -1 || left === 1;
    var rightFlag = right === true || right === -1 || right === 1;
    var leftKnown = leftFlag || left === false || left === 0;
    var rightKnown = rightFlag || right === false || right === 0;
    if (leftKnown && rightKnown) return leftFlag === rightFlag;
  }
  return false;
}

function captureWriterSource(range, document) {
  var anchor = duplicateSourceRange(range);
  var doc = documentForSourceStory(document || sourceDocument(range.Document), anchor);
  if (typeof anchor.Text !== "string") anchor = doc.Range(anchor.Start, anchor.End);
  var xml = "";
  if (anchor.End > anchor.Start) {
    try { xml = anchor.WordOpenXML || ""; } catch (_) {}
  }
  var isEquation = hasEquationInXml(xml);
  var signature = anchor.End > anchor.Start
    ? (isEquation ? toggleSourceSignature(xml, /oMath[\s>]/.test(xml)) : writerMutationSignature(xml))
    : "";
  var storyStart = getDocStart(doc);
  return { owner: captureActionOwner(sourceDocument(doc)), range: anchor, story: duplicateSourceRange(anchor), text: anchor.Text,
    signature: signature, equation: isEquation, storyEnd: getDocEnd(doc),
    prefix: doc.Range(Math.max(storyStart, anchor.Start - 32), anchor.Start).Text,
    suffix: doc.Range(anchor.End, Math.min(getDocEnd(doc), anchor.End + 32)).Text };
}

function validateWriterSource(snapshot, document) {
  if (!snapshot || !snapshot.range || !actionOwnerMatches(snapshot.owner, sourceDocument(document)) || !sameSourceStory(snapshot.range, snapshot.story)) throw new Error("Source conflict: the original story is unavailable.");
  var range = snapshot.range;
  var doc = documentForSourceStory(document, range);
  var xml = "";
  if (range.End > range.Start) {
    try { xml = range.WordOpenXML || ""; } catch (_) {}
  }
  var signature = range.End > range.Start
    ? (snapshot.equation ? toggleSourceSignature(xml, /oMath[\s>]/.test(xml)) : writerMutationSignature(xml))
    : "";
  var storyStart = getDocStart(doc);
  if (range.Text !== snapshot.text || signature !== snapshot.signature ||
      (snapshot.text.length === 0 && !snapshot.equation && (getDocEnd(doc) !== snapshot.storyEnd ||
        doc.Range(Math.max(storyStart, range.Start - 32), range.Start).Text !== snapshot.prefix ||
        doc.Range(range.End, Math.min(getDocEnd(doc), range.End + 32)).Text !== snapshot.suffix))) {
    throw new Error("Source conflict: the original target changed. Run the command again on the intended source.");
  }
  return range;
}

function retainWriterRecovery(snapshot, message) {
  if (g_writerRecoveryTimer !== null) clearTimeout(g_writerRecoveryTimer);
  // Keep serialized source only: never retain live document wrappers after failure.
  g_writerRecoveryRequired = { start: snapshot.start, end: snapshot.end, phase: snapshot.phase,
    message: message, text: snapshot.text, xml: compactFlatOpcXml(snapshot.xml), font: snapshot.font,
    paragraphs: snapshot.paragraphs,
    expiresAt: Date.now() + WRITER_RECOVERY_RETENTION_MS };
  g_writerRecoveryTimer = setTimeout(function () {
    g_writerRecoveryRequired = null;
    g_writerRecoveryTimer = null;
  }, WRITER_RECOVERY_RETENTION_MS);
}

function mutationFontSnapshot(range) {
  var snapshot = captureContinuationFont(range.Font);
  ["Position", "Subscript", "Superscript"].forEach(function (name) {
    try {
      var value = range.Font[name];
      if (typeof value === "boolean" || (typeof value === "number" && isFinite(value) && value !== 9999999)) snapshot[name] = value;
    } catch (_) {}
  });
  return snapshot;
}

function writerMutationSignature(xml) {
  // Keep every run/property and binary part; strip volatile host serialization IDs,
  // spellcheck markers, and document-level boilerplate parts (such as /word/fontTable.xml
  // or /word/settings.xml) that WPS mutates during InsertXML restoration.
  var stripped = String(xml || "").replace(
    /<pkg:part\b[^>]*\bpkg:name=["']([^"']+)["'][^>]*>[\s\S]*?<\/pkg:part>/gi,
    function (match, partName) {
      return isBloatedFlatOpcPart(String(partName || "").toLowerCase()) ? "" : match;
    }
  );
  return hashToggleSource(stripped
    .replace(/<(?:[\w.-]+:)?proofErr\b[^>]*\/?>/gi, "")
    .replace(/<(?:[\w.-]+:)?bookmark(?:Start|End)\b[^>]*\b(?:[\w.-]+:)?name=["']_GoBack["'][^>]*\/?>/gi, "")
    .replace(/\s+(?:xmlns(?::[\w.-]+)?|[\w.-]+:(?:rsid[\w.-]*|paraId|textId|spid)|ObjectID|ShapeID|id|Target|[\w.-]+:id|[\w.-]+:embed|[\w.-]+:name)=["'][^"']*["']/gi, ""));
}

function captureWriterMutation(doc, range) {
  if (sourceDocument(doc).ReadOnly === true) throw new Error("The source document is read-only.");
  var start = range.Start;
  var end = range.End;
  var documentStart = getDocStart(doc);
  var documentEnd = getDocEnd(doc);
  if (typeof start !== "number" || typeof end !== "number" || !isFinite(start) || !isFinite(end) ||
      !isFinite(documentEnd) || start < documentStart || end < start || end > documentEnd) throw new Error("Invalid replacement range.");
  var snapshot = {
    document: doc, start: start, end: end, documentEnd: documentEnd,
    text: range.Text, xml: "", font: mutationFontSnapshot(range), paragraphs: [], phase: "prepared",
    prefix: doc.Range(Math.max(documentStart, start - 32), start).Text,
    suffix: doc.Range(end, Math.min(documentEnd, end + 32)).Text
  };
  try {
    var paragraphs = range.Paragraphs;
    var paragraphCount = Number(paragraphs.Count) || 1;
    for (var paragraphIndex = 1; paragraphIndex <= paragraphCount; paragraphIndex++) {
      var paragraphRange = paragraphs.Item(paragraphIndex).Range;
      snapshot.paragraphs.push({ start: paragraphRange.Start, format: writerParagraphFormat(paragraphRange) });
    }
  } catch (_) {}
  if (end > start) {
    try { snapshot.xml = compactFlatOpcXml(range.WordOpenXML || ""); } catch (_) {}
    if (!snapshot.xml) {
      throw new Error("The host cannot capture rich source content for safe recovery.");
    }
  }
  snapshot.sourceIntact = function () {
    if (getDocEnd(doc) !== documentEnd || doc.Range(start, end).Text !== snapshot.text) return false;
    for (var paragraphIndex = 0; paragraphIndex < snapshot.paragraphs.length; paragraphIndex++) {
      var paragraph = snapshot.paragraphs[paragraphIndex];
      var currentFormat = writerParagraphFormat(doc.Range(paragraph.start, paragraph.start));
      if (Object.keys(paragraph.format).some(function (name) { return currentFormat[name] !== paragraph.format[name]; })) return false;
    }
    var current = doc.Range(start, end);
    if (Object.keys(snapshot.font).some(function (name) {
      try { return !writerFontPropEqual(name, current.Font[name], snapshot.font[name]); } catch (_) { return true; }
    })) return false;
    if (snapshot.xml) {
      var currentXml = "";
      try { currentXml = compactFlatOpcXml(current.WordOpenXML || ""); } catch (_) {}
      if (!currentXml) return false;
      if (hasEquationInXml(snapshot.xml)) {
        return toggleSourceSignature(currentXml, /oMath[\s>]/.test(snapshot.xml)) ===
          toggleSourceSignature(snapshot.xml, /oMath[\s>]/.test(snapshot.xml));
      }
      return writerMutationSignature(currentXml) === writerMutationSignature(snapshot.xml);
    }
    return true;
  };
  return snapshot;
}

function restoreWriterMutation(snapshot) {
  var doc = snapshot.document;
  if (snapshot.sourceIntact()) return;
  var currentStart = getDocStart(doc);
  var currentEnd = getDocEnd(doc);
  var changedEnd = snapshot.end + currentEnd - snapshot.documentEnd;
  if (changedEnd < snapshot.start || changedEnd > currentEnd ||
      doc.Range(Math.max(currentStart, snapshot.start - 32), snapshot.start).Text !== snapshot.prefix ||
      doc.Range(changedEnd, Math.min(currentEnd, changedEnd + 32)).Text !== snapshot.suffix) {
    throw new Error("The replacement boundary could not be verified.");
  }
  var target = doc.Range(snapshot.start, changedEnd);
  var restorationError = null;
  if (snapshot.xml) {
    try { target.InsertXML(snapshot.xml); } catch (error) { restorationError = error; }
    // Flat OPC recovery can append its own paragraph marks before the original suffix.
    var added = getDocEnd(doc) - snapshot.documentEnd;
    var expectedEnd = snapshot.end;
    if (added > 0 && added <= 2 && doc.Range(snapshot.start, expectedEnd).Text === snapshot.text &&
        /^[\r\n]+$/.test(doc.Range(expectedEnd, expectedEnd + added).Text) &&
        doc.Range(expectedEnd + added, Math.min(getDocEnd(doc), expectedEnd + added + 32)).Text === snapshot.suffix) {
      doc.Range(expectedEnd, expectedEnd + added).Delete();
    }
  } else if (snapshot.end === snapshot.start) {
    if (changedEnd > snapshot.start) {
      try { target.Delete(); } catch (error) { restorationError = error; }
    }
  } else {
    try { target.Text = snapshot.text; } catch (error) { restorationError = error; }
  }
  var restored = doc.Range(snapshot.start, snapshot.end);
  Object.keys(snapshot.font).forEach(function (name) {
    try {
      if (!writerFontPropEqual(name, restored.Font[name], snapshot.font[name])) restored.Font[name] = snapshot.font[name];
    } catch (_) {}
  });
  snapshot.paragraphs.forEach(function (paragraph) {
    applyWriterParagraphFormat(doc.Range(paragraph.start, paragraph.start), paragraph.format);
  });
  if (!snapshot.sourceIntact()) throw restorationError || new Error("The original source could not be restored.");
}

function withWriterMutation(doc, range, apply) {
  var snapshot = captureWriterMutation(doc, range);
  var previousMutating = g_latexBatchMutating;
  g_latexBatchMutating = true;
  try {
    snapshot.phase = "mutating";
    var result = apply(snapshot);
    if (!result) throw new Error("The host did not insert the replacement.");
    snapshot.phase = "verified";
    snapshot.phase = "committed";
    return result;
  } catch (error) {
    if (error.eqntideRecoveryRequired) {
      snapshot.phase = "recovery_required";
      retainWriterRecovery(snapshot, error.message);
      throw error;
    }
    snapshot.phase = "recovering";
    try {
      restoreWriterMutation(snapshot);
      snapshot.phase = "restored";
    } catch (recoveryError) {
      snapshot.phase = "recovery_required";
      retainWriterRecovery(snapshot, recoveryError.message || String(recoveryError));
      var failure = new Error("Recovery required at " + snapshot.start + ": " + recoveryError.message +
        " Original operation: " + (error.message || String(error)) +
        ". The source snapshot is available in add-in memory for 15 minutes; save a document copy before continuing.");
      failure.eqntideRecoveryRequired = true;
      throw failure;
    }
    throw error;
  } finally {
    g_latexBatchMutating = previousMutating;
    snapshot.xml = null;
    snapshot.text = null;
    snapshot.font = null;
    snapshot.document = null;
    snapshot.sourceIntact = null;
  }
}

EqnTideModules.register("mutation", "story");
