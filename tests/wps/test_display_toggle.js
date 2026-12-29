'use strict';

const assert = require('node:assert/strict');
const path = require('node:path');
const vm = require('node:vm');
const { DOMParser, XMLSerializer } = require('@xmldom/xmldom');
const { loadEntry } = require('./entry_scripts');
const { fakeClock } = require('./helpers/clock');

const MATHTYPE_PACKAGE_XML =
  '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
  '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
  '<pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">' +
  '<pkg:xmlData><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" ' +
  'xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" ' +
  'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p>' +
  '<w:r><w:rPr><w:position w:val="-4"/></w:rPr><w:object w:dxaOrig="400" w:dyaOrig="240">' +
  '<v:shape id="_x0000_i1" type="#_x0000_t75" style="width:20pt;height:12pt" o:ole="">' +
  '<v:imagedata r:id="rIdImg1" o:title=""/></v:shape>' +
  '<o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ShapeID="_x0000_i1" DrawAspect="Content" ObjectID="_1" r:id="rIdOle1"/>' +
  '</w:object></w:r></w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';

function makeOmmlParagraphXml(ommlInner, pPrXml = '') {
  return (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
    '<pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">' +
    '<pkg:xmlData><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" ' +
    'xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" ' +
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" ' +
    'xmlns:o="urn:schemas-microsoft-com:office:office">' +
    '<w:body><w:p>' + pPrXml + ommlInner + '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>'
  );
}

const DEFAULT_FONT = {
  Name: 'Times New Roman',
  Size: 13,
  Bold: 0,
  Italic: 0,
  Position: 0,
  Subscript: false,
  Superscript: false
};

const DEFAULT_PARA_FORMAT = {
  Alignment: 0,
  FirstLineIndent: 0,
  CharacterUnitFirstLineIndent: 0,
  LeftIndent: 0,
  RightIndent: 0,
  Style: 'Normal'
};

function collection(items) {
  return {
    Count: items.length,
    Item(index) {
      if (index < 1 || index > items.length) throw new Error('Collection index out of bounds');
      return items[index - 1];
    }
  };
}

/**
 * Minimal LaTeX delimiter scanner mirroring Rust `scan_delimited_latex` for test fixtures.
 */
function findTikzSpansFixture(text) {
  if (!text.includes('\\begin{tikzpicture}')) return [];
  const spans = [];
  let depth = 0;
  let start = 0;
  let pos = 0;
  while (pos < text.length) {
    if (text.startsWith('\\begin{tikzpicture}', pos)) {
      if (depth === 0) start = pos;
      depth += 1;
      pos += '\\begin{tikzpicture}'.length;
    } else if (text.startsWith('\\end{tikzpicture}', pos)) {
      pos += '\\end{tikzpicture}'.length;
      if (depth > 0) {
        depth -= 1;
        if (depth === 0) spans.push([start, pos]);
      }
    } else if (text[pos] === '%') {
      const nl = text.slice(pos).search(/[\r\n\u000b]/);
      pos += nl === -1 ? text.length - pos : nl;
    } else if (text[pos] === '\\') {
      pos += Math.min(2, text.length - pos);
    } else {
      pos += 1;
    }
  }
  return spans;
}

function scanLatexFixture(text) {
  const tikzSpans = findTikzSpansFixture(text);
  const matches = [];
  let pos = 0;
  while (pos < text.length) {
    const tikz = tikzSpans.find(([start, end]) => pos >= start && pos < end);
    if (tikz) {
      pos = tikz[1];
      continue;
    }
    if (text[pos] === '$' && text[pos + 1] === '$') {
      const close = text.indexOf('$$', pos + 2);
      if (close !== -1) {
        const inner = text.slice(pos + 2, close);
        const crossesTikz = tikzSpans.some(([s, e]) => s < close && pos + 2 < e);
        if (!crossesTikz && !/\u0007/.test(inner) && !/\r[ \t]*\r/.test(inner) && inner.trim().length > 0) {
          matches.push({
            utf16_start: pos,
            utf16_end: close + 2,
            raw: text.slice(pos, close + 2),
            latex: /[\r\n\v]/.test(inner) ? inner : inner.trim(),
            delimiter: '$$'
          });
          pos = close + 2;
          continue;
        }
      }
      pos += 2;
      continue;
    }
    if (text[pos] === '$') {
      const close = text.indexOf('$', pos + 1);
      if (close !== -1) {
        const inner = text.slice(pos + 1, close);
        const crossesTikz = tikzSpans.some(([s, e]) => s < close && pos + 1 < e);
        if (!crossesTikz && !/[\r\n\u0007]/.test(inner) && inner.trim().length > 0) {
          matches.push({
            utf16_start: pos,
            utf16_end: close + 1,
            raw: text.slice(pos, close + 1),
            latex: inner.trim(),
            delimiter: '$'
          });
          pos = close + 1;
          continue;
        }
      }
      pos += 1;
      continue;
    }
    if (text[pos] === '\\' && text[pos + 1] === '[') {
      const close = text.indexOf('\\]', pos + 2);
      if (close !== -1) {
        const inner = text.slice(pos + 2, close);
        const crossesTikz = tikzSpans.some(([s, e]) => s < close && pos + 2 < e);
        if (!crossesTikz && !/\u0007/.test(inner) && !/\r[ \t]*\r/.test(inner) && inner.trim().length > 0) {
          matches.push({
            utf16_start: pos,
            utf16_end: close + 2,
            raw: text.slice(pos, close + 2),
            latex: /[\r\n\v]/.test(inner) ? inner : inner.trim(),
            delimiter: '\\['
          });
          pos = close + 2;
          continue;
        }
      }
      pos += 2;
      continue;
    }
    if (text[pos] === '\\' && text[pos + 1] === '(') {
      const close = text.indexOf('\\)', pos + 2);
      if (close !== -1) {
        const inner = text.slice(pos + 2, close);
        const crossesTikz = tikzSpans.some(([s, e]) => s < close && pos + 2 < e);
        if (!crossesTikz && !/[\r\n\u0007]/.test(inner) && inner.trim().length > 0) {
          matches.push({
            utf16_start: pos,
            utf16_end: close + 2,
            raw: text.slice(pos, close + 2),
            latex: inner.trim(),
            delimiter: '\\('
          });
          pos = close + 2;
          continue;
        }
      }
      pos += 2;
      continue;
    }
    pos += 1;
  }
  return matches;
}

