// wps-docs: extraction responsibilities.

function extractMetafileMtef(bytes) {
  if (!bytes || typeof bytes !== "string") return null;
  // Both supported metafile formats carry MTEF in an AppsMFCC comment.
  function uint16(offset) {
    return bytes.charCodeAt(offset) + bytes.charCodeAt(offset + 1) * 256;
  }
  function uint32(offset) {
    return uint16(offset) + uint16(offset + 2) * 65536;
  }
  function extractPayload(comment) {
    var signature = comment.indexOf("AppsMFCC");
    if (signature < 0) return null;
    var payload = comment.slice(signature + 18);
    var vendor = "Design Science, Inc.\x00";
    if (payload.indexOf(vendor) === 0) payload = payload.slice(vendor.length);
    var version = payload.charCodeAt(0);
    return (version === 3 || version === 5) ? payload : null;
  }

  if (bytes.length >= 88 && uint32(0) === 1 && bytes.slice(40, 44) === " EMF") {
    for (var pos = uint32(4); pos >= 88 && pos + 8 <= bytes.length;) {
      var kind = uint32(pos);
      var size = uint32(pos + 4);
      if (size < 8 || size % 4 || pos + size > bytes.length || kind === 14) break;
      if (kind === 70 && size >= 12) {
        var emfMtef = extractPayload(bytes.slice(pos + 12, Math.min(pos + size, pos + 12 + uint32(pos + 8))));
        if (emfMtef) return emfMtef;
      }
      pos += size;
    }
    return null;
  }

  var header = bytes.slice(0, 4) === "\xd7\xcd\xc6\x9a" ? 22 : 0;
  if (header + 18 > bytes.length || uint16(header + 2) !== 9) return null;
  for (var offset = header + 18; offset + 6 <= bytes.length;) {
    var recordSize = uint32(offset) * 2;
    if (recordSize < 6 || offset + recordSize > bytes.length) break;
    if (uint16(offset + 4) === 0x0626 && recordSize >= 10 && uint16(offset + 6) === 15) {
      var comment = bytes.slice(offset + 10, Math.min(offset + recordSize, offset + 10 + uint16(offset + 8)));
      if (comment.indexOf("AppsMFCC") === 0) {
        var wmfMtef = extractPayload(comment);
        if (wmfMtef) return wmfMtef;
      }
    }
    offset += recordSize;
  }
  return null;
}

function hasMathTypePreview(binaryData) {
  if (!binaryData || typeof atob !== "function") return false;
  var bytes;
  try { bytes = atob(binaryData.textContent.replace(/\s/g, "")); } catch (_) { return false; }
  return !!extractMetafileMtef(bytes);
}

