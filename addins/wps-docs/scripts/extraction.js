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











/** Scan native equations without reading unrelated inline shapes or XML. */
function findOmmlTargetsInRange(range) {
  var list = [];
  if (!range) return list;
  try {
    var omaths = range.OMaths;
    if ((!omaths || omaths.Count === 0) && wps.Application && wps.Application.Selection && wps.Application.Selection.OMaths) {
      omaths = wps.Application.Selection.OMaths;
    }
    if (omaths && omaths.Count > 0) {
      for (var j = 1; j <= omaths.Count; j++) {
        var omath = omaths.Item(j);
        if (!omath || !omath.Range) continue;
        try {
          var isDisp = false;
          try { isDisp = (omath.ParentOMathPara !== null && typeof omath.ParentOMathPara !== "undefined"); } catch (_) {}
          list.push({
            start: omath.Range.Start,
            end: omath.Range.End,
            sourceObject: omath,
            isDisplay: isDisp,
            isOmml: true
          });
        } catch (_) {}
      }
    }
  } catch (e) {
    wpsLog("findOmmlTargetsInRange error: " + e);
  }
  return list;
}

/**
 * Scan a range for all equation targets (InlineShapes with MathType/OMML XML and native OMaths).
 * Returns lightweight target metadata sorted by start ascending.
 */
function findAllEquationTargetsInRange(range, doc) {
  var list = [];
  if (!range) return list;

  function processShape(shape) {
    if (!shape || !shape.Range) return;
    try {
      var cls = quickClassifyShape(shape);
      if (cls < 0) return;
      var sXml = "";
      if (cls === 0) {
        try { sXml = shape.Range.WordOpenXML || ""; } catch (_) {}
      }
      if (cls === 1 || hasBatchEquationInXml(sXml)) {
        var sourceRange = shape.Range;
        var sStart = sourceRange.Start;
        var sEnd = sourceRange.End;
        list.push({
          start: sStart,
          end: Math.min(sEnd, sStart + 1),
          sourceEnd: sEnd,
          sourceObject: shape,
          isDisplay: false,
          isOmml: false
        });
      }
    } catch (_) {}
  }

  // 1. Shapes from range.InlineShapes or selection.InlineShapes
  try {
    var shapes = range.InlineShapes;
    if ((!shapes || shapes.Count === 0) && wps.Application && wps.Application.Selection && wps.Application.Selection.InlineShapes) {
      shapes = wps.Application.Selection.InlineShapes;
    }
    if (shapes && shapes.Count > 0) {
      for (var i = 1; i <= shapes.Count; i++) {
        processShape(shapes.Item(i));
      }
    }
  } catch (e) {
    wpsLog("findAllEquationTargetsInRange InlineShapes error: " + e);
  }

  // 2. OMaths from range.OMaths or selection.OMaths
  var omList = findOmmlTargetsInRange(range);
  for (var j = 0; j < omList.length; j++) {
    list.push(omList[j]);
  }

  // Sort ascending by start offset
  list.sort(function (a, b) { return a.start - b.start; });

  // Filter out duplicates (if any item shares the exact start offset)
  var uniqueList = [];
  for (var k = 0; k < list.length; k++) {
    if (k === 0 || list[k].start >= uniqueList[uniqueList.length - 1].end) {
      uniqueList.push(list[k]);
    }
  }

  return uniqueList;
}



EqnTideModules.register("extraction", "insertion");