/**
 * Paragraph-aware mock WPS Writer host supporting paragraph splits, per-paragraph
 * formatting, table cells (\r\u0007), MathType OLE shapes, EMBED fields, OMML, and fault injection.
 */
function createParagraphHost(initialParagraphs, options = {}) {
  const paragraphs = initialParagraphs.map(item => ({
    text: item.text,
    format: { ...DEFAULT_PARA_FORMAT, ...(item.format || {}) },
    cellId: item.cellId || null
  }));
  let text = paragraphs.map(p => p.text).join('');
  let objects = [];
  let fields = [];
  const fonts = Array.from({ length: text.length }, () => ({ ...DEFAULT_FONT }));
  const faults = options.faults || {};
  let insertXmlCount = 0;

  function computeParagraphSpans() {
    const spans = [];
    let offset = 0;
    let paraIdx = 0;
    while (offset < text.length) {
      let end = text.indexOf('\r', offset);
      if (end === -1) {
        end = text.length;
      } else {
        end += 1;
        if (text[end] === '\u0007') end += 1;
      }
      const meta = paragraphs[paraIdx] || {
        format: { ...DEFAULT_PARA_FORMAT },
        cellId: null
      };
      spans.push({ index: paraIdx, start: offset, end, meta });
      offset = end;
      paraIdx += 1;
    }
    if (spans.length === 0) {
      spans.push({ index: 0, start: 0, end: 0, meta: paragraphs[0] || { format: { ...DEFAULT_PARA_FORMAT }, cellId: null } });
    }
    return spans;
  }

  function paragraphIndexAt(pos) {
    const spans = computeParagraphSpans();
    for (let i = 0; i < spans.length; i++) {
      if (pos >= spans[i].start && pos < spans[i].end) return i;
    }
    return spans.length - 1;
  }

  function syncParagraphMetaForEdit(start, end, replacement) {
    const spansBefore = computeParagraphSpans();
    const startParaIdx = paragraphIndexAt(Math.min(start, Math.max(0, text.length - 1)));
    const endParaIdx = end > start ? paragraphIndexAt(Math.min(end - 1, Math.max(0, text.length - 1))) : startParaIdx;
    const baseMeta = spansBefore[startParaIdx]?.meta || { format: { ...DEFAULT_PARA_FORMAT }, cellId: null };
    const removedParagraphs = (text.slice(start, end).match(/\r/g) || []).length;
    const addedBreaks = (replacement.match(/\r/g) || []).length;
    if (removedParagraphs > 0) {
      paragraphs.splice(startParaIdx + 1, removedParagraphs);
    }
    if (addedBreaks > 0) {
      const copies = Array.from({ length: addedBreaks }, () => ({
        text: '',
        format: { ...baseMeta.format },
        cellId: baseMeta.cellId
      }));
      paragraphs.splice(startParaIdx + 1, 0, ...copies);
    }
  }

  function replaceRaw(start, end, replacement, font = DEFAULT_FONT) {
    syncParagraphMetaForEdit(start, end, replacement);
    text = text.slice(0, start) + replacement + text.slice(end);
    const insertedFonts = Array.from({ length: replacement.length }, () => ({ ...font }));
    fonts.splice(start, end - start, ...insertedFonts);
    const shift = replacement.length - (end - start);
    objects = objects.filter(obj => obj.end <= start || obj.start >= end);
    for (const obj of objects) {
      if (obj.start >= end) { obj.start += shift; obj.end += shift; }
    }
    fields = fields.filter(fld => fld.end <= start || fld.start >= end);
    for (const fld of fields) {
      if (fld.start >= end) {
        fld.start += shift; fld.end += shift;
        fld.codeStart += shift; fld.codeEnd += shift;
        fld.resultStart += shift; fld.resultEnd += shift;
      }
    }
  }

  function cellRangeFor(cellId) {
    if (!cellId) return null;
    const spans = computeParagraphSpans().filter(s => s.meta.cellId === cellId);
    if (!spans.length) return null;
    return range(spans[0].start, spans[spans.length - 1].end);
  }

  function makeParagraphObject(spanIndex) {
    const spans = computeParagraphSpans();
    const span = spans[spanIndex];
    if (!span) return null;
    return {
      get Range() { return range(span.start, span.end); },
      Previous(count = 1) {
        const nextIdx = spanIndex - count;
        return nextIdx >= 0 ? makeParagraphObject(nextIdx) : null;
      },
      Next(count = 1) {
        const nextIdx = spanIndex + count;
        return nextIdx < computeParagraphSpans().length ? makeParagraphObject(nextIdx) : null;
      }
    };
  }

  function makeParagraphFormatProxy(rangeStartFn, rangeEndFn) {
    return new Proxy({}, {
      get(_target, prop) {
        const spans = computeParagraphSpans();
        const sIdx = paragraphIndexAt(Math.min(rangeStartFn(), Math.max(0, text.length - 1)));
        const ePos = rangeEndFn() > rangeStartFn() ? rangeEndFn() - 1 : rangeStartFn();
        const eIdx = paragraphIndexAt(Math.min(ePos, Math.max(0, text.length - 1)));
        const vals = [];
        for (let i = sIdx; i <= eIdx; i++) vals.push(spans[i]?.meta.format[prop]);
        if (new Set(vals).size > 1) return 9999999;
        return vals[0];
      },
      set(_target, prop, value) {
        const spans = computeParagraphSpans();
        const sIdx = paragraphIndexAt(Math.min(rangeStartFn(), Math.max(0, text.length - 1)));
        const ePos = rangeEndFn() > rangeStartFn() ? rangeEndFn() - 1 : rangeStartFn();
        const eIdx = paragraphIndexAt(Math.min(ePos, Math.max(0, text.length - 1)));
        for (let i = sIdx; i <= eIdx; i++) {
          if (spans[i]) {
            spans[i].meta.format[prop] = value;
            // Simulate Asian WPS quirk: changing CharacterUnitFirstLineIndent resets FirstLineIndent if set after.
            if (prop === 'CharacterUnitFirstLineIndent' && value !== 0) {
              spans[i].meta.format.FirstLineIndent = value * 12;
            }
          }
        }
        return true;
      }
    });
  }

  function makeShapeProxy(obj) {
    return {
      AlternativeText: 'EqnTide equation',
      Type: 1,
      Width: 20,
      Height: 12,
      OLEFormat: { ProgID: 'Equation.DSMT4' },
      get Range() { return range(obj.start, obj.end); }
    };
  }

  function makeOmathProxy(obj) {
    return {
      Type: obj.ommlDisplay ? 0 : 1,
      ParentOMathPara: obj.ommlDisplay ? {} : null,
      get Range() { return range(obj.start, obj.end); }
    };
  }

  function makeFieldProxy(fld) {
    return {
      get Code() { return range(fld.codeStart, fld.codeEnd); },
      get Result() { return range(fld.resultStart, fld.resultEnd); },
      get InlineShape() {
        const found = objects.find(o => !o.omml && o.start >= fld.resultStart && o.end <= fld.resultEnd);
        return found ? makeShapeProxy(found) : null;
      }
    };
  }

  const doc = { FullName: '/display-fixture.docx', Name: 'display-fixture.docx' };
  const inStoryToken = function inStory(other) { return !!other && other.InStory === inStoryToken; };

  function range(start = 0, end = text.length, wholeStory = false) {
    let rStart = start;
    let rEnd = end;
    const currentEnd = () => (wholeStory ? text.length : rEnd);

    const fontProxy = new Proxy({}, {
      get(_target, prop) {
        const vals = fonts.slice(rStart, currentEnd()).map(item => item[prop]);
        if (new Set(vals).size > 1) return prop === 'Name' ? '' : 9999999;
        return fonts[rStart]?.[prop] ?? DEFAULT_FONT[prop];
      },
      set(_target, prop, value) {
        for (let i = rStart; i < currentEnd(); i++) fonts[i][prop] = value;
        return true;
      }
    });

    const rng = {
      Document: doc,
      StoryType: 1,
      InStory: inStoryToken,
      get Start() { return rStart; },
      set Start(v) { rStart = v; },
      get End() { return currentEnd(); },
      set End(v) { wholeStory = false; rEnd = v; },
      get Text() { return text.slice(rStart, currentEnd()); },
      set Text(value) {
        if (faults.onSetText && faults.onSetText(rStart, currentEnd(), value)) {
          throw new Error('Injected Text failure');
        }
        replaceRaw(rStart, currentEnd(), value);
      },
      Font: fontProxy,
      ParagraphFormat: makeParagraphFormatProxy(() => rStart, currentEnd),
      get Style() {
        const idx = paragraphIndexAt(Math.min(rStart, Math.max(0, text.length - 1)));
        const spans = computeParagraphSpans();
        const styleName = spans[idx]?.meta.format.Style || 'Normal';
        return { NameLocal: styleName, Name: styleName, Font: { ...DEFAULT_FONT } };
      },
      get Duplicate() { return range(rStart, currentEnd(), wholeStory); },
      SetRange(s, e) { rStart = s; rEnd = e; wholeStory = false; },
      WholeStory() { rStart = 0; wholeStory = true; },
      Delete() { replaceRaw(rStart, currentEnd(), ''); },
      InsertXML(xml) {
        insertXmlCount += 1;
        if (faults.failInsertXmlAt && faults.failInsertXmlAt === insertXmlCount) {
          // Simulate partial mutation before failure to verify rollback!
          replaceRaw(rStart, currentEnd(), 'CORRUPT');
          throw new Error('Injected InsertXML failure');
        }
        const fixtureMatch = xml.match(/^<fixture>([\s\S]*)<\/fixture>$/);
        if (fixtureMatch) {
          const decoded = JSON.parse(fixtureMatch[1]);
          replaceRaw(rStart, currentEnd(), decoded.text);
          for (const obj of decoded.objects || []) {
            objects.push({ ...obj, start: rStart + obj.start, end: rStart + obj.end });
          }
          return;
        }
        if (/ProgID=["']Equation\./i.test(xml)) {
          const latexTag = xml.match(/data-latex="([^"]*)"/);
          replaceRaw(rStart, currentEnd(), '\u0001\r');
          objects.push({
            start: rStart,
            end: rStart + 1,
            xml,
            omml: false,
            latex: latexTag ? latexTag[1] : 'eq'
          });
          return;
        }
        // OMML paragraph rewrite: parse <w:t> text and <w:jc> alignment from rewritten Flat OPC XML.
        const dom = new DOMParser().parseFromString(xml, 'application/xml');
        const textNodes = dom.getElementsByTagNameNS('http://schemas.openxmlformats.org/wordprocessingml/2006/main', 't');
        let plain = '';
        for (let i = 0; i < textNodes.length; i++) plain += textNodes[i].textContent || '';
        const hasTrailingBreak = text.slice(rStart, currentEnd()).endsWith('\r');
        replaceRaw(rStart, currentEnd(), plain + (hasTrailingBreak ? '\r' : ''));
        const jcNodes = dom.getElementsByTagNameNS('http://schemas.openxmlformats.org/wordprocessingml/2006/main', 'jc');
        if (jcNodes.length > 0) {
          const val = jcNodes[0].getAttributeNS('http://schemas.openxmlformats.org/wordprocessingml/2006/main', 'val') ||
            jcNodes[0].getAttribute('w:val');
          const pIdx = paragraphIndexAt(rStart);
          const spans = computeParagraphSpans();
          if (spans[pIdx]) spans[pIdx].meta.format.Alignment = val === 'center' ? 1 : 0;
        }
      },
      get WordOpenXML() {
        const matchingObjs = objects.filter(o => o.start >= rStart && o.end <= currentEnd());
        if (matchingObjs.length === 1 && matchingObjs[0].start === rStart && matchingObjs[0].end === currentEnd()) {
          return matchingObjs[0].xml;
        }
        if (matchingObjs.length > 0 && matchingObjs.every(o => o.omml)) {
          const inner = matchingObjs.map(o => o.ommlXml).join('');
          const pIdx = paragraphIndexAt(rStart);
          const spans = computeParagraphSpans();
          const align = spans[pIdx]?.meta.format.Alignment === 1 ? '<w:pPr><w:jc w:val="center"/></w:pPr>' : '';
          return makeOmmlParagraphXml(inner, align);
        }
        return '<fixture>' + JSON.stringify({
          text: rng.Text,
          objects: matchingObjs.map(o => ({ ...o, start: o.start - rStart, end: o.end - rStart }))
        }) + '</fixture>';
      },
      get InlineShapes() {
        return collection(objects.filter(o => !o.omml && o.start >= rStart && o.end <= currentEnd()).map(makeShapeProxy));
      },
      get OMaths() {
        return collection(objects.filter(o => o.omml && o.start >= rStart && o.end <= currentEnd()).map(makeOmathProxy));
      },
      get Fields() {
        return collection(fields.filter(f => f.end > rStart && f.start < currentEnd()).map(makeFieldProxy));
      },
      get Paragraphs() {
        const spans = computeParagraphSpans();
        const sIdx = paragraphIndexAt(Math.min(rStart, Math.max(0, text.length - 1)));
        const ePos = currentEnd() > rStart ? currentEnd() - 1 : rStart;
        const eIdx = paragraphIndexAt(Math.min(ePos, Math.max(0, text.length - 1)));
        const items = [];
        for (let i = sIdx; i <= eIdx; i++) items.push(makeParagraphObject(i));
        return collection(items);
      },
      get Cells() {
        const spans = computeParagraphSpans();
        const sIdx = paragraphIndexAt(Math.min(rStart, Math.max(0, text.length - 1)));
        const cellId = spans[sIdx]?.meta.cellId;
        if (!cellId) return collection([]);
        const cRange = cellRangeFor(cellId);
        return collection([{ Range: cRange }]);
      },
      Select() { select(rng); }
    };
    return rng;
  }

  const app = { ScreenUpdating: true, ScreenRefresh() {}, ActiveDocument: doc };
  function select(rng) {
    const caretFont = { ...DEFAULT_FONT };
    app.Selection = {
      get Start() { return rng.Start; },
      get End() { return rng.End; },
      get Range() { return rng; },
      get Text() { return rng.Text; },
      get Font() { return rng.Start === rng.End ? caretFont : rng.Font; },
      get InlineShapes() { return rng.InlineShapes; },
      get OMaths() { return rng.OMaths; },
      get Fields() { return rng.Fields; },
      get Paragraphs() { return rng.Paragraphs; }
    };
  }

  doc.Range = (s, e) => range(s, e);
  Object.defineProperty(doc, 'Content', { get() { return range(0, text.length, true); } });
  for (const prop of ['InlineShapes', 'OMaths', 'Fields']) {
    Object.defineProperty(doc, prop, { get() { return doc.Content[prop]; } });
  }
  select(range(0, 0));

  function addMathType(start, latex, end = start + 1) {
    const xml = MATHTYPE_PACKAGE_XML.replace('o:ole=""', 'o:ole="" data-latex="' + latex + '"');
    const obj = { start, end, xml, omml: false, latex };
    objects.push(obj);
    return obj;
  }

  function addEmbedMathTypeField(start, latex) {
    // Layout: \x13 EMBED Equation.DSMT4 \x14 \u0001 \x15
    const codeText = ' EMBED Equation.DSMT4 ';
    const full = '\u0013' + codeText + '\u0014\u0001\u0015';
    replaceRaw(start, start, full);
    const codeStart = start + 1;
    const codeEnd = codeStart + codeText.length;
    const resultStart = codeEnd + 1;
    const resultEnd = resultStart + 1;
    const fieldEnd = resultEnd + 1;
    const xml = MATHTYPE_PACKAGE_XML.replace('o:ole=""', 'o:ole="" data-latex="' + latex + '"');
    objects.push({ start: resultStart, end: resultEnd, xml, omml: false, latex });
    fields.push({ start, end: fieldEnd, codeStart, codeEnd, resultStart, resultEnd });
    return { start, end: fieldEnd, shapeStart: resultStart, shapeEnd: resultEnd };
  }

  function addOmml(start, end, latex, isDisplayOmml) {
    const inner = isDisplayOmml
      ? '<m:oMathPara><m:oMath><m:r><m:t>' + latex + '</m:t></m:r></m:oMath></m:oMathPara>'
      : '<m:oMath><m:r><m:t>' + latex + '</m:t></m:r></m:oMath>';
    const xml = makeOmmlParagraphXml(inner);
    const obj = { start, end, xml, omml: true, ommlDisplay: isDisplayOmml, ommlXml: inner, latex };
    objects.push(obj);
    return obj;
  }

  function getParagraphSnapshot() {
    return computeParagraphSpans().map(span => ({
      text: text.slice(span.start, span.end),
      alignment: span.meta.format.Alignment,
      firstLineIndent: span.meta.format.FirstLineIndent,
      charIndent: span.meta.format.CharacterUnitFirstLineIndent,
      leftIndent: span.meta.format.LeftIndent,
      style: span.meta.format.Style,
      cellId: span.meta.cellId,
      start: span.start,
      end: span.end
    }));
  }

  return {
    app, doc, range, select, addMathType, addEmbedMathTypeField, addOmml,
    getText: () => text,
    getObjects: () => objects,
    getParagraphSnapshot
  };
}