function extractOleSignature(bytes) {
  if (!bytes || bytes.length < 512 || bytes.slice(0, 8) !== "\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
    return null;
  }
  function u16(buf, off) {
    return buf.charCodeAt(off) + buf.charCodeAt(off + 1) * 256;
  }
  function u32(buf, off) {
    return (buf.charCodeAt(off) + buf.charCodeAt(off + 1) * 256 +
      buf.charCodeAt(off + 2) * 65536 + buf.charCodeAt(off + 3) * 16777216) >>> 0;
  }
  var sectorShift = u16(bytes, 30);
  var miniShift = u16(bytes, 32);
  if (sectorShift < 7 || sectorShift > 16 || miniShift < 4 || miniShift > sectorShift) return null;
  var sectorSize = 1 << sectorShift;
  var miniSectorSize = 1 << miniShift;
  var firstDirSect = u32(bytes, 48);
  var miniCutoff = u32(bytes, 56);
  if (miniCutoff > 65536) return null;
  var firstMiniFatSect = u32(bytes, 60);
  var numMiniFatSects = u32(bytes, 64);
  var firstDifatSect = u32(bytes, 68);
  var numDifatSects = u32(bytes, 72);
  var DIFSECT = 0xFFFFFFFC;
  var ENDOFCHAIN = 0xFFFFFFFE;

  function readSector(sect) {
    var off = (sect + 1) * sectorSize;
    if (off < 0 || off + sectorSize > bytes.length) return null;
    return bytes.slice(off, off + sectorSize);
  }

  var fatSects = [];
  for (var i = 0; i < 109; i++) {
    var sect = u32(bytes, 76 + i * 4);
    if (sect < DIFSECT) fatSects.push(sect);
  }
  var difatSect = firstDifatSect;
  var maxDifat = Math.min(numDifatSects, Math.floor(bytes.length / sectorSize) + 1);
  var visitedDifat = Object.create(null);
  for (var di = 0; di < maxDifat && difatSect < DIFSECT && !visitedDifat[difatSect]; di++) {
    visitedDifat[difatSect] = true;
    var dSec = readSector(difatSect);
    if (!dSec) break;
    var dEntries = sectorSize >> 2;
    for (var j = 0; j < dEntries - 1; j++) {
      var fs = u32(dSec, j * 4);
      if (fs < DIFSECT) fatSects.push(fs);
    }
    difatSect = u32(dSec, (dEntries - 1) * 4);
  }

  var fat = [];
  for (var fi = 0; fi < fatSects.length; fi++) {
    var fSec = readSector(fatSects[fi]);
    if (!fSec) continue;
    for (var fo = 0; fo < sectorSize; fo += 4) fat.push(u32(fSec, fo));
  }
  if (!fat.length) return null;

  function readChain(startSect, maxBytes) {
    var chunks = [];
    var totalLen = 0;
    var cur = startSect;
    var limit = Math.min(fat.length, Math.floor(bytes.length / sectorSize) + 1);
    var visited = Object.create(null);
    for (var step = 0; cur < DIFSECT && step < limit && !visited[cur]; step++) {
      visited[cur] = true;
      var sec = readSector(cur);
      if (!sec) break;
      chunks.push(sec);
      totalLen += sec.length;
      if (maxBytes !== null && totalLen >= maxBytes) break;
      cur = cur < fat.length ? fat[cur] : ENDOFCHAIN;
    }
    var joined = chunks.join("");
    return (maxBytes !== null && joined.length > maxBytes) ? joined.slice(0, maxBytes) : joined;
  }

  var dirBytes = readChain(firstDirSect, bytes.length);
  if (dirBytes.length < 128) return null;
  var rootEntry = null;
  var streams = [];
  for (var off = 0; off + 128 <= dirBytes.length; off += 128) {
    var nameLen = u16(dirBytes, off + 64);
    var entryType = dirBytes.charCodeAt(off + 66);
    if (entryType === 0 || nameLen < 2 || nameLen > 64) continue;
    var u16Count = (nameLen >> 1) - 1;
    var nameChars = [];
    for (var ci = 0; ci < u16Count; ci++) {
      var ch = u16(dirBytes, off + ci * 2);
      if (ch === 0) break;
      nameChars.push(String.fromCharCode(ch));
    }
    var item = {
      name: nameChars.join(""),
      entryType: entryType,
      startSect: u32(dirBytes, off + 116),
      size: Math.min(u32(dirBytes, off + 120), bytes.length)
    };
    if (entryType === 5 && !rootEntry) rootEntry = item;
    else if (entryType === 2) streams.push(item);
  }
  if (!streams.length) return null;

  var miniStream = null;
  var miniFat = null;
  function readStreamBytes(entry) {
    if (entry.size === 0) return "";
    if (entry.size >= miniCutoff) return readChain(entry.startSect, entry.size);
    if (!rootEntry || firstMiniFatSect >= DIFSECT || numMiniFatSects === 0) return null;
    if (miniStream === null) {
      miniStream = readChain(rootEntry.startSect, rootEntry.size);
      var mfBytes = readChain(firstMiniFatSect, numMiniFatSects * sectorSize);
      miniFat = [];
      for (var mo = 0; mo + 4 <= mfBytes.length; mo += 4) miniFat.push(u32(mfBytes, mo));
    }
    var out = [];
    var collected = 0;
    var cur = entry.startSect;
    var maxSteps = Math.min(miniFat.length, Math.floor(miniStream.length / miniSectorSize) + 2);
    var visited = Object.create(null);
    for (var s = 0; cur < DIFSECT && s < maxSteps && collected < entry.size && !visited[cur]; s++) {
      visited[cur] = true;
      var mOff = cur * miniSectorSize;
      if (mOff >= miniStream.length) break;
      var piece = miniStream.slice(mOff, Math.min(miniStream.length, mOff + miniSectorSize));
      out.push(piece);
      collected += piece.length;
      cur = cur < miniFat.length ? miniFat[cur] : ENDOFCHAIN;
    }
    var raw = out.join("");
    return raw.length > entry.size ? raw.slice(0, entry.size) : raw;
  }

  var mtefNames = ["equation native", "equationnative", "equation"];
  for (var mi = 0; mi < mtefNames.length; mi++) {
    for (var si = 0; si < streams.length; si++) {
      if (streams[si].name.toLowerCase() === mtefNames[mi]) {
        var rawMtef = readStreamBytes(streams[si]);
        if (rawMtef && rawMtef.length >= 28) {
          var cbHdr = u16(rawMtef, 0);
          var cbObj = u32(rawMtef, 8);
          var payload = null;
          if (cbHdr === 28) {
            var avail = rawMtef.length - 28;
            payload = (cbObj > 0 && cbObj <= avail) ? rawMtef.slice(28, 28 + cbObj) : rawMtef.slice(28);
          } else {
            var v0 = rawMtef.charCodeAt(0);
            if (v0 === 3 || v0 === 5) payload = rawMtef;
          }
          if (payload) return { kind: "mtef", sig: "mtef:" + hashToggleSource(payload) };
        }
      }
    }
  }

  var streamSigs = [];
  for (var k = 0; k < streams.length; k++) {
    var content = readStreamBytes(streams[k]);
    if (content === null) return null;
    streamSigs.push(streams[k].name.toLowerCase() + ":" + hashToggleSource(content));
  }
  return { kind: "cfb", sig: "cfb:" + streamSigs.sort().join(",") };
}