function createController(host) {
  const alerts = [];
  const analyzeRequests = [];
  const clock = fakeClock();
  const context = vm.createContext({
    console,
    DOMParser,
    XMLSerializer,
    navigator: { platform: 'Linux x86_64' },
    setTimeout: clock.setTimeout,
    clearTimeout: clock.clearTimeout,
    alert(message) { alerts.push(String(message)); },
    wps: { Application: host.app }
  });
  loadEntry(context, path.resolve(__dirname, '../../addins/wps-docs'));
  context.wpsLog = () => {};
  context.reportClientError = () => {};
  context.ensureBridgeRunning = function (cb) { cb(); };
  context.ajaxPost = function (url, body, cb) {
    const req = JSON.parse(body);
    if (url.endsWith('/analyze/latex')) {
      analyzeRequests.push(req);
      const text = req.text || '';
      const tikzSpans = findTikzSpansFixture(text);
      const hasWindow = typeof req.selection_start_utf16 === 'number' && typeof req.selection_end_utf16 === 'number';
      const winStart = hasWindow ? req.selection_start_utf16 : 0;
      const winEnd = hasWindow ? req.selection_end_utf16 : text.length;
      if (hasWindow && (winStart > winEnd || winEnd > text.length)) {
        cb(400, JSON.stringify({ status: 'error', error: 'invalid window' }));
        return;
      }
      let matches = req.mode === 'bare_check' ? [] : scanLatexFixture(text);
      if (hasWindow) {
        matches = matches
          .filter(m => m.utf16_start >= winStart && m.utf16_end <= winEnd)
          .map(m => ({ ...m, utf16_start: m.utf16_start - winStart, utf16_end: m.utf16_end - winStart }));
      }
      let enclosing = null;
      if (req.mode === 'caret' && typeof req.caret_utf16 === 'number') {
        const idx = matches.findIndex(m => m.utf16_start <= req.caret_utf16 && req.caret_utf16 <= m.utf16_end);
        if (idx >= 0) enclosing = idx;
      }
      const slice = text.slice(winStart, winEnd);
      const overlapsTikz = hasWindow && winStart < winEnd && tikzSpans.some(([s, e]) => s < winEnd && winStart < e);
      const isBare = !overlapsTikz &&
        !slice.includes('\\begin{tikzpicture}') &&
        !slice.includes('\\end{tikzpicture}') &&
        /\\frac|\\sqrt|\\alpha/.test(slice.trim());
      cb(200, JSON.stringify({ status: 'ok', matches, enclosing_index: enclosing, is_bare_latex: isBare }));
      return;
    }
    function convertOne(item) {
      if (item.to === 'mathtype') {
        const escaped = String(item.data).replace(/"/g, '&quot;');
        return {
          ok: true,
          status: 200,
          result: MATHTYPE_PACKAGE_XML.replace('o:ole=""', 'o:ole="" data-latex="' + escaped + '"'),
          width_pt: 20,
          height_pt: 12,
          depth_pt: 2
        };
      }
      if (item.to === 'latex') {
        const mLatex = String(item.data).match(/data-latex="([^"]*)"/);
        const mOmml = String(item.data).match(/<m:t>([^<]*)<\/m:t>/);
        const extracted = (mLatex && mLatex[1]) || (mOmml && mOmml[1]) || 'x';
        return { ok: true, status: 200, result: extracted };
      }
      return { ok: false, status: 400, error: 'unsupported' };
    }
    if (url.endsWith('/convert/snippet')) {
      const res = convertOne(req);
      cb(res.status, JSON.stringify(res));
      return;
    }
    if (url.endsWith('/convert/snippets')) {
      const results = (req.items || []).map(item => ({ id: item.id, ...convertOne(item) }));
      cb(200, JSON.stringify({ status: 'ok', results }));
      return;
    }
    cb(404, JSON.stringify({ error: 'not found' }));
  };
  return { context, alerts, clock, analyzeRequests };
}

function flush(clock) {
  clock.advance(5000);
}

const tests = [];
function test(name, fn) { tests.push({ name, fn }); }

test('1. Standalone $$...$$ and \\[...\\] center equation, zero first-line indent, and trim spaces', () => {
  for (const raw of ['   $$x^2 + 1 = 0$$   \r', '\t\\[\\frac{a}{b}\\]  \r']) {
    const host = createParagraphHost([{
      text: raw,
      format: { Alignment: 0, FirstLineIndent: 36, CharacterUnitFirstLineIndent: 2 }
    }]);
    const { context, clock } = createController(host);
    host.select(host.range(5, 5));
    context.ToggleLatex();
    flush(clock);

    const paras = host.getParagraphSnapshot();
    assert.equal(paras.length, 1);
    assert.equal(paras[0].text, '\u0001\r');
    assert.equal(paras[0].alignment, 1);
    assert.equal(paras[0].firstLineIndent, 0);
    assert.equal(paras[0].charIndent, 0);
  }
});

test('2. Inline $...$ and \\(...\\) preserve inline placement and paragraph formatting', () => {
  for (const raw of ['Cho $x+1$ va \\(y+2\\).\r']) {
    const host = createParagraphHost([{
      text: raw,
      format: { Alignment: 0, FirstLineIndent: 36, CharacterUnitFirstLineIndent: 2 }
    }]);
    const { context, clock } = createController(host);
    host.select(host.range(0, raw.length));
    context.ToggleLatex();
    flush(clock);

    const paras = host.getParagraphSnapshot();
    assert.equal(paras.length, 1);
    assert.equal(paras[0].text, 'Cho \u0001 va \u0001.\r');
    assert.equal(paras[0].alignment, 0);
    assert.equal(paras[0].firstLineIndent, 36);
  }
});