function hasBatchEquationInXml(xml) {
  if (!xml) return false;
  var tree;
  try { tree = new DOMParser().parseFromString(xml, "application/xml"); } catch (_) { return false; }
  if (!tree.documentElement || tree.getElementsByTagName("parsererror").length) return false;

  var nsRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
  var nsPkg = tree.documentElement.namespaceURI;
  var parts = Object.create(null);
  var candidate = tree.documentElement;
  if (candidate.localName === "package") {
    var nodes = candidate.getElementsByTagNameNS(nsPkg, "part");
    for (var i = 0; i < nodes.length; i++) {
      var name = nodes[i].getAttributeNS(nsPkg, "name").replace(/^\//, "");
      parts[name] = nodes[i];
    }
    candidate = parts["word/document.xml"];
    if (!candidate) return false;
  }

  var nsMath = "http://schemas.openxmlformats.org/officeDocument/2006/math";
  if (candidate.getElementsByTagNameNS(nsMath, "oMath").length ||
      (candidate.localName === "oMath" && candidate.namespaceURI === nsMath)) {
    return true;
  }

  var oleObjects = candidate.getElementsByTagNameNS("urn:schemas-microsoft-com:office:office", "OLEObject");
  for (var j = 0; j < oleObjects.length; j++) {
    if (/^(?:equation\.|mathtype)/i.test(oleObjects[j].getAttribute("ProgID"))) return true;
  }

  var relationshipPart = parts["word/_rels/document.xml.rels"];
  if (!relationshipPart) return false;
  var imageIds = Object.create(null);
  var blips = candidate.getElementsByTagNameNS("http://schemas.openxmlformats.org/drawingml/2006/main", "blip");
  for (var k = 0; k < blips.length; k++) imageIds[blips[k].getAttributeNS(nsRel, "embed")] = true;
  var images = candidate.getElementsByTagNameNS("urn:schemas-microsoft-com:vml", "imagedata");
  for (var l = 0; l < images.length; l++) imageIds[images[l].getAttributeNS(nsRel, "id")] = true;

  var relationships = relationshipPart.getElementsByTagNameNS("http://schemas.openxmlformats.org/package/2006/relationships", "Relationship");
  for (var m = 0; m < relationships.length; m++) {
    var relationship = relationships[m];
    var id = relationship.getAttribute("Id");
    if (!id || !imageIds[id] || relationship.getAttribute("TargetMode") === "External" ||
        relationship.getAttribute("Type") !== nsRel + "/image") continue;
    var target = relationship.getAttribute("Target");
    // OPC relationship targets are resolved relative to the source document part.
    var segments = (target.charAt(0) === "/" ? target : "/word/" + target).split("/");
    var path = [];
    for (var n = 0; n < segments.length; n++) {
      if (segments[n] === "..") path.pop();
      else if (segments[n] && segments[n] !== ".") path.push(segments[n]);
    }
    var imagePart = parts[path.join("/")];
    if (imagePart && hasMathTypePreview(imagePart.getElementsByTagNameNS(nsPkg, "binaryData")[0])) return true;
  }
  return false;
}

/** Resolve an imported EMBED field without relying on the InlineShapes index. */
function mathTypeFieldRange(field, doc) {
  var code;
  try {
    code = field.Code;
    if (!code || !/^\s*EMBED\s+(?:Equation\.[\w.]+|MathType[\w.]*)(?=\s|$)/i.test(code.Text || "")) return null;
  } catch (_) { return null; }

  // Code/Result positions include the hidden field characters even when Text omits them.
  try {
    var result = field.Result;
    var start = code.Start - 1;
    var end = result.End + 1;
    if (doc && typeof code.Start === "number" && typeof code.End === "number" &&
        typeof result.Start === "number" && typeof result.End === "number" &&
        isFinite(start) && isFinite(end) && start >= 0 && code.End >= code.Start &&
        result.Start > code.End && result.End >= result.Start) {
      var complete = rangeInSourceStory(doc, code, start, end);
      if (typeof code.StoryType !== "number" || typeof complete.StoryType !== "number" ||
          code.StoryType === complete.StoryType) return complete;
    }
  } catch (_) {}

  // Some hosts hide field characters but expose the shape directly on the field.
  try {
    var shape = field.InlineShape;
    var source = shape && shape.Range;
    if (source && typeof source.Start === "number" && typeof source.End === "number" &&
        isFinite(source.Start) && isFinite(source.End) && source.End > source.Start) return source;
  } catch (_) {}
  return null;
}

/** Find live imported fields, including when document shape collections are stale. */
function findMathTypeFieldTargetsInRange(range, doc, knownTargets) {
  var list = [];
  if (!range || !doc) return list;
  var start;
  var end;
  try {
    start = range.Start;
    end = range.End;
    if (typeof start !== "number" || typeof end !== "number" ||
        !isFinite(start) || !isFinite(end) || end < start) return list;
  } catch (_) { return list; }
  var seen = Object.create(null);
  var knownShapes = [];
  for (var knownIndex = 0; knownTargets && knownIndex < knownTargets.length; knownIndex++) {
    var known = knownTargets[knownIndex];
    if (known && known.isOmml === false) {
      var knownEnd = typeof known.sourceEnd === "number" ? Math.max(known.end, known.sourceEnd) : known.end;
      knownShapes.push({ start: known.start, end: knownEnd });
    }
  }
  function findOverlappingKnownShape(sStart, sEnd) {
    for (var kIdx = 0; kIdx < knownShapes.length; kIdx++) {
      var shapeSpan = knownShapes[kIdx];
      if (shapeSpan.start < sEnd && shapeSpan.end > sStart) return shapeSpan;
    }
    return null;
  }
  function scan(owner) {
    try {
      var fields = owner && owner.Fields;
      var count = fields ? Number(fields.Count) : 0;
      if (!isFinite(count) || count < 1) return false;
      var accepted = visitBoundedEquationCollection(fields, start, end, function (field) {
        var code = field.Code;
        if (code && typeof code.Start === "number") return code.Start - 1;
        return field.InlineShape.Range.Start;
      }, function (field) {
        var source = mathTypeFieldRange(field, doc);
        if (!source) return false;
        var sourceStart = source.Start;
        var sourceEnd = source.End;
        if (start === end ? (start < sourceStart || start > sourceEnd)
            : (sourceStart < start || sourceEnd > end)) return false;
        if (!sameSourceStory(range, source)) return false;
        var key = sourceStart + ":" + sourceEnd;
        if (seen[key]) return true;
        var overlappingShape = findOverlappingKnownShape(sourceStart, sourceEnd);
        if (overlappingShape) {
          seen[key] = true;
          if (overlappingShape.start <= sourceStart && overlappingShape.end >= sourceEnd) return true;
          list.push({ start: sourceStart, end: sourceEnd, sourceEnd: sourceEnd,
            sourceRange: source, isDisplay: isWriterCenterlineEquation(doc, source, false), isOmml: false });
          return true;
        }
        if (!hasBatchEquationInXml(compactFlatOpcXml(source.WordOpenXML || ""))) return false;
        seen[key] = true;
        list.push({ start: sourceStart, end: sourceEnd, sourceEnd: sourceEnd,
          sourceRange: source, isDisplay: isWriterCenterlineEquation(doc, source, false), isOmml: false });
        return true;
      });
      return accepted === count;
    } catch (_) { return false; }
  }
  if (!scan(range)) {
    var selectionComplete = false;
    try { selectionComplete = scan(wps.Application.Selection); } catch (_) {}
    if (!selectionComplete) {
      var beforeDocument = list.length;
      scan(doc);
      if (list.length === beforeDocument) {
        try { scan(doc.Content); } catch (_) {}
      }
    }
  }
  list.sort(function (left, right) { return left.start - right.start; });
  if (list.length) wpsLog("ToggleLatex: found " + list.length + " live MathType EMBED fields in [" +
    start + ".." + end + "]");
  return list;
}

/** Log bounded field metadata when discovery fails, without document text or XML. */
function logMathTypeFieldDiagnostics(doc) {
  function bounds(range) {
    try { return range ? [range.Start, range.End] : null; } catch (_) { return null; }
  }
  try {
    var fields = doc && doc.Fields;
    var count = fields ? Math.min(Number(fields.Count), 3) : 0;
    for (var index = 1; index <= count; index++) {
      var info = { index: index };
      var code = null;
      var result = null;
      try {
        var field = fields.Item(index);
        try {
          code = field.Code;
          var text = code && code.Text;
          info.codeTextType = typeof text;
          if (typeof text === "string") {
            info.codeLength = text.length;
            info.codePrefix = [];
            for (var prefixIndex = 0; prefixIndex < Math.min(text.length, 3); prefixIndex++) {
              info.codePrefix.push(text.charCodeAt(prefixIndex));
            }
            info.isEquationCode = /^\s*EMBED\s+(?:Equation\.[\w.]+|MathType[\w.]*)(?=\s|$)/i.test(text);
          }
          info.code = bounds(code);
        } catch (_) { info.codeUnavailable = true; }
        try { result = field.Result; info.result = bounds(result); } catch (_) { info.resultUnavailable = true; }
        try { info.shape = bounds(field.InlineShape.Range); } catch (_) { info.shapeUnavailable = true; }
        if (code && result && typeof code.Start === "number" && typeof result.End === "number") {
          try {
            var full = doc.Range(code.Start - 1, result.End + 1);
            var xml = full.WordOpenXML || "";
            info.full = bounds(full);
            info.xmlLength = xml.length;
            info.hasEquationXml = hasBatchEquationInXml(xml);
            var first = doc.Range(code.Start - 1, code.Start).Text || "";
            var last = doc.Range(result.End, result.End + 1).Text || "";
            info.edgeChars = [first.length ? first.charCodeAt(0) : -1, last.length ? last.charCodeAt(0) : -1];
          } catch (_) { info.fullUnavailable = true; }
        }
      } catch (_) { info.fieldUnavailable = true; }
      wpsLog("ToggleLatex: live field diagnostics " + JSON.stringify(info));
    }
  } catch (_) {}
}

/** Probe each owner independently because some WPS range getters throw. */
function hasEquationCollection(owner, name) {
  try { return !!owner && typeof owner[name] !== "undefined"; } catch (_) { return false; }
}

/** Visit selected equation objects, falling back to bounded document collections. */
function visitRangeEquations(range, doc, name, visit, includeSelection) {
  if (!range) return;
  var start = null;
  var end = null;
  try {
    if (typeof range.Start === "number" && isFinite(range.Start) &&
        typeof range.End === "number" && isFinite(range.End) && range.End > range.Start) {
      start = range.Start;
      end = range.End;
    }
  } catch (_) {}

  function scan(owner) {
    try {
      var collection = owner && owner[name];
      return visitBoundedEquationCollection(collection, start, end, function (object) {
        return object.Range.Start;
      }, function (object) {
        var source = object && object.Range;
        if (!source) return false;
        var sourceStart = source.Start;
        var sourceEnd = source.End;
        if (typeof sourceStart !== "number" || !isFinite(sourceStart) ||
            typeof sourceEnd !== "number" || !isFinite(sourceEnd) || sourceEnd <= sourceStart) return false;
        var selectedEnd = name === "InlineShapes" ? Math.min(sourceEnd, sourceStart + 1) : sourceEnd;
        if (start !== null && (sourceStart < start || selectedEnd > end)) return false;
        if (!sameSourceStory(range, source)) return false;
        return visit(object, source);
      });
    } catch (_) {}
    return 0;
  }

  if (scan(range)) return;
  if (includeSelection !== false) {
    try {
      if (scan(wps.Application.Selection)) return;
    } catch (_) {}
  }
  // Unbounded fallback could select unrelated equations or another story.
  if (!doc || start === null) return;
  var found = scan(doc);
  if (!found) {
    try { found = scan(doc.Content); } catch (_) {}
  }
  if (found) wpsLog("ToggleLatex: found " + found + " " + name +
    " through the document collection in [" + start + ".." + end + "]");
}

function isDisplayOmml(omath, source) {
  try {
    if (omath && omath.Type === 0) return true;
  } catch (_) {}
  try {
    if (omath && omath.ParentOMathPara !== null && typeof omath.ParentOMathPara !== "undefined") return true;
  } catch (_) {}
  try {
    var xml = (source && source.WordOpenXML) || "";
    if (/<(?:[A-Za-z_][\w.-]*:)?oMathPara(?:\s|>)/.test(xml)) return true;
  } catch (_) {}
  return false;
}

function isWriterCenterlineEquation(doc, eqRange, isOmml, omathObj) {
  if (isOmml && isDisplayOmml(omathObj, eqRange)) return true;
  try {
    doc = documentForSourceStory(doc, eqRange);
    var paragraph = eqRange.Paragraphs.Item(1).Range;
    var contentEnd = trimTrailingBreaks(doc, paragraph.Start, paragraph.End);
    var start = eqRange.Start;
    var end = eqRange.End;
    // EMBED instruction text belongs to the equation, including hidden field bounds.
    try {
      var fields = eqRange.Fields;
      for (var index = 1; fields && index <= fields.Count; index++) {
        var complete = mathTypeFieldRange(fields.Item(index), doc);
        if (complete && complete.Start <= end && complete.End >= start) {
          start = Math.min(start, complete.Start);
          end = Math.max(end, complete.End);
        }
      }
    } catch (_) {}
    if (start < paragraph.Start || end > paragraph.End ||
        writerRangeHasContent(doc.Range(paragraph.Start, start)) ||
        writerRangeHasContent(doc.Range(Math.min(end, contentEnd), contentEnd))) return false;
    try { if (paragraph.ParagraphFormat.Alignment === 1) return true; } catch (_) {}
    try {
      var style = paragraph.Style;
      var name = typeof style === "string" ? style : (style.NameLocal || style.Name || "");
      if (String(name).toLowerCase() === "mtdisplayequation") return true;
    } catch (_) {}
  } catch (_) {}
  return false;
}

/** Scan native equations without reading unrelated inline shapes or XML. */
function findOmmlTargetsInRange(range, doc, includeSelection) {
  var list = [];
  visitRangeEquations(range, doc, "OMaths", function (omath, source) {
    var isDisplay = isWriterCenterlineEquation(doc, source, true, omath);
    list.push({
      start: source.Start,
      end: source.End,
      sourceObject: omath,
      sourceRange: source,
      isDisplay: isDisplay,
      isOmml: true
    });
    return true;
  }, includeSelection);
  list.sort(function (left, right) { return left.start - right.start; });
  return list;
}

/**
 * Scan a range for all equation targets (InlineShapes with MathType/OMML XML and native OMaths).
 * Returns lightweight target metadata sorted by start ascending.
 */
function findAllEquationTargetsInRange(range, doc) {
  var list = [];
  if (!range) return list;

  function processShape(shape, sourceRange) {
    try {
      var cls = quickClassifyShape(shape);
      if (cls < 0) return false;
      var sXml = "";
      if (cls === 0) {
        try { sXml = compactFlatOpcXml(sourceRange.WordOpenXML || ""); } catch (_) {}
      }
      if (cls === 1 || hasBatchEquationInXml(sXml)) {
        var sStart = sourceRange.Start;
        var sEnd = sourceRange.End;
        list.push({
          start: sStart,
          end: Math.min(sEnd, sStart + 1),
          sourceEnd: sEnd,
          sourceObject: shape,
          sourceRange: sourceRange,
          isDisplay: isWriterCenterlineEquation(doc, sourceRange, false),
          isOmml: false
        });
        return true;
      }
    } catch (_) {}
    return false;
  }

  // 1. Prefer local shapes; document fallback stays inside the selected bounds.
  visitRangeEquations(range, doc, "InlineShapes", processShape);

  // 2. Native equations may also be exposed only by the document collection.
  var omList = findOmmlTargetsInRange(range, doc);
  for (var j = 0; j < omList.length; j++) {
    list.push(omList[j]);
  }

  // Fresh imports may have fields before their InlineShapes index is populated.
  // Reuse classified shapes to avoid exporting their large OLE packages twice.
  list = list.concat(findMathTypeFieldTargetsInRange(range, doc, list));

  function effectiveTargetEnd(item) {
    if (!item) return 0;
    return typeof item.sourceEnd === "number" ? Math.max(item.end, item.sourceEnd) : item.end;
  }

  // Sort ascending by start offset, widest effective span first on ties
  list.sort(function (left, right) {
    return left.start - right.start || effectiveTargetEnd(right) - effectiveTargetEnd(left);
  });

  // Filter out overlapping/duplicate targets using effective source bounds
  var uniqueList = [];
  for (var k = 0; k < list.length; k++) {
    if (k === 0 || list[k].start >= effectiveTargetEnd(uniqueList[uniqueList.length - 1])) {
      uniqueList.push(list[k]);
    }
  }

  return uniqueList;
}



EqnTideModules.register("extraction", "insertion");