test('3. Display formula mixed with prose splits into 3 paragraphs preserving prose alignment and indent', () => {
  const host = createParagraphHost([{
    text: 'Ta co $$x^2 + 1 = 0$$ suy ra\r',
    format: { Alignment: 3, FirstLineIndent: 36, CharacterUnitFirstLineIndent: 2, LeftIndent: 10 }
  }]);
  const { context, clock } = createController(host);
  host.select(host.range(10, 10));
  context.ToggleLatex();
  flush(clock);

  const paras = host.getParagraphSnapshot();
  assert.equal(paras.length, 3);
  assert.equal(paras[0].text, 'Ta co\r');
  assert.equal(paras[0].alignment, 3);
  assert.equal(paras[0].firstLineIndent, 36);
  assert.equal(paras[1].text, '\u0001\r');
  assert.equal(paras[1].alignment, 1);
  assert.equal(paras[1].firstLineIndent, 0);
  assert.equal(paras[1].charIndent, 0);
  assert.equal(paras[2].text, 'suy ra\r');
  assert.equal(paras[2].alignment, 3);
  assert.equal(paras[2].firstLineIndent, 36);
});

test('4. Display formula at start or end of prose creates no spurious blank paragraph', () => {
  const startHost = createParagraphHost([{ text: '$$a = b$$ suy ra\r', format: { Alignment: 0, FirstLineIndent: 24 } }]);
  const startCtl = createController(startHost);
  startHost.select(startHost.range(3, 3));
  startCtl.context.ToggleLatex();
  flush(startCtl.clock);
  assert.deepEqual(
    startHost.getParagraphSnapshot().map(p => [p.text, p.alignment]),
    [['\u0001\r', 1], ['suy ra\r', 0]]
  );

  const endHost = createParagraphHost([{ text: 'Ta co \\[a = b\\]\r', format: { Alignment: 0, FirstLineIndent: 24 } }]);
  const endCtl = createController(endHost);
  endHost.select(endHost.range(10, 10));
  endCtl.context.ToggleLatex();
  flush(endCtl.clock);
  assert.deepEqual(
    endHost.getParagraphSnapshot().map(p => [p.text, p.alignment]),
    [['Ta co\r', 0], ['\u0001\r', 1]]
  );
});

test('5. Batch mixed inline+display and adjacent display formulas split without blank lines or shifted offsets', () => {
  const mixedHost = createParagraphHost([{
    text: 'Cho $x>0$, ta co $$x^2=1$$ va \\[y=2\\]\r',
    format: { Alignment: 0, FirstLineIndent: 20 }
  }]);
  const mixedCtl = createController(mixedHost);
  mixedHost.select(mixedHost.range(0, mixedHost.getText().length));
  mixedCtl.context.ToggleLatex();
  flush(mixedCtl.clock);
  assert.deepEqual(
    mixedHost.getParagraphSnapshot().map(p => [p.text, p.alignment]),
    [['Cho \u0001, ta co\r', 0], ['\u0001\r', 1], ['va\r', 0], ['\u0001\r', 1]]
  );

  const adjHost = createParagraphHost([{ text: '$$a=1$$ $$b=2$$\r', format: { Alignment: 0 } }]);
  const adjCtl = createController(adjHost);
  adjHost.select(adjHost.range(0, adjHost.getText().length));
  adjCtl.context.ToggleLatex();
  flush(adjCtl.clock);
  assert.deepEqual(
    adjHost.getParagraphSnapshot().map(p => [p.text, p.alignment]),
    [['\u0001\r', 1], ['\u0001\r', 1]]
  );
});

test('6. Collapsed caret spans multi-paragraph $$...$$ block and stops at blank line or cell boundary', () => {
  const multiHost = createParagraphHost([
    { text: 'Intro\r' },
    { text: '\r' },
    { text: '$$\r' },
    { text: 'x + y = 1\r' },
    { text: '$$\r' },
    { text: '\r' },
    { text: 'Outro\r' }
  ]);
  const multiCtl = createController(multiHost);
  const middleOffset = multiHost.getText().indexOf('x + y = 1') + 3;
  multiHost.select(multiHost.range(middleOffset, middleOffset));
  multiCtl.context.ToggleLatex();
  flush(multiCtl.clock);

  const paras = multiHost.getParagraphSnapshot();
  assert.deepEqual(
    paras.map(p => [p.text, p.alignment]),
    [['Intro\r', 0], ['\r', 0], ['\u0001\r', 1], ['\r', 0], ['Outro\r', 0]]
  );

  const index = multiHost.getText().indexOf('\u0001');
  multiHost.select(multiHost.range(index, index + 1));
  multiCtl.context.ToggleLatex();
  flush(multiCtl.clock);
  assert.equal(multiHost.getText(), 'Intro\r\r$$\rx + y = 1\r$$\r\rOutro\r');

  // Clicked collapsed equation with LF-separated multiline source keeps breaks and normalizes LF to CR.
  const lfHost = createParagraphHost([{ text: '\u0001\r', format: { Alignment: 1 } }]);
  lfHost.addMathType(0, '\n\\begin{matrix}\n  x \\\\\n  y\n\\end{matrix}\n');
  const lfCtl = createController(lfHost);
  const clickedRange = lfHost.range(0, 0);
  lfHost.app.Selection = {
    get Start() { return 0; },
    get End() { return 0; },
    get Range() { return clickedRange; },
    get Text() { return ''; },
    get Font() { return clickedRange.Font; },
    get InlineShapes() { return lfHost.doc.InlineShapes; },
    get OMaths() { return clickedRange.OMaths; },
    get Fields() { return clickedRange.Fields; },
    get Paragraphs() { return clickedRange.Paragraphs; }
  };
  lfCtl.context.ToggleLatex();
  flush(lfCtl.clock);
  assert.equal(lfHost.getText(), '$$\r\\begin{matrix}\r  x \\\\\r  y\r\\end{matrix}\r$$\r');

  // Blank paragraph stops expansion so unclosed $$ is not matched across blank line.
  const blankHost = createParagraphHost([
    { text: '$$\r' },
    { text: '\r' },
    { text: 'x + y = 1\r' },
    { text: '$$\r' }
  ]);
  const blankCtl = createController(blankHost);
  const pos = blankHost.getText().indexOf('x + y = 1') + 2;
  blankHost.select(blankHost.range(pos, pos));
  blankCtl.context.ToggleLatex();
  flush(blankCtl.clock);
  assert.equal(blankHost.getObjects().length, 0);
});

test('7. Centerline classification for MathType (centered, MTDisplayEquation, EMBED field, left-aligned, mixed prose)', () => {
  // Centered standalone MathType -> $$...$$ staying centered
  const centeredHost = createParagraphHost([{ text: '\u0001\r', format: { Alignment: 1 } }]);
  centeredHost.addMathType(0, 'x^2+1');
  const centeredCtl = createController(centeredHost);
  centeredHost.select(centeredHost.range(0, 1));
  centeredCtl.context.ToggleLatex();
  flush(centeredCtl.clock);
  assert.equal(centeredHost.getText(), '$$x^2+1$$\r');
  assert.equal(centeredHost.getParagraphSnapshot()[0].alignment, 1);

  // MTDisplayEquation style standalone -> $$...$$ and centered
  const styleHost = createParagraphHost([{ text: '\u0001\r', format: { Alignment: 0, Style: 'MTDisplayEquation' } }]);
  styleHost.addMathType(0, 'a+b');
  const styleCtl = createController(styleHost);
  styleHost.select(styleHost.range(0, 1));
  styleCtl.context.ToggleLatex();
  flush(styleCtl.clock);
  assert.equal(styleHost.getText(), '$$a+b$$\r');
  assert.equal(styleHost.getParagraphSnapshot()[0].alignment, 1);

  // Standalone EMBED Equation.DSMT4 field on centered paragraph -> $$...$$ (field code not mistaken for prose)
  const embedHost = createParagraphHost([{ text: '\r', format: { Alignment: 1 } }]);
  const fld = embedHost.addEmbedMathTypeField(0, 'y=mx+b');
  const embedCtl = createController(embedHost);
  const shapeRange = embedHost.range(fld.shapeStart, fld.shapeEnd);
  assert.equal(embedCtl.context.isWriterCenterlineEquation(embedHost.doc, shapeRange, false), true);

  // Standalone left-aligned MathType -> $...$ (remains left-aligned)
  const leftHost = createParagraphHost([{ text: '\u0001\r', format: { Alignment: 0 } }]);
  leftHost.addMathType(0, 'x=1');
  const leftCtl = createController(leftHost);
  leftHost.select(leftHost.range(0, 1));
  leftCtl.context.ToggleLatex();
  flush(leftCtl.clock);
  assert.equal(leftHost.getText(), '$x=1$\r');
  assert.equal(leftHost.getParagraphSnapshot()[0].alignment, 0);

  // MathType mixed with prose on centered paragraph -> $...$
  const mixedHost = createParagraphHost([{ text: 'Gia tri \u0001\r', format: { Alignment: 1 } }]);
  mixedHost.addMathType(8, 'x=1');
  const mixedCtl = createController(mixedHost);
  mixedHost.select(mixedHost.range(0, mixedHost.getText().length));
  mixedCtl.context.ToggleLatex();
  flush(mixedCtl.clock);
  assert.equal(mixedHost.getText(), 'Gia tri $x=1$\r');
});

test('8. Display OMML and centered standalone inline OMML convert to $$...$$ and preserve centering in XML', () => {
  // Display OMML (oMathPara) in default left-aligned paragraph -> $$...$$ + centered
  const ommlHost = createParagraphHost([{ text: 'X\r', format: { Alignment: 0 } }]);
  ommlHost.addOmml(0, 1, 'a^2+b^2=c^2', true);
  const ommlCtl = createController(ommlHost);
  ommlHost.select(ommlHost.range(0, 2));
  ommlCtl.context.ToggleLatex();
  flush(ommlCtl.clock);
  assert.equal(ommlHost.getText(), '$$a^2+b^2=c^2$$\r');
  assert.equal(ommlHost.getParagraphSnapshot()[0].alignment, 1);

  // Standalone inline OMML on centered paragraph -> $$...$$ + stays centered
  const centeredInlineOmml = createParagraphHost([{ text: 'X\r', format: { Alignment: 1 } }]);
  centeredInlineOmml.addOmml(0, 1, 'E=mc^2', false);
  const centeredInlineCtl = createController(centeredInlineOmml);
  centeredInlineOmml.select(centeredInlineOmml.range(0, 2));
  centeredInlineCtl.context.ToggleLatex();
  flush(centeredInlineCtl.clock);
  assert.equal(centeredInlineOmml.getText(), '$$E=mc^2$$\r');
  assert.equal(centeredInlineOmml.getParagraphSnapshot()[0].alignment, 1);

  // ommlPackageToPlainText ignores inactive mc:Choice Requires="mtype" when checking standalone XML
  const dualXml = makeOmmlParagraphXml(
    '<mc:AlternateContent>' +
    '<mc:Choice Requires="mtype"><w:r><w:object/></w:r></mc:Choice>' +
    '<mc:Fallback><m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara></mc:Fallback>' +
    '</mc:AlternateContent>',
    '<w:pPr><w:ind w:firstLine="720" w:firstLineChars="200"/></w:pPr>'
  );
  const rewritten = ommlCtl.context.ommlPackageToPlainText(dualXml, 0, '$$x$$');
  assert.match(rewritten, /<w:jc\b[^>]*w:val="center"/);
  assert.match(rewritten, /w:firstLine="0"/);
  assert.match(rewritten, /w:firstLineChars="0"/);
});

test('9. Round-trip $$...$$ and \\[...\\] -> MathType -> $$...$$ preserves centering', () => {
  for (const input of ['$$x^2 + 1 = 0$$\r', '\\[x^2 + 1 = 0\\]\r']) {
    const host = createParagraphHost([{ text: input, format: { Alignment: 0, FirstLineIndent: 36 } }]);
    const { context, clock } = createController(host);
    host.select(host.range(4, 4));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getText(), '\u0001\r');
    assert.equal(host.getParagraphSnapshot()[0].alignment, 1);

    // Toggle back to LaTeX
    host.select(host.range(0, 1));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getText(), '$$x^2 + 1 = 0$$\r');
    assert.equal(host.getParagraphSnapshot()[0].alignment, 1);
  }
});

test('10. Table cell preservation and failed replacement rollback restore unsplit text and paragraph format', () => {
  // Table cell with prose + display formula preserves \r\u0007 marker and adjacent cell
  const tableHost = createParagraphHost([
    { text: 'Cell1 $$x=1$$ end\r\u0007', format: { Alignment: 0, FirstLineIndent: 18 }, cellId: 'c1' },
    { text: 'Cell2\r\u0007', format: { Alignment: 0 }, cellId: 'c2' }
  ]);
  const tableCtl = createController(tableHost);
  const pos = tableHost.getText().indexOf('x=1');
  tableHost.select(tableHost.range(pos, pos));
  tableCtl.context.ToggleLatex();
  flush(tableCtl.clock);

  const cellParas = tableHost.getParagraphSnapshot();
  assert.deepEqual(
    cellParas.map(p => [p.text, p.alignment, p.cellId]),
    [
      ['Cell1\r', 0, 'c1'],
      ['\u0001\r', 1, 'c1'],
      ['end\r\u0007', 0, 'c1'],
      ['Cell2\r\u0007', 0, 'c2']
    ]
  );

  // Failed InsertXML rolls back text, unsplit paragraph structure, and original paragraph format
  const failHost = createParagraphHost([{
    text: 'Ta co $$x=1$$ het\r',
    format: { Alignment: 3, FirstLineIndent: 36, CharacterUnitFirstLineIndent: 2 }
  }], { faults: { failInsertXmlAt: 1 } });
  const failCtl = createController(failHost);
  failHost.select(failHost.range(8, 8));
  failCtl.context.ToggleLatex();
  flush(failCtl.clock);

  const restored = failHost.getParagraphSnapshot();
  assert.equal(restored.length, 1);
  assert.equal(restored[0].text, 'Ta co $$x=1$$ het\r');
  assert.equal(restored[0].alignment, 3);
  assert.equal(restored[0].firstLineIndent, 36);
});

test('11. ToggleLatex protects complete tikzpicture blocks across Ctrl+A, partial/crossing selections, bare lines, and carets', () => {
  const storyParagraphs = [
    { text: 'Before $a$\r' },
    { text: '\\begin{tikzpicture}\r' },
    { text: '\r' },
    { text: '\\node at (0,0) {$x^2$};\r' },
    { text: '\\frac{1}{2}\r' },
    { text: '\\end{tikzpicture}\r' },
    { text: 'After $b$\r' }
  ];

  // 1. Ctrl+A converts only $a$ and $b$, leaving tikzpicture untouched.
  {
    const host = createParagraphHost(storyParagraphs);
    const { context, clock } = createController(host);
    const full = host.getText();
    host.select(host.range(0, full.length));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 2);
    assert.ok(host.getText().includes('\\begin{tikzpicture}\r\r\\node at (0,0) {$x^2$};\r\\frac{1}{2}\r\\end{tikzpicture}'));
  }

  // 2. Partial selection of delimited line inside tikzpicture passes window bounds and converts nothing.
  {
    const host = createParagraphHost(storyParagraphs);
    const { context, clock, analyzeRequests } = createController(host);
    const target = '\\node at (0,0) {$x^2$};';
    const start = host.getText().indexOf(target);
    host.select(host.range(start, start + target.length));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 0);
    assert.equal(analyzeRequests.length, 1);
    assert.equal(analyzeRequests[0].selection_start_utf16, start);
    assert.equal(analyzeRequests[0].selection_end_utf16, start + target.length);
    assert.ok(analyzeRequests[0].text.includes('\\begin{tikzpicture}'));
  }

  // 3. Partial selection of bare-looking line inside tikzpicture is rejected as bare LaTeX.
  {
    const host = createParagraphHost(storyParagraphs);
    const { context, clock, analyzeRequests } = createController(host);
    const target = '\\frac{1}{2}';
    const start = host.getText().indexOf(target);
    host.select(host.range(start, start + target.length));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 0);
    assert.equal(analyzeRequests.length, 1);
    assert.equal(analyzeRequests[0].mode, 'bare_check');
    assert.equal(analyzeRequests[0].selection_start_utf16, start);
    assert.equal(analyzeRequests[0].selection_end_utf16, start + target.length);
  }

  // 4. Crossing selection from outer $a$ into tikzpicture converts only $a$.
  {
    const host = createParagraphHost(storyParagraphs);
    const { context, clock } = createController(host);
    const start = host.getText().indexOf('$a$');
    const end = host.getText().indexOf('$x^2$') + 5;
    host.select(host.range(start, end));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 1);
    assert.ok(host.getText().startsWith('Before \u0001\r\\begin{tikzpicture}'));
    assert.ok(host.getText().includes('\\node at (0,0) {$x^2$};'));
  }

  // 5. Collapsed caret inside multiline tikzpicture (separated by blank line) sends window and converts nothing.
  {
    const host = createParagraphHost(storyParagraphs);
    const { context, clock, analyzeRequests } = createController(host);
    const caret = host.getText().indexOf('x^2');
    host.select(host.range(caret, caret));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 0);
    assert.equal(analyzeRequests.length, 1);
    assert.equal(analyzeRequests[0].mode, 'caret');
    assert.equal(typeof analyzeRequests[0].selection_start_utf16, 'number');
    assert.equal(typeof analyzeRequests[0].selection_end_utf16, 'number');
  }

  // 6. Fast path when story has no \begin{tikzpicture}: omits selection window bounds.
  {
    const host = createParagraphHost([{ text: 'Plain $x+1$ here\r' }]);
    const { context, clock, analyzeRequests } = createController(host);
    const start = host.getText().indexOf('$x+1$');
    host.select(host.range(start, start + 5));
    context.ToggleLatex();
    flush(clock);
    assert.equal(host.getObjects().length, 1);
    assert.equal(analyzeRequests.length, 1);
    assert.equal(analyzeRequests[0].selection_start_utf16, undefined);
    assert.equal(analyzeRequests[0].selection_end_utf16, undefined);
  }
});

let failed = 0;
for (const entry of tests) {
  try {
    entry.fn();
    console.log('ok - ' + entry.name);
  } catch (err) {
    failed += 1;
    console.error('FAIL - ' + entry.name);
    console.error(err);
  }
}
if (failed > 0) process.exit(1);
console.log(`Passed ${tests.length}/${tests.length} display toggle tests.`);
