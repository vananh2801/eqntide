const { plainTextDocument } = require('./helpers/plain_text_document');
const { failurePlan } = require('./helpers/failures');
const { loadEntry } = require('./entry_scripts');
// Install test-only XML DOM: npm ci --prefix tests/wps
// Run with: npm test --prefix tests/wps
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const { DOMParser, XMLSerializer } = require('@xmldom/xmldom');
const nsM = 'http://schemas.openxmlformats.org/officeDocument/2006/math';
const nsW = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
function controller() {
  const context = vm.createContext({ console, DOMParser, XMLSerializer, setTimeout: (callback, delay) => delay >= 900000 ? 0 : callback(), clearTimeout() {}, alert: message => { throw Error(message); } });
  loadEntry(context, path.join(__dirname, '../../addins/wps-docs'));
  context.wpsLog = () => {};
  return context;
}

function mockToggleProgress(c) {
  const pane = { Visible: false };
  const messages = [];
  c.URL = URL;
  c.location = { href: 'file:///EqnTide/index.html' };
  c.wps.CreateTaskPane = url => {
    assert.equal(url, 'file:///EqnTide/toggle-progress.html');
    return pane;
  };
  c.wps.PluginStorage = {
    setItem(_key, message) { messages.push(message); },
    removeItem() { messages.push(null); }
  };
  return { pane, messages };
}

function mockAnalyzeLatex(req) {
  const text = String((req && req.text) || '');
  const mode = (req && req.mode) || 'delimited';
  const maxLen = typeof (req && req.max_match_len) === 'number' ? req.max_match_len : 2000;
  const trimmed = text.trim();
  const isBeginEnv = trimmed.indexOf('\\begin') === 0 && /\\end\{[^}]+\}\s*$/.test(trimmed);
  let isBare = false;
  if (trimmed && trimmed.length <= 1000 && !/[\u0001\uFFFC\u0007\t]/.test(trimmed) &&
      (!/[\r\n\u000B]/.test(trimmed) || isBeginEnv)) {
    const markers = ['\\frac', '\\dfrac', '\\sqrt', '\\sum', '\\int', '\\alpha', '\\beta', '\\gamma', '\\times', '\\pm', '\\le', '\\ge', '\\ne'];
    if ((trimmed.startsWith('$') && trimmed.endsWith('$') && trimmed.replace(/\$/g, '').trim()) ||
        (trimmed.startsWith('\\[') && trimmed.endsWith('\\]') && trimmed.slice(2, -2).trim()) ||
        (trimmed.startsWith('\\(') && trimmed.endsWith('\\)') && trimmed.slice(2, -2).trim()) ||
        isBeginEnv || markers.some(marker => trimmed.includes(marker))) {
      isBare = true;
    } else if (trimmed.length <= 120 && trimmed.includes('=') && /[+\-^_]/.test(trimmed)) {
      const proseWords = trimmed.match(/[A-Za-z\u00C0-\u024F\u1E00-\u1EFF]{3,}/g);
      isBare = !proseWords || proseWords.length < 3;
    }
  }
  if (mode === 'bare_check') {
    return { status: 'ok', matches: [], enclosing_index: null, is_bare_latex: isBare };
  }
  const regex = /(\$\$[\s\S]*?\$\$)|(\\\[[\s\S]*?\\\])|(\\\([^\r\n\u0007\u000B]*?\\\))|(\$(?:\\[^\r\n]|[^\\$\r\n])+?\$)/g;
  const matches = [];
  let found;
  while ((found = regex.exec(text)) !== null) {
    const raw = found[0];
    let slashes = 0;
    let idx = found.index;
    while (idx > 0 && text.charAt(--idx) === '\\') slashes++;
    if (raw[0] === '$' && slashes % 2 === 1) {
      regex.lastIndex = found.index + 1;
      continue;
    }
    if (raw.length > maxLen || /[\u0001\uFFFC\u0007]/.test(raw) || /(?:\r\n|\r|\n)[ \t]*(?:\r\n|\r|\n)/.test(raw)) {
      continue;
    }
    let delimiter = '$';
    let inner = raw.slice(1, -1).trim();
    if (raw.startsWith('$$')) { delimiter = '$$'; inner = raw.slice(2, -2).trim(); }
    else if (raw.startsWith('\\[')) { delimiter = '\\['; inner = raw.slice(2, -2).trim(); }
    else if (raw.startsWith('\\(')) { delimiter = '\\('; inner = raw.slice(2, -2).trim(); }
    if (!inner) continue;
    matches.push({ utf16_start: found.index, utf16_end: found.index + raw.length, raw, latex: inner, delimiter });
  }
  let enclosing_index = null;
  if (typeof (req && req.caret_utf16) === 'number') {
    const caret = req.caret_utf16;
    const matchIdx = matches.findIndex(item => caret >= item.utf16_start && caret <= item.utf16_end);
    if (matchIdx >= 0) enclosing_index = matchIdx;
  }
  return { status: 'ok', matches, enclosing_index, is_bare_latex: isBare };
}

function makeBatchReply(req, convertItem) {
  const items = (req && Array.isArray(req.items)) ? req.items : [];
  let converted = 0;
  let skipped = 0;
  let errors = 0;
  const results = items.map((item, idx) => {
    const id = item.id !== undefined ? String(item.id) : String(idx);
    const reply = convertItem(item, idx, req);
    const status = reply.status || 200;
    if (status === 200) {
      converted++;
      return Object.assign({}, reply.body || {}, { id, ok: true, status: 200 });
    }
    if (status === 422) skipped++;
    else errors++;
    return { id, ok: false, status, error: (reply.body && reply.body.error) || reply.error || ('HTTP ' + status) };
  });
  return {
    status: 'ok',
    action_id: req && req.action_id,
    summary: { found: items.length, converted, skipped, errors },
    results
  };
}

function mockBridgeAjax(convertItem, extra = {}) {
  return (url, payload, callback) => {
    const pathName = url.replace('http://127.0.0.1:17890', '').split('?')[0];
    if (pathName === '/diagnostics/client-error' || pathName === '/log') {
      if (extra.onDiagnostic && pathName === '/diagnostics/client-error') {
        extra.onDiagnostic(JSON.parse(payload));
      }
      callback(200, JSON.stringify({ status: 'ok' }));
      return;
    }
    const req = payload ? JSON.parse(payload) : {};
    if (pathName === '/analyze/latex') {
      callback(200, JSON.stringify(mockAnalyzeLatex(req)));
      return;
    }
    if (pathName === '/convert/snippets') {
      if (extra.onBatch) return extra.onBatch(req, callback);
      callback(200, JSON.stringify(makeBatchReply(req, convertItem)));
      return;
    }
    if (pathName === '/convert/snippet') {
      if (extra.onSnippet) return extra.onSnippet(req, callback);
      const reply = convertItem(req, 0, req);
      callback(reply.status || 200, JSON.stringify(reply.body || {}));
      return;
    }
    if (extra.onOther) return extra.onOther(pathName, req, callback);
    callback(200, '{}');
  };
}

{
  const c = controller();
  const fragment = String.raw`0,25\text{\$}$`;
  const valid = String.raw`$0,25\text{\$}$`;
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: {} }));
  let analyzed = null;
  c.analyzeLatexRemote(fragment + '\r' + valid, { mode: 'delimited' }, (err, res) => {
    assert.equal(err, null);
    analyzed = res;
  });
  assert.equal(analyzed.matches.length, 1);
  assert.equal(analyzed.matches[0].raw, valid);
  let viewportPage = 9;
  let refreshes = 0;
  const zoom = { set Percentage(_value) { viewportPage = 1; } };
  const doc = { Repaginate() { viewportPage = 1; } };
  c.wps = { Application: {
    ActiveDocument: doc,
    ActiveWindow: { ActivePane: { View: { Zoom: zoom } } },
    ScreenRefresh() { refreshes++; }
  } };
  c.refreshToggleScreen({});
  c.refreshToggleScreen(doc);
  assert.equal(refreshes, 1);
  assert.equal(viewportPage, 9, 'refresh should not repaginate or reset the zoom');
}
// A partial toggle may repaint, but must leave document-wide screen and layout state alone.
{
  const c = controller();
  const timers = [];
  const calls = [];
  const doc = { Repaginate() { calls.push('repaginate'); } };
  const view = {
    set VerticalPercentScrolled(_value) { calls.push('scroll'); },
    ActivePane: { View: { Zoom: { set Percentage(_value) { calls.push('zoom'); } } } }
  };
  c.wps = { Application: {
    ActiveDocument: doc,
    ActiveWindow: view,
    get ScreenUpdating() { return true; },
    set ScreenUpdating(value) { calls.push(value); },
    ScreenRefresh() { calls.push('refresh'); }
  } };
  c.setTimeout = fn => timers.push(fn);
  c.refreshToggleScreen(doc);
  assert.deepEqual(calls, []);
  timers.shift()();
  assert.deepEqual(calls, ['refresh']);

  calls.length = 0;
  c.refreshToggleScreen(doc);
  c.wps.Application.ActiveDocument = {};
  timers.shift()();
  assert.deepEqual(calls, [], 'skip redraw if the user switched documents');
}
// Toggle must recognize bare \\dfrac as well as delimited formulas.
for (const source of [String.raw`\dfrac{1}{2}`, String.raw`$\dfrac{1}{2}$`, String.raw`\[\dfrac{1}{2}\]`]) {
  const c = controller();
  const selection = { StoryType: 1, Start: 10, End: 10 + source.length, Text: source };
  const text = ' '.repeat(10) + source;
  const doc = plainTextDocument({ Content: { End: text.length }, Range(start = 0, end = text.length) {
    return { StoryType: 1, Start: start, End: end, Font: { Size: 12 }, get Text() { return text.slice(this.Start, this.End); } };
  } });
  selection.Range = doc.Range(selection.Start, selection.End);
  let captured;
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = callback => callback();
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: {} }));
  c.batchLatexToMathType = (actualDoc, actualSelection, matches) => {
    assert.equal(actualDoc, doc);
    assert.equal(actualSelection.Start, selection.Start);
    assert.equal(actualSelection.End, selection.End);
    captured = matches;
  };
  c.ToggleLatex();
  assert.equal(captured.length, 1);
  assert.equal(captured[0].latex, String.raw`\dfrac{1}{2}`);
}

// Model WPS's observed behavior: packages create native equations; raw
// oMath/XML is literal text. Exercise extra breaks and existing paragraph marks.
for (const editing of [false, true]) {
for (const addedBreak of ['', '\r', '\n', '\r\n']) {
for (const addedSpace of ['', ' ']) {
for (const omathMode of ['normal', 'includes-break', 'unavailable', 'throws']) {
for (const suffix of [', after equation.\r', '\rNext paragraph.\r', ' , keep whitespace.\r', ' ', '\r', '']) {
  const c = controller();
  const original = 'Start ' + (editing ? '#' : '') + suffix;
  let text = original;
  let cursor;
  let received;
  let equation = null;
  const selection = { Font: { Position: -8 } };
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start, End: end, Font: {},
        get Text() { return text.slice(this.Start, this.End); },
        get OMaths() {
          if (omathMode === 'throws') throw Error('OMaths unavailable');
          if (omathMode === 'unavailable') return undefined;
          return { Count: equation && start < 8 ? 1 : 0, Item: () => equation };
        },
        Select() { cursor = this.Start; },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML(xml) {
          received = xml;
          const packageInput = xml.includes('<pkg:package');
          const replacement = packageInput ? 'EQ' + addedSpace + addedBreak : xml;
          text = text.slice(0, this.Start) + replacement + text.slice(this.End);
          this.End = this.Start + replacement.length;
          if (packageInput) equation = {
            Type: 0, Range: { StoryType: 1, Start: start, End: start + 2 + (omathMode === 'includes-break' ? addedBreak.length : 0), Font: { Position: -8 } }
          };
        }
      };
    }
  });
  selection.Range = doc.Range(6, editing ? 7 : 6);
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  if (editing) c.g_currentAction = { range: selection.Range, operation: "edit" };
  c.InsertFlatOpcToSelection = () => { throw Error('OMML must use its dedicated package handler'); };
  const omml = '<m:oMath xmlns:m="' + nsM + '"><m:r><m:t>x</m:t></m:r></m:oMath>';
  const flat_opc = '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"><w:p xmlns:w="' + nsW + '">' + omml + '</w:p></pkg:package>';
  c.HandleSessionResult({ status: 'ready', omml, flat_opc });
  assert.equal(received, flat_opc);
  assert.ok(equation, 'must insert a native equation, not literal XML');
  if (omathMode === 'normal' || omathMode === 'includes-break') {
    assert.equal(equation.Type, 1);
    assert.equal(equation.Range.Font.Position, 0);
  }
  assert.equal(cursor, 8);
  assert.equal(selection.Font.Position, 0);
  assert.equal(text, 'Start EQ' + suffix, 'preserve original suffix and paragraph marks');
}
}
}
}
}
// MathType must import the OLE+EMF package even if an emf_path is supplied.
for (const editing of [false, true]) {
for (const font of [12, 24, 30, 48, 72]) {
for (const [depth, position] of [[0, -0], [0.24, -0], [0.25, -0.5], [0.26, -0.5],
  [2.74, -2.5], [2.75, -3], [4.24, -4], [4.25, -4.5], [9.75, -10], [10.25, -10.5]]) {
for (const withPackagePosition of [false, true]) {
  const c = controller();
  const shapeFont = {};
  let positionWrites = 0;
  let hostPosition = position;
  if (withPackagePosition) Object.defineProperty(shapeFont, 'Position', {
    get() { return hostPosition; },
    set(value) { positionWrites++; hostPosition = Math.trunc(value); }
  });
  let text = 'abc' + (editing ? '#' : '') + ',suffix';
  let imported = null;
  const pic = { Range: { StoryType: 1, Start: 3, End: 4, Font: shapeFont } };
  const doc = plainTextDocument({ Range(start, end) {
    if (start === undefined) return { StoryType: 1, End: text.length };
    return { StoryType: 1, Start: start, End: end, Font: shapeFont,
      get Text() { return text.slice(start, end); },
      Delete() { text = text.slice(0, start) + text.slice(end); },
      InsertXML(xml) { imported = xml; text = text.slice(0, start) + '#\r' + text.slice(end); },
      InlineShapes: { Count: 1, Item: () => pic,
        AddPicture() { throw Error('must retain OLE, not insert only EMF'); } },
      Paragraphs: { Item: () => null }
    };
  } });
  const target = doc.Range(3, editing ? 4 : 3);
  const equationXml = '<o:OLEObject ProgID="Equation.DSMT4"/>';
  const packageXml = '<pkg:package>' + (withPackagePosition
    ? '<w:r><w:rPr><w:position w:val="' + (position * 2) + '"/></w:rPr><w:object>' + equationXml + '</w:object></w:r>'
    : equationXml) + '<pkg:binaryData>OLE+EMF</pkg:binaryData></pkg:package>';
  const result = c.insertMathTypeAtDocRange(doc, target,
    { result: packageXml, emf_path: '/test.emf', depth_pt: depth, font_pt: font }, false);
  assert.equal(result, pic);
  assert.equal(imported, packageXml);
  assert.equal(text, 'abc#,suffix');
  assert.equal(shapeFont.Position, position, 'Insert/Edit must match Word at half-point boundaries for every font size');
  assert.equal(positionWrites, 0, 'An imported XML position must bypass a host API that truncates half-points');
}
}
}
}
{
  const c = controller();
  let called = false;
  c.InsertMathTypeEquation = data => { called = true; assert.ok(data.flat_opc); return true; };
  c.InsertOmmlToSelection = () => { throw Error('must select MathType package even without emf_path'); };
  c.HandleSessionResult({ status: 'ready', flat_opc: '<o:OLEObject ProgID="Equation.DSMT4"/>', omml: '<m:oMath/>' });
  assert.ok(called);
}
console.log('WPS insertion regression tests passed');

// Use the user's saved XML: it contains a real $...$ run inside oMath,
// a separate spacer after x, and bookmarks immediately after the second math.
const documentXml = fs.readFileSync(path.join(__dirname, '../fixtures/bug_toggle_v1.xml'), 'utf8');
const source = '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
  documentXml.replace(/<\?xml[^?]*\?>/, '') + '</pkg:xmlData></pkg:part></pkg:package>';
const c = controller();
const converted = c.ommlPackageToPlainText(source, 1, '$\\frac{1}{2}x=3$');
const parsed = new DOMParser().parseFromString(converted, 'application/xml');
assert.equal(parsed.getElementsByTagNameNS(nsM, 'oMath').length, 1);
assert.equal(parsed.getElementsByTagNameNS(nsM, 't')[0].textContent, 'x');
const plain = Array.from(parsed.getElementsByTagNameNS(nsW, 't'));
assert.ok(plain.some(t => t.textContent === '$\\frac{1}{2}x=3$'));
assert.ok(plain.some(t => t.textContent === ' '), 'existing spaces must be preserved');
assert.equal(parsed.getElementsByTagNameNS(nsW, 'bookmarkStart').length, 1);
assert.equal(parsed.getElementsByTagNameNS(nsW, 'bookmarkEnd').length, 1);
assert.equal(parsed.getElementsByTagNameNS(nsW, 'p').length,
  new DOMParser().parseFromString(source, 'application/xml').getElementsByTagNameNS(nsW, 'p').length);

// Cursor and batch paths must import the enclosing paragraph, even when WPS's
// Remove API is a no-op. Direct Text assignment deliberately retains the math.
for (const branch of ['single', 'selected', 'batch']) {
  const c = controller();
  let mathPresent = true;
  let imported = false;
  let cursor;
  let storyText = 'abcdefghijklmnopqrst' + '1/2x=3'.padEnd(15, ' ') + '.\r';
  let currentXml = source;
  const equation = { Range: { StoryType: 1, Start: 20, End: 35 }, Remove() {} };
  const paragraph = { StoryType: 1, Start: 0, End: 37, WordOpenXML: source,
    OMaths: { Count: 2, Item: i => i === 2 ? equation : { Range: { StoryType: 1, Start: 4, End: 5 } } } };
  const doc = plainTextDocument({ get Content() { return { End: storyText.length }; },
    Range(start = 0, end = storyText.length) {
    return { StoryType: 1, Start: start, End: end, Font: {},
      get WordOpenXML() { return start === 0 ? currentXml : (mathPresent ? '<m:oMath/>' : '<w:r/>'); },
      OMaths: { Count: mathPresent && start >= 20 ? 1 : 0, Item: () => equation },
      Paragraphs: { Item: () => ({ Range: paragraph }) },
      get Text() { return storyText.slice(start, end); },
      set Text(value) { throw Error('must not assign Text inside OMML'); },
      InsertXML(xml) {
        assert.equal(start, 0); assert.equal(end, 36);
        const tree = new DOMParser().parseFromString(xml, 'application/xml');
        assert.equal(tree.getElementsByTagNameNS(nsM, 'oMath').length, 1);
        assert.ok(Array.from(tree.getElementsByTagNameNS(nsW, 't')).some(t => t.textContent === '$\\frac{1}{2}x=3$'));
        currentXml = xml;
        storyText = storyText.slice(0, 20) + '$\\frac{1}{2}x=3$' + storyText.slice(35);
        imported = true; mathPresent = false;
      },
      Select() { cursor = start; }
    };
  } });
  const selection = { StoryType: 1, Start: 21, End: 21, Font: {}, Collapse() {} };
  selection.Range = doc.Range(21, 21);
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = callback => callback();
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: '\\frac{1}{2}x=3' } }));
  const targets = [{ start: 20, end: 35, xml: '<m:oMath/>', isDisplay: false }];
  if (branch === 'single') {
    c.findEquationTarget = () => doc.Range(20, 35);
    c.ToggleLatex();
    assert.equal(cursor, 20 + '$\\frac{1}{2}x=3$'.length);
  } else if (branch === 'selected') {
    selection.Start = 20; selection.End = 35;
    selection.Range = doc.Range(20, 35);
    selection.Text = '1/2x=3';
    c.findAllEquationTargetsInRange = () => targets;
    c.ToggleLatex();
  } else {
    c.batchEquationToLatex(doc, selection, targets);
  }
  assert.ok(imported);
  assert.equal(mathPresent, false);
}
// Batch LaTeX toggle skips 422 unsupported formulas while still converting supported ones.
{
  const alerts = [];
  const c = controller();
  c.alert = msg => alerts.push(msg);
  let text = 'Before $\\enclose{verticalstrike}{x}$ middle $\\frac{1}{2}$ after';
  const replaced = [];
  const doc = plainTextDocument({
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return { StoryType: 1, Start: start, End: end, Font: {}, get Text() { return text.slice(this.Start, this.End); } };
    }
  });
  const selection = { StoryType: 1, Start: 0, End: text.length, Text: text, Range: doc.Range(0, text.length), Collapse() {} };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = callback => callback();
  c.insertMathTypeAtDocRange = (d, targetRange, convData) => {
    replaced.push({ start: targetRange.Start, end: targetRange.End, text: targetRange.Text, result: convData.result });
    return {};
  };
  c.ajaxPost = mockBridgeAjax(item => {
    if (item.data.includes('verticalstrike')) {
      return { status: 422, body: { status: 'error', error: 'Vertical strike is not supported in MathType' } };
    }
    return { status: 200, body: { result: '<pkg/>' } };
  });
  c.ToggleLatex();
  assert.equal(replaced.length, 1);
  assert.equal(replaced[0].text, '$\\frac{1}{2}$');
  assert.equal(alerts.length, 1);
  assert.match(alerts[0], /Found: 2[\s\S]*Converted: 1[\s\S]*Skipped \/ Errors: 1/);
}
console.log('WPS toggle tests using bug_toggle_v1 XML fixture passed');

{
const context = controller();
  const object = '<w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object>';
  const reset = '<w:r><w:rPr><w:position w:val="0"/></w:rPr><w:t>text</w:t></w:r>';
  assert.equal(context.hasMathTypePackagePosition(reset + '<w:r>' + object + '</w:r>'), false,
    'prose position must not suppress the equation fallback');
  assert.equal(context.hasMathTypePackagePosition('<w:r><w:rPr><w:sz w:val="26"/></w:rPr>' + object + '</w:r>' + reset), false);
  for (const position of [0, -39]) {
    const xml = '<w:r w:rsidR="1234"><w:rPr><w:rFonts w:ascii="Times New Roman"/>' +
      "<w:position w:val='" + position + "'/><w:sz w:val=\"26\"/></w:rPr>" + object + '</w:r>';
    assert.equal(context.hasMathTypePackagePosition(xml), true,
      'explicit zero and half-point positions on the object run must be preserved');
  }
}

// 1. EditEquation & ToggleLatex must preserve full multi-character OLE InlineShape ranges (e.g. [285..311])
//    instead of clamping them down to 1 character, while trimming any trailing CR/LF and keeping adjacent U+200C.
{
  const c = controller();
  const olePlaceholder = '<' + 'EMBED Equation.DSMT4____' + '>'; // 26 chars
  assert.equal(olePlaceholder.length, 26);
  let text = 'Prefix ' + olePlaceholder + '\u200c suffix\r';
  const oleStart = 'Prefix '.length;
  const oleEnd = oleStart + olePlaceholder.length;
  let capturedSessionReq = null;

  const oleRange = {
    StoryType: 1, Start: oleStart,
    End: oleEnd,
    Font: { Size: 12 },
    WordOpenXML: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>',
    Select() {}
  };
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Size: 12 },
        get Text() { return text.slice(this.Start, this.End); },
        get InlineShapes() {
          const hit = (start <= oleStart && end >= oleEnd)
            ? [{ Range: oleRange, OLEFormat: { ProgID: 'Equation.DSMT4' } }]
            : [];
          return { Count: hit.length, Item: idx => hit[idx - 1] };
        },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        Select() {}
      };
    }
  });
  const selection = {
    StoryType: 1, Start: oleStart,
    End: oleEnd,
    InlineShapes: { Count: 1, Item: () => ({ Range: oleRange, OLEFormat: { ProgID: 'Equation.DSMT4' } }) },
    Range: oleRange
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.LaunchDesktopEditor = () => {};
  c.WaitSession = () => {};
  c.ajaxPost = (url, body, cb) => {
    capturedSessionReq = JSON.parse(body);
    cb(200, JSON.stringify({ status: 'ok', session_id: 'sess-ole-26' }));
  };

  c.EditEquation();
  assert.equal(c.g_currentAction.range.Start, oleStart);
  assert.equal(c.g_currentAction.range.End, oleEnd + 1, 'must preserve full 26-char OLE field plus trailing U+200C');
  assert.ok(capturedSessionReq);

  // ToggleLatex on the same 26-char OLE InlineShape (both collapsed-cursor and selected)
  // must replace the entire field, leaving zero orphan chars.
  let toggleCursor = null;
  const toggleShapeRange = {
    StoryType: 1, Start: oleStart,
    End: oleEnd,
    WordOpenXML: oleRange.WordOpenXML,
    Select() {}
  };
  const docToggle = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Position: -5, Subscript: false, Superscript: false },
        WordOpenXML: oleRange.WordOpenXML,
        get Text() { return text.slice(this.Start, this.End); },
        set Text(v) { text = text.slice(0, this.Start) + v + text.slice(this.End); },
        get InlineShapes() {
          const hit = (start <= oleStart && end >= oleEnd) || (start === oleStart && end === oleStart + 1)
            ? [{ Range: toggleShapeRange }]
            : [];
          return { Count: hit.length, Item: idx => hit[idx - 1] };
        },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        Select() { toggleCursor = this.Start; }
      };
    }
  });
  c.wps = {
    Application: {
      ActiveDocument: docToggle,
      Selection: {
        StoryType: 1, Start: oleStart,
        End: oleStart,
        InlineShapes: { Count: 1, Item: () => ({ Range: toggleShapeRange }) },
        Range: docToggle.Range(oleStart, oleStart),
        Collapse() {},
        Font: { Position: -5, Subscript: false, Superscript: false }
      }
    }
  };
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: '\\frac{\\pi}{3}' } }));
  c.ToggleLatex();
  assert.equal(text, 'Prefix $\\frac{\\pi}{3}$ suffix\r');
  assert.equal(toggleCursor, oleStart + '$\\frac{\\pi}{3}$'.length);
}

// 2. insertMathTypeAtDocRange + HandleSessionResult handle:
//    - replacing a 26-char OLE range at document end
//    - empty range.InlineShapes falling back to doc.InlineShapes
//    - +1 start offset tolerance
for (const atDocEnd of [false, true]) {
  const c = controller();
  const oldOle = '<' + 'OLD_EMBED_EQUATION_26CHR' + '>';
  const newOle = '<' + 'NEW_EMBED_EQUATION_26CHR' + '>';
  const suffix = atDocEnd ? '' : ' tail.\r';
  let text = 'Start ' + oldOle + '\u200c' + suffix;
  const editStart = 'Start '.length;
  const editEnd = editStart + oldOle.length + 1;
  const shapeFont = {};
  const pic = { Range: { StoryType: 1, Start: editStart + 1, End: editStart + 1 + newOle.length, Font: shapeFont } };
  let insertedAt = null;
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    // range.InlineShapes is intentionally empty; only doc.InlineShapes exposes the new shape at +1 offset.
    get InlineShapes() { return { Count: 1, Item: () => pic }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: (start >= pic.Range.Start && end <= pic.Range.End) ? shapeFont : { Position: 0 },
        get Text() { return text.slice(this.Start, this.End); },
        InlineShapes: { Count: 0, Item: () => null },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: text.length } }) },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML(xml) {
          assert.match(xml, /<w:sz w:val="144"\s*\/>/, 'imported object must persist 72pt for caret re-entry');
          assert.match(xml, /<w:position w:val="-8"\s*\/>/, 'retain the shared Word XML position');
          insertedAt = this.Start;
          const payload = ' ' + newOle + '\r';
          text = text.slice(0, this.Start) + payload + text.slice(this.End);
        },
        Select() {
          c.wps.Application.Selection.Start = this.End;
          c.wps.Application.Selection.End = this.End;
          c.wps.Application.Selection.Font = { Size: 13 };
        }
      };
    }
  });
  c.wps = { Application: { ActiveDocument: doc,
    Selection: { StoryType: 1, Start: editStart, End: editStart, Font: { Size: 72, Name: 'Arial' } } } };
  const continuation = c.beginContinuationSession(doc.Range(editStart, editStart), false);
  continuation.range = doc.Range(editStart, editEnd);
  continuation.operation = "edit";
  continuation.sourceSnapshot = c.captureWriterSource(continuation.range, doc);
  const packageXml = '<pkg:package><w:r><w:rPr><w:position w:val="-8"/></w:rPr><w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r></pkg:package>';
  c.HandleSessionResult({ status: 'ready', flat_opc: packageXml, width_pt: 24, height_pt: 14, depth_pt: 4, font_pt: 24 }, continuation);
  assert.equal(c.wps.Application.Selection.Font.Size, 72);
  assert.equal(insertedAt, editStart);
  assert.equal(text, 'Start  ' + newOle + suffix);
  assert.equal(shapeFont.Position, undefined, 'the existing XML position must not be reassigned through the host API');
  assert.equal(pic.Width, 24);
  assert.equal(pic.Height, 14);
}

// 4. Separate InsertXML success with unexposed InlineShape (logs warning, no fatal alert)
//    from genuine InsertXML error (logs error and alerts with reason).
{
  const alerts = [];
  const logs = [];
  const c = vm.createContext({
    console,
    DOMParser,
    XMLSerializer,
    alert: msg => alerts.push(msg)
  });
  loadEntry(c, path.join(__dirname, '../../addins/wps-docs'));
  c.wpsLog = msg => logs.push(msg);

  let text = 'A B';
  const docNoShape = plainTextDocument({
    get Content() { return { End: text.length }; },
    InlineShapes: { Count: 0, Item: () => null },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: {},
        get Text() { return text.slice(this.Start, this.End); },
        InlineShapes: { Count: 0, Item: () => null },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML() { text = text.slice(0, this.Start) + 'EQ' + text.slice(this.End); },
        Select() {}
      };
    }
  });
  c.wps = { Application: { ActiveDocument: docNoShape, Selection: { Range: docNoShape.Range(2, 2), Collapse() {}, Font: {} } } };
  c.HandleSessionResult({
    status: 'ready',
    flat_opc: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>'
  });
  assert.equal(alerts.length, 0, 'successful InsertXML without exposed InlineShape must not raise fatal alert');
  assert.ok(logs.some(m => m.includes('no matching InlineShape was exposed')));
  assert.equal(text, 'A EQB');

  // Genuine InsertXML exception must log error and alert with concrete message.
  const docThrows = plainTextDocument({
    get Content() { return { End: 3 }; },
    Range(start, end) {
      return {
        StoryType: 1, Start: start || 0,
        End: end || 0,
        get Text() { return ''; },
        InsertXML() { throw new Error('COM InsertXML rejected package'); }
      };
    }
  });
  c.wps = { Application: { ActiveDocument: docThrows, Selection: { Range: docThrows.Range(0, 0) } } };
  c.HandleSessionResult({
    status: 'ready',
    flat_opc: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>'
  });
  assert.equal(alerts.length, 1);
  assert.ok(alerts[0].includes('COM InsertXML rejected package'));
  assert.ok(logs.some(m => m.includes('COM InsertXML rejected package')));
}

// A caret beside an object is not a selection, even if its XML includes that object.
for (const markup of ['<w:drawing/>', '<o:OLEObject ProgID="Equation.DSMT4"/>']) {
  for (const position of [4, 5]) {
    const c = controller();
    const range = { StoryType: 1, Start: 4, End: 5, WordOpenXML: markup };
    const shapes = { Count: 1, Item: () => ({ Range: range }) };
    const selection = {
      StoryType: 1, Start: position, End: position, WordOpenXML: markup,
      Range: { StoryType: 1, Start: position, End: position, WordOpenXML: markup },
      Words: { Count: 1, Item: () => ({ InlineShapes: shapes }) },
    };
    const doc = { Content: { End: 10 }, Range: (start, end) => ({ StoryType: 1, Start: start, End: end, Text: ' '.repeat(Math.max(0, end - start)), InlineShapes: start <= 4 && end >= 5 ? shapes : { Count: 0 } }) };
    c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
    c.ensureBridgeRunning = cb => cb();
    c.ajaxPost = mockBridgeAjax(() => assert.fail('an adjacent object must not trigger conversion'));
    const alerts = [];
    c.alert = message => alerts.push(message);
    c.ToggleLatex();
    assert.match(alerts[0], /Place the cursor inside a delimited LaTeX formula or select an equation/);
  }
}

// 5. Batch ToggleLatex must strip extra trailing breaks after shapeEnd even when an adjacent
//    inserted OLE shape causes the 32-char suffix comparison to mismatch.
{
  const alerts = [];
  const c = controller();
  c.alert = msg => alerts.push(msg);
  let text = 'Cho $a=1$ và $b=2$ xong.\r';
  const shapes = [];
  let docEndBias = 0; // Simulates WPS field/end drift causing pre-pic suffix check to miss.
  const doc = plainTextDocument({
    get Content() { return { End: text.length + docEndBias }; },
    get InlineShapes() { return { Count: shapes.length, Item: idx => shapes[idx - 1] }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length + docEndBias };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Size: 72, Position: 0 },
        get Text() { return text.slice(this.Start, this.End); },
        InlineShapes: { Count: 0, Item: () => null },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: text.length } }) },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML() {
          const ole = '<' + 'OLE_26_CHARS_PLACEHOLDER' + '>';
          assert.equal(ole.length, 26);
          selection.Start = this.Start + ole.length;
          selection.End = selection.Start;
          selection.Font = { Size: 13 };
          docEndBias = 1; // Causes insertedEnd to overshoot suffix match on pre-pic check.
          text = text.slice(0, this.Start) + ole + '\r' + text.slice(this.End);
          shapes.push({ Range: { StoryType: 1, Start: this.Start, End: this.Start + 26, Font: {} } });
        },
        Select() {}
      };
    }
  });
  const selection = {
    StoryType: 1, Start: 0,
    End: text.length - 1,
    get Text() { return text.slice(this.Start, this.End); },
    Range: doc.Range(0, text.length - 1),
    Collapse() {},
    Font: {}
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  const pkg = '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>';
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: pkg } }));
  c.ToggleLatex();
  const ole = '<' + 'OLE_26_CHARS_PLACEHOLDER' + '>';
  assert.equal(selection.Font.Size, 72, 'batch Toggle TeX must restore source size at collapsed caret');
  assert.equal(text, 'Cho ' + ole + ' và ' + ole + ' xong.\r', 'no extra newline after 1st or 2nd formula');
}

// 6. Collapsed cursor ToggleLatex inside $...$ after a 26-char OLE object (whose .Text is only 1 char '#')
//    must resolve the exact $...$ under the cursor rather than shifting by +25 chars.
{
  const c = controller();
  const ole26 = '<' + 'OLE_26_CHARS_PLACEHOLDER' + '>';
  // Document positions have 26 chars for the OLE object, while paragraph .Text represents it as 1 char '#'.
  const docText = 'Eq ' + ole26 + ' and $\\frac{3\\pi}{4}$ plus $\\frac{5\\pi}{4}$.\r';
  const paraVisibleText = 'Eq # and $\\frac{3\\pi}{4}$ plus $\\frac{5\\pi}{4}$.\r';
  const targetStart = docText.indexOf('$\\frac{3\\pi}{4}$');
  const targetEnd = targetStart + '$\\frac{3\\pi}{4}$'.length;
  const curPos = targetStart + 5; // inside $\frac{3\pi}{4}$
  function sliceToParaText(start, end) {
    const raw = docText.slice(start, end);
    return raw.replace(ole26, '#');
  }
  let convertedLatex = null;
  let insertedRange = null;
  const doc = plainTextDocument({
    get Content() { return { End: docText.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: docText.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Size: 12 },
        get Text() { return sliceToParaText(this.Start, this.End); },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: docText.length, Text: paraVisibleText } }) },
        InlineShapes: { Count: 0, Item: () => null },
        OMaths: { Count: 0 }
      };
    }
  });
  const selection = {
    StoryType: 1, Start: curPos,
    End: curPos,
    Paragraphs: {
      Item: () => ({
        Range: { StoryType: 1, Start: 0, End: docText.length, Text: paraVisibleText }
      })
    },
    Range: doc.Range(curPos, curPos)
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.insertMathTypeAtDocRange = (d, rng) => {
    insertedRange = { start: rng.Start, end: rng.End, text: docText.slice(rng.Start, rng.End) };
    return {};
  };
  c.ajaxPost = mockBridgeAjax(item => {
    convertedLatex = item.data;
    return { status: 200, body: { result: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>' } };
  });
  c.ToggleLatex();
  assert.equal(convertedLatex, '\\frac{3\\pi}{4}');
  assert.deepEqual(insertedRange, { start: targetStart, end: targetEnd, text: '$\\frac{3\\pi}{4}$' });
}
console.log('WPS MathType OLE range, fallback, and error-diagnostic tests passed');

// 7. Highlighted range with mixed formatting (Windows WPS Font.Size = 9999999 / wdUndefined)
//    must clamp font_pt to a valid size instead of sending 9999999 and getting HTTP 400.
{
  const alerts = [];
  const c = controller();
  c.alert = msg => alerts.push(msg);
  let text = 'Cho $a=1$ và $b=2$ xong.\r';
  const sentFonts = [];
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Size: 9999999 },
        get Text() { return text.slice(this.Start, this.End); },
        InlineShapes: { Count: 0, Item: () => null },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: text.length } }) },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML() { text = text.slice(0, this.Start) + 'M' + text.slice(this.End); },
        Select() {}
      };
    }
  });
  const selection = {
    StoryType: 1, Start: 0,
    End: text.length - 1,
    get Text() { return text.slice(this.Start, this.End); },
    Range: { StoryType: 1, Start: 0, End: text.length - 1, Font: { Size: 9999999 } },
    Font: { Size: 9999999 },
    Collapse() {}
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.ajaxPost = mockBridgeAjax(item => {
    sentFonts.push(item.font_pt);
    assert.ok(item.font_pt >= 1 && item.font_pt <= 200, 'font_pt must never be wdUndefined 9999999');
    return { status: 200, body: { result: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>' } };
  });
  c.ToggleLatex();
  assert.deepEqual(sentFonts, [12, 12]);
  assert.equal(text, 'Cho M và M xong.\r');
}

// 9. Large multi-page ToggleLatex batch must bound concurrent HTTP requests (<= 8, avoiding bridge 503),
//    yield DOM replacements across chunks via setTimeout, and use cumShift so OLE offsets stay O(1).
for (const { platform, language } of ['Linux x86_64', 'Win32'].flatMap(platform =>
  ['en', 'vi', 'ru'].map(language => ({ platform, language })))) {
  const phase = { en: 'Inserting', vi: 'Đang chèn công thức', ru: 'Вставка формул' }[language];
  const timers = [];
  const alerts = [];
  const c = vm.createContext({
    console,
    DOMParser,
    XMLSerializer,
    navigator: { platform },
    setTimeout(fn) { timers.push(fn); return timers.length; },
    alert: msg => alerts.push(msg)
  });
  loadEntry(c, path.join(__dirname, '../../addins/wps-docs'));
  c.wpsLog = () => {};

  c.window = { EQNTIDE_UI_LANGUAGE: language };

  const ole26 = '<' + 'OLE_26_CHARS_PLACEHOLDER' + '>';
  const formulaCount = 35;
  let docText = 'Start ' + ole26 + ' ';
  let visibleText = 'Start # ';
  for (let i = 0; i < formulaCount; i++) {
    const f = `$x_${i}$`;
    docText += f + ' ';
    visibleText += f + ' ';
  }

  let rangeCalls = 0;
  const imported = [];
  let now = 0;
  c.batchNow = () => { now += 30; return now; };
  function visibleSlice(s, e) {
    return docText.slice(s, e).replace(ole26, '#');
  }
  const doc = plainTextDocument({
    get Content() { return { End: docText.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: docText.length };
      return {
        StoryType: 1, Start: start,
        End: end,
        Font: { Size: 12 },
        get Text() { rangeCalls++; return visibleSlice(this.Start, this.End); },
        InlineShapes: { Count: 0, Item: () => null },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: docText.length } }) },
        Delete() { assert.fail('verified LaTeX should be replaced directly'); },
        InsertXML() {
          imported.push(this.Text);
          docText = docText.slice(0, this.Start) + 'M' + docText.slice(this.End);
        },
        Select() {}
      };
    }
  });
  let collapses = 0;
  const selection = {
    StoryType: 1, Start: 0,
    End: docText.length,
    get Text() { return visibleText; },
    Range: { StoryType: 1, Start: 0, End: docText.length, Font: { Size: 12 } },
    Collapse() { collapses++; }
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  const { pane, messages } = mockToggleProgress(c);
  c.ensureBridgeRunning = cb => cb();

  const pending = [];
  const batchRequests = [];
  c.ajaxPost = mockBridgeAjax(
    () => ({ status: 200, body: { result: '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>' } }),
    {
      onBatch(req, cb) {
        batchRequests.push(req);
        pending.push({ req, cb });
      }
    }
  );

  c.ToggleLatex();
  assert.equal(pane.DockPosition, 3);
  assert.equal(pane.Visible, true);
  c.ToggleLatex();
  assert.ok(rangeCalls < 200, `cumShift + chunked scan must avoid O(N^2) COM calls (got ${rangeCalls})`);
  assert.equal(pending.length, 1, 'must dispatch one bounded batch chunk at a time');
  assert.equal(batchRequests[0].items.length, 8, 'first chunk must be capped at 8 items');
  assert.equal(batchRequests[0].source_app, 'wps_writer');
  assert.equal(batchRequests[0].operation, 'toggle_tex');
  const firstActionId = batchRequests[0].action_id;
  assert.ok(firstActionId);
  const pkg = '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>';
  const firstBatch = pending.shift();
  firstBatch.cb(200, JSON.stringify(makeBatchReply(firstBatch.req, () => ({ status: 200, body: { result: pkg } }))));
  assert.equal(imported.length, 8, 'first 8-item chunk applies cleanly in one DOM slice');
  assert.equal(imported[0], '$x_34$');
  assert.equal(batchRequests.length, 1, 'second chunk waits until first chunk DOM replacement completes');
  c.ToggleLatex();
  assert.equal(batchRequests.length, 1, 'a second toggle cannot start while the first batch is active');
  while (pending.length || timers.length) {
    while (pending.length) {
      const next = pending.shift();
      next.cb(200, JSON.stringify(makeBatchReply(next.req, () => ({ status: 200, body: { result: pkg } }))));
    }
    if (timers.length) timers.shift()();
  }
  assert.equal(batchRequests.length, 5, '35 items split into four 8-item chunks + 3');
  assert.equal(batchRequests[4].items.length, 3);
  assert.equal(batchRequests[4].action_id, firstActionId, 'all chunks of one click share one action_id');
  assert.ok(!docText.includes('$x_'), 'all 35 formulas must be converted');
  assert.deepEqual(imported, Array.from({ length: formulaCount }, (_, i) => `$x_${formulaCount - 1 - i}$`));
  assert.equal(collapses, 0, 'LaTeX batch must leave the selection alone');
  assert.equal(c.g_latexBatchActive, false);
  assert.equal(pane.Visible, false);
  assert.equal(messages[0], phase + ' (0 / 35)…');
  assert.ok(messages.some(message => message && message.startsWith(phase + ' (8 / 35)')));
  assert.ok(messages.filter(Boolean).every(message => message.startsWith(phase + ' (')));
  assert.equal(messages.at(-1), null);
  assert.ok(alerts.every(message => message === c.EQNTIDE_I18N_CATALOG[language]['dialog.action_busy']));
  assert.equal(alerts.length, 2, "only the two busy notices are emitted");
}
console.log('WPS large-batch bounded concurrency, chunked DOM, and cumShift tests passed');

// A WPS OLE object can export its embedding through its full shape range only.
{
  const c = controller();
  const ole = '<o:OLEObject ProgID="Equation.DSMT4"/>';
  const shape = { AlternativeText: 'EqnTide equation', Range: { StoryType: 1, Start: 4, End: 28, WordOpenXML: ole } };
  const selection = { Range: { StoryType: 1, InlineShapes: { Count: 1, Item: () => shape } } };
  const doc = { Range: (start = 0, end = 28) => ({ StoryType: 1, Start: start, End: end, WordOpenXML: '', Text: '' }) };
  const replacements = [];
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  const targets = c.findAllEquationTargetsInRange(selection.Range, doc);
  assert.equal(targets[0].end, 5, 'replacement remains limited to the object marker');
  c.ajaxPost = mockBridgeAjax(item => {
    assert.equal(item.data, ole);
    return { status: 200, body: { result: 'x^2' } };
  });
  c.replaceEquationWithLatex = (_doc, start, end, text, _isOmml, source) => replacements.push([start, end, text, source]);
  c.batchEquationToLatex(doc, selection, targets);
  assert.deepEqual(replacements, [[4, 28, '$x^2$', shape.Range]]);
}

// Re-export can rename parts and wrap base64 without changing an OLE equation.
{
  const c = controller();
  const packageXml = (name, data) => '<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
    '<pkg:part pkg:name="/word/embeddings/' + name + '.bin"><pkg:binaryData>' + data +
    '</pkg:binaryData></pkg:part></pkg:package>';
  const before = packageXml('oleObject1', 'ABCDEF==');
  assert.equal(c.toggleSourceSignature(before, false), c.toggleSourceSignature(packageXml('oleObject9', 'ABC\r\nDEF=='), false));
  assert.notEqual(c.toggleSourceSignature(before, false), c.toggleSourceSignature(packageXml('oleObject9', 'ABCDZZ=='), false));
}

// Replacing an OMML paragraph can invalidate COM wrappers for other equations in it.
{
  const c = controller();
  const oldObjects = [];
  const written = [];
  const alerts = [];
  let generation = 0;
  const nativeXml = (start, revision) =>
    '<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r w:rsidR="' + revision +
    '"><m:t>' + start + '</m:t></m:r></m:oMath></w:p>';
  const liveObject = start => ({
    get Range() { return { StoryType: 1, Start: start, End: start + 2, WordOpenXML: nativeXml(start, generation) }; }
  });
  for (const start of [2, 6]) {
    oldObjects.push({ get Range() {
      if (generation) throw Error('stale WPS COM wrapper');
      return liveObject(start).Range;
    } });
  }
  const doc = plainTextDocument({ Range(start, end) {
    return { StoryType: 1, Start: start, End: end, Text: '', OMaths: { Count: 1, Item: () => liveObject(start) } };
  } });
  const selection = { Range: { StoryType: 1, OMaths: { Count: 2, Item: index => oldObjects[index - 1] } } };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ajaxPost = mockBridgeAjax((_item, idx) => ({ status: 200, body: { result: idx === 0 ? 'y' : 'x' } }));
  c.replaceEquationWithLatex = (_doc, start) => { written.push(start); generation++; };
  c.alert = message => alerts.push(message);
  c.batchEquationToLatex(doc, selection, c.findAllEquationTargetsInRange(selection.Range, doc));
  assert.deepEqual(written, [6, 2]);
  assert.deepEqual(alerts, []);
}

// Equation-to-LaTeX extracts XML lazily per chunk and writes in reverse order without retaining XML.
{
  const c = controller();
  const pending = [];
  const written = [];
  const reads = [];
  const targets = Array.from({ length: 35 }, (_, start) => ({ start, end: start + 1, isOmml: false }));
  const doc = plainTextDocument({ Range(start) {
    return { StoryType: 1,
      get WordOpenXML() { reads.push(start); return '<m:oMath>' + start + '</m:oMath>'; },
      Text: '',
    };
  } });
  let collapses = 0;
  const selection = { StoryType: 1, Start: 0, End: 35, Collapse() { collapses++; } };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.alert = () => {};
  c.replaceEquationWithLatex = (_doc, start) => written.push(start);
  c.ajaxPost = mockBridgeAjax(
    () => ({ status: 200, body: { result: 'x' } }),
    {
      onBatch(req, cb) { pending.push({ req, cb }); }
    }
  );
  c.batchEquationToLatex(doc, selection, targets);
  // First chunk reads only the top 8 targets lazily before sending.
  assert.equal(reads.length, 8);
  assert.equal(reads[0], 34);
  assert.equal(reads[7], 27);
  assert.equal(pending.length, 1);
  while (pending.length) {
    const next = pending.shift();
    next.cb(200, JSON.stringify(makeBatchReply(next.req, () => ({ status: 200, body: { result: 'x' } }))));
  }
  assert.deepEqual(written, Array.from({ length: 35 }, (_, index) => 34 - index));
  assert.equal(collapses, 0, 'equation batch must leave the selection alone');
  assert.ok(targets.every(target => !('xml' in target) && !('latex' in target)));
}

// A same-length user edit stops the active batch without replacing invalidated targets.
{
  const c = controller();
  const callbacks = [];
  const alerts = [];
  let text = '$x$ $y$ $z$';
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      return { StoryType: 1, get Text() { return text.slice(start, end); }, Font: { Size: 12 },
        InsertXML() { assert.fail('an invalidated target must never be replaced'); } };
    }
  });
  const selection = { StoryType: 1, Start: 0, End: text.length, Text: text, Range: doc.Range(0, text.length) };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  const { pane } = mockToggleProgress(c);
  c.ensureBridgeRunning = done => done();
  c.ajaxPost = mockBridgeAjax(
    () => ({ status: 200, body: { result: 'unused' } }),
    {
      onBatch(req, done) { callbacks.push({ req, done }); }
    }
  );
  c.alert = message => alerts.push(message);
  c.ToggleLatex();
  text = text.replace('$z$', '$w$');
  c.onDocumentChange();
  callbacks[0].done(200, JSON.stringify(makeBatchReply(callbacks[0].req, () => ({ status: 200, body: { result: 'unused' } }))));
  assert.equal(pane.Visible, false);
  assert.equal(c.g_latexBatchActive, false);
  assert.equal(text, '$x$ $y$ $w$');
  assert.match(alerts[0], /Converted: 0.*document changed/s);
}

// A partial Linux selection must import at a caret and preserve neighboring OLE markers.
for (const hostBehavior of ['insert', 'no-op import', 'no-op delete']) {
  const c = controller();
  c.navigator = { platform: 'Linux x86_64' };
  const original = 'OLE# $x$ and $y$ #OLE';
  let text = original;
  const alerts = [];
  const imports = [];
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      return {
        StoryType: 1, Start: start, End: end, Font: { Size: 12 },
        get Text() { return text.slice(start, end); },
        set Text(value) { text = text.slice(0, start) + value + text.slice(end); },
        Delete() {
          if (hostBehavior !== 'no-op delete') text = text.slice(0, start) + text.slice(end);
        },
        InsertXML() {
          imports.push([start, end]);
          if (hostBehavior === 'insert') text = text.slice(0, start) + 'M' + text.slice(end);
        }
      };
    }
  });
  const start = original.indexOf('$x$');
  const end = original.indexOf('$y$') + 3;
  const selection = { StoryType: 1, Start: start, End: end, Text: original.slice(start, end), Range: doc.Range(start, end) };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.alert = message => alerts.push(message);
  c.ensureBridgeRunning = ready => ready();
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: '<o:OLEObject ProgID="Equation.DSMT4"/>' } }));
  c.ToggleLatex();
  if (hostBehavior === 'insert') {
    assert.equal(text, 'OLE# M and M #OLE');
    assert.deepEqual(alerts, []);
  } else {
    assert.equal(text, original);
    assert.match(alerts[0], /Converted: 0/);
  }
  assert.equal(imports.length, hostBehavior === 'no-op delete' ? 0 : 2);
  assert.ok(imports.every(([from, to]) => from === to));
}

// A failed direct import can be skipped only while the original range is intact or restored.
for (const failure of ['unchanged', 'deleted', 'unrestorable', 'noop']) {
  const c = controller();
  const alerts = [];
  const imports = [];
  const source = '$a$ $b$ $c$ $d$';
  let text = source;
  c.navigator = { platform: 'Linux x86_64' };
  c.alert = msg => alerts.push(msg);
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Range(start, end) {
      return {
        StoryType: 1, Start: start, End: end,
        get Text() { return text.slice(start, end); },
        set Text(value) {
          assert.equal(failure, 'deleted');
          assert.equal(start, end);
          text = text.slice(0, start) + value + text.slice(end);
        },
        InsertXML() {
          const target = this.Text;
          imports.push(target);
          if (target === '$c$') {
            if (failure === 'noop') return;
            if (failure !== 'unchanged') {
              text = text.slice(0, start) + (failure === 'unrestorable' ? 'X' : '') + text.slice(end);
            }
            throw Error('import failed');
          }
          text = text.slice(0, start) + '#' + text.slice(end);
        }
      };
    }
  });
  const selection = {
    StoryType: 1, Start: 0, End: source.length, Text: source,
    Range: doc.Range(0, source.length)
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  const { pane, messages } = mockToggleProgress(c);
  c.ensureBridgeRunning = cb => cb();
  c.ajaxPost = mockBridgeAjax(item => (
    item.data === 'a' || item.data === 'd'
      ? { status: 422, body: { error: 'unsupported' } }
      : { status: 200, body: { result: '<o:OLEObject ProgID="Equation.DSMT4"/>' } }
  ));

  c.ToggleLatex();
  const stopped = failure === 'unrestorable';
  assert.deepEqual(imports, stopped ? ['$c$'] : ['$c$', '$b$']);
  assert.equal(text, stopped ? '$a$ $b$ X $d$' : '$a$ # $c$ $d$');
  assert.match(alerts[0], stopped ? /Converted: 0.*Recovery required at 8:/s : /Converted: 1/);
  assert.equal(c.g_latexBatchActive, false);
  assert.equal(pane.Visible, false);
  assert.equal(messages.at(-1), null);
}

{
  const c = controller();
  const shape = { Range: { StoryType: 1, Start: 20, End: 46 } };
  const local = { InlineShapes: { Count: 1, Item: () => shape } };
  let docLookups = 0;
  const doc = {
    get InlineShapes() { docLookups++; },
    get Content() { docLookups++; }
  };
  const located = c.findInsertedInlineShape(doc, local, 20);
  assert.equal(located.shape, shape);
  assert.equal(located.range, shape.Range);
  assert.equal(docLookups, 0, 'matching local shape must avoid document lookup');
}

{
  const c = controller();
  const equation = '<w:object w:dxaOrig="224" w:dyaOrig="232">' +
    '<v:shape id="shape1" type="#_x0000_t75" style="width:11.2pt;height:11.6pt" o:ole="">' +
    '<v:imagedata r:id="image1"/></v:shape>' +
    '<o:OLEObject ProgID="Equation.DSMT4" r:id="ole1"/></w:object>';
  const xml = '<pkg:package><w:r><w:rPr><w:position w:val="-6"/></w:rPr>' + equation +
    '</w:r><pkg:binaryData>AQID</pkg:binaryData></pkg:package>';
  const metadata = { width_pt: 11.27, height_pt: 11.54, depth_pt: 2.89 };
  const result = c.formatMathTypePackageForWps(xml, metadata, 12);
  assert.match(result, /<w:position w:val="-6"\/>/);
  assert.match(result, /w:dxaOrig="225" w:dyaOrig="231"/);
  assert.match(result, /style="width:11\.25pt;height:11\.55pt" alt="EqnTide equation"/);
  assert.match(result, /r:id="image1"[\s\S]*r:id="ole1"[\s\S]*<pkg:binaryData>AQID<\/pkg:binaryData>/);
  assert.equal(c.formatMathTypePackageForWps(equation, metadata, 12), null);
  assert.equal(c.formatMathTypePackageForWps(xml, { ...metadata, width_pt: 0 }, 12), null);
  assert.equal(c.formatMathTypePackageForWps(xml, metadata, 9999999), null);
  for (const fontPt of [12, 24, 48, 72]) {
    for (const [depthPt, positionHalfPoints] of [[0, 0], [0.24, 0], [0.25, -1], [0.26, -1],
      [2.74, -5], [2.75, -6], [4.24, -8], [4.25, -9], [9.75, -20], [10.25, -21]]) {
      const formatted = c.formatMathTypePackageForWps(xml, { ...metadata, depth_pt: depthPt }, fontPt);
      const document = new DOMParser().parseFromString(
        '<root xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage" xmlns:w="' + nsW +
        '" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"' +
        ' xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">' + formatted + '</root>',
        'application/xml');
      const position = document.getElementsByTagNameNS(nsW, 'position');
      assert.equal(position.length, 1);
      assert.equal(Number(position[0].getAttributeNS(nsW, 'val')), positionHalfPoints,
        'Direct batch must persist the same half-point position as Word, independent of font size');
    }
  }
}

// 10. Ctrl+A across a multi-page exam containing prose with '=', '-', and equations must convert
//     the equations to LaTeX (NOT treat the entire document as one bare LaTeX formula via isLatexText),
//     and stray cross-blank-line $$ must not swallow pages.
{
  const c = controller();
  const examText = 'EXAM 1\rMIDTERM EXAM\rTime allowed: 90 minutes - no extra time.\rQuestion 1: Given u_1 = 3 and u_2 = 5 - 1.\rQuestion 2: Choose the correct answer.';
  const selection = {
    StoryType: 1, Start: 0,
    End: examText.length,
    Text: examText,
    Range: { StoryType: 1, Start: 0, End: examText.length, Font: { Size: 12 } }
  };
  const doc = plainTextDocument({ Content: { End: examText.length }, Range(start = 0, end = examText.length) {
    return { StoryType: 1, Start: start, End: end, Font: { Size: 12 }, get Text() { return examText.slice(this.Start, this.End); } };
  } });
  const fakeEq = [{ start: 80, end: 85, xml: '<m:oMath/>', isDisplay: false }];
  let latexCalled = false;
  let eqCalled = false;
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: {} }));
  c.findAllEquationTargetsInRange = () => fakeEq;
  c.batchLatexToMathType = () => { latexCalled = true; };
  c.batchEquationToLatex = (_d, _s, targets) => {
    eqCalled = true;
    assert.equal(targets.length, 1);
  };
  c.ToggleLatex();
  assert.equal(latexCalled, false, 'multi-page prose with = and - must not trigger bare-LaTeX batch');
  assert.equal(eqCalled, true, 'must fall through to converting equations in selection');

  // Even without equations, multi-paragraph prose with '=' and '-' must not become one equation,
  // and stray $$ across blank lines must not swallow multiple paragraphs.
  const checkAnalyze = (txt, mode) => {
    let out;
    c.analyzeLatexRemote(txt, { mode }, (err, res) => { assert.equal(err, null); out = res; });
    return out;
  };
  assert.equal(checkAnalyze(examText, 'bare_check').is_bare_latex, false);
  assert.equal(checkAnalyze('Câu 10: Cho cấp số cộng với u_1 = 3 và u_2 = 5 - 1', 'bare_check').is_bare_latex, false);
  assert.equal(checkAnalyze('x^2 + 1 = 0', 'bare_check').is_bare_latex, true);
  assert.equal(checkAnalyze('$$start\r\n\r\nmiddle\r\n\r\nend$$', 'delimited').matches.length, 0);
}
console.log('WPS Ctrl+A full-document prose vs equation priority tests passed');

// 11. compactFlatOpcXml strips bloated styles/numbering parts. Ribbon Toggle TeX reads
//     source XML during dispatch and verification.
{
  const c = controller();
  const bloatedStyles = 'S'.repeat(20000);
  const bloatedNumbering = 'N'.repeat(10000);
  const fullPkg =
    '<?xml version="1.0"?><pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">' +
    '<pkg:part pkg:name="/word/document.xml" pkg:contentType="text/xml"><pkg:xmlData><w:document/></pkg:xmlData></pkg:part>' +
    '<pkg:part pkg:name="/word/styles.xml" pkg:contentType="text/xml"><pkg:xmlData>' + bloatedStyles + '</pkg:xmlData></pkg:part>' +
    '<pkg:part pkg:name="/word/numbering.xml" pkg:contentType="text/xml"><pkg:xmlData>' + bloatedNumbering + '</pkg:xmlData></pkg:part>' +
    '<pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject"><pkg:binaryData>QUJD</pkg:binaryData></pkg:part>' +
    '</pkg:package>';
  const compacted = c.compactFlatOpcXml(fullPkg);
  assert.ok(compacted.length < 1000, 'compacted Flat OPC must strip styles.xml and numbering.xml');
  assert.ok(compacted.includes('/word/document.xml'));
  assert.ok(compacted.includes('/word/embeddings/oleObject1.bin'));
  assert.ok(!compacted.includes('/word/styles.xml'));
  assert.ok(!compacted.includes('/word/numbering.xml'));

  let docText = 'A # # B';
  let extraWordOpenXmlReads = 0;
  const doc = plainTextDocument({
    get Content() { return { End: docText.length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: docText.length };
      return {
        StoryType: 1, Start: start, End: end, Font: { Position: 0 },
        get Text() { return docText.slice(this.Start, this.End); },
        set Text(v) { docText = docText.slice(0, this.Start) + v + docText.slice(this.End); },
        get WordOpenXML() {
          extraWordOpenXmlReads++;
          return this.Text === '#' ? '<o:OLEObject ProgID="Equation.DSMT4"/>' : '';
        },
        InlineShapes: { Count: 0, Item: () => null },
        OMaths: { Count: 0, Item: () => null }
      };
    }
  });
  const targets = [2, 4].map(start => ({
    start, end: start + 1, isDisplay: false, isOmml: false
  }));
  c.wps = { Application: { ActiveDocument: doc, Selection: { Collapse() {}, Font: {} } } };
  const { pane, messages } = mockToggleProgress(c);
  const pending = [];
  let alerts = [];
  c.alert = message => alerts.push(message);
  c.ajaxPost = mockBridgeAjax((_item, idx) => (
    idx === 0 ? { status: 422, body: { error: 'unsupported' } } : { status: 200, body: { result: 'x^2' } }
  ));
  c.batchEquationToLatex(doc, {}, targets);
  assert.equal(extraWordOpenXmlReads, 4, 'read XML at dispatch, verify the successful target and capture its recovery snapshot');
  assert.ok(targets.every(item => !('xml' in item) && !('latex' in item)), 'target metadata retains no payload or result');
  assert.equal(docText, 'A $x^2$ # B');
  assert.equal(pane.Visible, false);
  assert.equal(messages[0], 'Replacing with LaTeX (0 / 2)…');
  assert.equal(messages.at(-1), null);
  assert.match(alerts[0], /Found: 2[\s\S]*Converted: 1[\s\S]*Skipped \/ Errors: 1/);
}
console.log('WPS Flat OPC compaction tests passed');

{
  const c = controller();
  c.atob = value => Buffer.from(value, 'base64').toString('latin1');
  const nsPkg = 'http://schemas.microsoft.com/office/2006/xmlPackage';
  const nsRel = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
  const nsPackageRel = 'http://schemas.openxmlformats.org/package/2006/relationships';
  const wmf = Buffer.alloc(48);
  wmf.writeUInt16LE(9, 2);
  wmf.writeUInt32LE(15, 18);
  wmf.writeUInt16LE(0x0626, 22);
  wmf.writeUInt16LE(15, 24);
  wmf.writeUInt16LE(19, 26);
  wmf.write('AppsMFCC', 28);
  wmf[46] = 3;
  const emf = Buffer.alloc(120);
  emf.writeUInt32LE(1, 0);
  emf.writeUInt32LE(88, 4);
  emf.write(' EMF', 40);
  emf.writeUInt32LE(70, 88);
  emf.writeUInt32LE(32, 92);
  emf.writeUInt32LE(19, 96);
  emf.write('AppsMFCC', 100);
  emf[118] = 5;
  const drawing = '<w:drawing><a:blip r:embed="selected"/></w:drawing>';
  const pict = '<w:pict><v:imagedata r:id="selected"/></w:pict>';
  const ole = '<w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object>';
  const math = '<m:oMath/>';
  const part = (name, value) => `<pkg:part pkg:name="/${name}">${value}</pkg:part>`;
  const binary = bytes => `<pkg:binaryData>${bytes.toString('base64')}</pkg:binaryData>`;
  function flatOpc(content, image = Buffer.from('ordinary image')) {
    return `<pkg:package xmlns:pkg="${nsPkg}">
      ${part('word/document.xml', `<pkg:xmlData><w:document xmlns:w="${nsW}" xmlns:m="${nsM}"
        xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"
        xmlns:r="${nsRel}"><w:body>${content}</w:body></w:document></pkg:xmlData>`)}
      ${part('word/_rels/document.xml.rels', `<pkg:xmlData><Relationships xmlns="${nsPackageRel}">
        <Relationship Id="selected" Type="${nsRel}/image" Target="media/selected"/>
        <Relationship Id="unreferenced" Type="${nsRel}/image" Target="media/unreferenced"/>
      </Relationships></pkg:xmlData>`)}
      ${part('word/media/selected', binary(image))}
      ${part('word/media/unreferenced', binary(emf))}
    </pkg:package>`;
  }
  const shapes = [
    flatOpc(drawing), flatOpc(pict), flatOpc(ole),
    flatOpc(pict, wmf), flatOpc(drawing, emf),
  ].map((WordOpenXML, Start) => ({ Type: 3, Range: { StoryType: 1, WordOpenXML, Start, End: Start + 1 } }));
  const selection = {
    StoryType: 1, Start: 0, End: 7, Text: 'Mixed selection with illustrations and equations.',
    Range: { StoryType: 1, Start: 0, End: 7, Text: "Mixed selection with illustrations and equations.",
      InlineShapes: { Count: shapes.length, Item: i => shapes[i - 1] },
      OMaths: { Count: 1, Item: () => ({ Range: { StoryType: 1, Start: 6, End: 7, WordOpenXML: flatOpc(math) } }) },
    },
  };
  assert.equal(c.hasBatchEquationInXml(flatOpc(math)), true);
  assert.equal(c.hasBatchEquationInXml(flatOpc(drawing)), false, 'ignore an unrelated equation preview');
  const targets = c.findAllEquationTargetsInRange(selection.Range, {});
  assert.deepEqual(Array.from(targets, target => target.start), [2, 3, 4, 6]);
  assert.equal(targets[3].isOmml, true);

  const doc = { Content: { End: 7 }, Range: (start = 0, end = 7) => ({
    StoryType: 1, Start: start, End: end,
    Text: start === 0 && end === 7 ? selection.Text : '',
    WordOpenXML: start === 6 ? flatOpc(math) : shapes[start]?.Range.WordOpenXML,
  }) };
  const alerts = [];
  const requested = [];
  const replaced = [];
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = callback => callback();
  c.alert = message => alerts.push(message);
  c.ajaxPost = mockBridgeAjax(item => {
    const xml = item.data;
    requested.push(xml);
    if (xml.includes('ProgID="Equation.DSMT4"')) return { status: 422, body: {} };
    return { status: 200, body: { result: 'x' } };
  });
  c.replaceEquationWithLatex = (_doc, start) => replaced.push(start);
  c.ToggleLatex();
  assert.equal(requested.length, 4);
  assert.deepEqual(replaced, [4, 3, 6]);
  assert.match(alerts[0], /Found: 4\nConverted: 3\nSkipped \/ Errors: 1/);

  c.batchEquationToLatex(doc, selection, [targets[0]]);
  assert.match(alerts[1], /Found: 1\nConverted: 0\nSkipped \/ Errors: 1/);
}

// 12. Post-insert refresh toggles View.ShowFieldCodes under ScreenUpdating=false (with
//     doc.Fields.Update() fallback) once when existing equations (Count > 1) are present,
//     preserving selection/scroll without repaginating or mutating field values.
{
  const c = controller();
  const timers = [];
  const calls = [];
  let fieldCount = 1;
  let showFieldCodes = false;
  let screenUpdating = true;
  let vp = 42;
  let sel = { StoryType: 1, Start: 12, End: 12 };
  const doc = plainTextDocument({
    Fields: {
      get Count() { return fieldCount; },
      Update() { calls.push('fields.update'); }
    },
    Range(s, e) {
      return { StoryType: 1, Select() { sel.Start = s; sel.End = e; calls.push(['select', s, e]); } };
    },
    Repaginate() { calls.push('repaginate'); }
  });
  const view = {
    get ShowFieldCodes() { return showFieldCodes; },
    set ShowFieldCodes(v) {
      showFieldCodes = v;
      calls.push(['fieldCodes', v, screenUpdating]);
      if (v) { sel.Start = 3; sel.End = 3; vp = 1; }
    }
  };
  c.wps = {
    Application: {
      ActiveDocument: doc,
      get Selection() { return sel; },
      get ScreenUpdating() { return screenUpdating; },
      set ScreenUpdating(v) { screenUpdating = v; calls.push(['screenUpdating', v]); },
      ActiveWindow: {
        View: view,
        ActivePane: {
          get VerticalPercentScrolled() { return vp; },
          set VerticalPercentScrolled(v) { vp = v; calls.push(['scroll', v]); },
          View: { Zoom: { set Percentage(_v) { calls.push('zoom'); } } }
        }
      },
      ScreenRefresh() { calls.push('refresh'); }
    }
  };
  c.setTimeout = fn => timers.push(fn);

  // Single-equation doc (Count <= 1): skip ShowFieldCodes toggle & Fields.Update().
  c.refreshToggleScreen(doc, true);
  timers.shift()();
  assert.deepEqual(calls, ['refresh']);

  // Multi-equation doc (Count > 1) without updateFields flag (e.g. Equation -> LaTeX): skip.
  calls.length = 0;
  fieldCount = 5;
  c.refreshToggleScreen(doc);
  timers.shift()();
  assert.deepEqual(calls, ['refresh']);

  // Multi-equation doc (Count > 1) with updateFields=true: toggle ShowFieldCodes under ScreenUpdating=false,
  // restore shifted selection/scroll, avoid calling slow doc.Fields.Update(), then ScreenRefresh().
  calls.length = 0;
  c.refreshToggleScreen(doc, true);
  timers.shift()();
  assert.deepEqual(calls, [
    ['screenUpdating', false],
    ['fieldCodes', true, false],
    ['fieldCodes', false, false],
    ['select', 12, 12],
    ['scroll', 42],
    ['screenUpdating', true],
    'refresh'
  ]);
  assert.equal(showFieldCodes, false);
  assert.equal(screenUpdating, true);
  assert.equal(vp, 42);
  assert.deepEqual(sel, { StoryType: 1, Start: 12, End: 12 });

  // Fallback when View.ShowFieldCodes is unavailable: calls doc.Fields.Update().
  calls.length = 0;
  c.wps.Application.ActiveWindow.View = {};
  c.refreshToggleScreen(doc, true);
  timers.shift()();
  assert.deepEqual(calls, ['fields.update', 'refresh']);

  // Active document switched before deferred redraw: skip both refresh work and ScreenRefresh().
  calls.length = 0;
  c.refreshToggleScreen(doc, true);
  c.wps.Application.ActiveDocument = {};
  timers.shift()();
  assert.deepEqual(calls, []);
}
{
  // InsertMathTypeEquation & single ToggleLatex (LaTeX -> MathType) trigger deferred Fields.Update()
  // when Count > 1; batchLatexToMathType triggers it once after all insertions.
  const c = controller();
  const timers = [];
  const calls = [];
  let text = 'Before $a=1$ middle $b=2$ after';
  const pic = { Range: { StoryType: 1, Start: 0, End: 1, Font: { Position: 0 } } };
  const doc = plainTextDocument({
    get Content() { return { End: text.length }; },
    Fields: { Count: 10, Update() { calls.push('fields.update'); } },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: text.length };
      return {
        StoryType: 1, Start: start, End: end, Font: { Size: 12, Position: 0 },
        get Text() { return text.slice(this.Start, this.End); },
        Delete() { text = text.slice(0, this.Start) + text.slice(this.End); },
        InsertXML() { text = text.slice(0, this.Start) + '#\r' + text.slice(this.End); },
        InlineShapes: { Count: 1, Item: () => pic },
        Paragraphs: { Item: () => ({ Range: { StoryType: 1, Start: 0, End: text.length, Text: text } }) },
        Select() {}
      };
    }
  });
  const selection = { StoryType: 1, Start: 0, End: 0, Font: { Size: 12 }, Range: doc.Range(0, 0) };
  c.wps = {
    Application: {
      ActiveDocument: doc,
      Selection: selection,
      ScreenRefresh() { calls.push('refresh'); }
    }
  };
  c.setTimeout = fn => timers.push(fn);
  c.ensureBridgeRunning = cb => cb();
  c.alert = () => {};
  const pkg = '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>';
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: pkg, width_pt: 10, height_pt: 10, depth_pt: 0 } }));

  // 1. InsertMathTypeEquation
  assert.equal(c.InsertMathTypeEquation({ flat_opc: pkg, width_pt: 10, height_pt: 10, depth_pt: 0 }), true);
  assert.deepEqual(calls, []);
  while (timers.length) timers.shift()();
  assert.deepEqual(calls, ['fields.update', 'refresh']);

  // 2. Batch ToggleLatex (2 formulas): Fields.Update runs once for the entire batch
  calls.length = 0;
  text = '$a=1$ $b=2$';
  selection.Start = 0; selection.End = text.length; selection.Text = text;
  selection.Range = doc.Range(0, text.length);
  const batchMatches = mockAnalyzeLatex({ text, mode: 'delimited' }).matches.map(item => c.normalizeLatexMatch(item, 0));
  c.batchLatexToMathType(doc, selection, batchMatches, { start: 0, end: text.length, fontPt: 12 });
  while (timers.length) timers.shift()();
  assert.deepEqual(calls, ['fields.update', 'refresh']);

  // 3. Single ToggleLatex (LaTeX -> MathType)
  calls.length = 0;
  text = 'x $y=1$ z';
  selection.Start = 4; selection.End = 4; selection.Text = '';
  selection.Range = doc.Range(4, 4);
  selection.Paragraphs = { Item: () => ({ Range: { StoryType: 1, Start: 0, End: text.length, Text: text } }) };
  c.ToggleLatex();
  while (timers.length) timers.shift()();
  assert.deepEqual(calls, ['fields.update', 'refresh']);
}
console.log('WPS Fields.Update post-insert refresh regression tests passed');

// 13. OLE CFB/EMF MTEF signature stability, abort HTTP-0 suppression, and fallback recovery.
{
  const c = controller();
  c.atob = s => Buffer.from(s, 'base64').toString('latin1');

  // Build a minimal valid v3 CFB (512-byte sector) with an Equation Native mini-stream.
  function makeCfb(mtefPayload, rootTimestampByte = 0) {
    const sector = 512;
    const totalSectors = 6; // header + FAT + dir + miniFAT + miniStream + slack
    const buf = Buffer.alloc(totalSectors * sector, 0);
    // Header
    Buffer.from([0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]).copy(buf, 0);
    buf.writeUInt16LE(0x003e, 24);
    buf.writeUInt16LE(0x0003, 26);
    buf.writeUInt16LE(0xfffe, 28);
    buf.writeUInt16LE(9, 30); // sector shift = 512
    buf.writeUInt16LE(6, 32); // mini sector shift = 64
    buf.writeUInt32LE(1, 44); // 1 FAT sector
    buf.writeUInt32LE(1, 48); // firstDirSect = 1
    buf.writeUInt32LE(4096, 56); // miniCutoff
    buf.writeUInt32LE(2, 60); // firstMiniFatSect = 2
    buf.writeUInt32LE(1, 64); // numMiniFatSects = 1
    buf.writeUInt32LE(0xfffffffe, 68); // ENDOFCHAIN DIFAT
    buf.writeUInt32LE(0, 76); // DIFAT[0] = FAT sector 0
    for (let i = 1; i < 109; i++) buf.writeUInt32LE(0xffffffff, 76 + i * 4);

    // Sector 0 (offset 512): FAT
    const fatOff = 1 * sector;
    for (let i = 0; i < 128; i++) buf.writeUInt32LE(0xffffffff, fatOff + i * 4);
    buf.writeUInt32LE(0xfffffffd, fatOff + 0 * 4); // FATSECT
    buf.writeUInt32LE(0xfffffffe, fatOff + 1 * 4); // dir ENDOFCHAIN
    buf.writeUInt32LE(0xfffffffe, fatOff + 2 * 4); // miniFAT ENDOFCHAIN
    buf.writeUInt32LE(0xfffffffe, fatOff + 3 * 4); // miniStream ENDOFCHAIN

    // Sector 1 (offset 1024): Directory (Root Entry + Equation Native)
    const dirOff = 2 * sector;
    function writeDir(slot, name, type, startSect, size, tsByte) {
      const off = dirOff + slot * 128;
      const u16 = Buffer.from(name + '\0', 'utf16le');
      u16.copy(buf, off);
      buf.writeUInt16LE(u16.length, off + 64);
      buf[off + 66] = type;
      buf.writeUInt32LE(0xffffffff, off + 68);
      buf.writeUInt32LE(0xffffffff, off + 72);
      buf.writeUInt32LE(type === 5 ? 1 : 0xffffffff, off + 76);
      buf.fill(tsByte, off + 100, off + 116); // Creation/Modified FILETIME
      buf.writeUInt32LE(startSect, off + 116);
      buf.writeUInt32LE(size, off + 120);
    }
    const eqnHdr = Buffer.alloc(28, 0);
    eqnHdr.writeUInt16LE(28, 0);
    eqnHdr.writeUInt32LE(mtefPayload.length, 8);
    const eqnNative = Buffer.concat([eqnHdr, mtefPayload]);
    writeDir(0, 'Root Entry', 5, 3, 64, rootTimestampByte);
    writeDir(1, 'Equation Native', 2, 0, eqnNative.length, rootTimestampByte);

    // Sector 2 (offset 1536): MiniFAT
    const mfOff = 3 * sector;
    for (let i = 0; i < 128; i++) buf.writeUInt32LE(0xffffffff, mfOff + i * 4);
    buf.writeUInt32LE(0xfffffffe, mfOff);

    // Sector 3 (offset 2048): MiniStream
    eqnNative.copy(buf, 4 * sector);
    return buf.toString('base64');
  }

  function makeEmf(mtefPayload) {
    const comment = Buffer.concat([Buffer.from('AppsMFCC'), Buffer.alloc(10, 0), Buffer.from('Design Science, Inc.\0'), mtefPayload]);
    const recSize = Math.ceil((12 + comment.length) / 4) * 4;
    const buf = Buffer.alloc(88 + recSize + 8, 0);
    buf.writeUInt32LE(1, 0);
    buf.writeUInt32LE(88, 4);
    Buffer.from(' EMF').copy(buf, 40);
    buf.writeUInt32LE(70, 88); // EMR_COMMENT
    buf.writeUInt32LE(recSize, 92);
    buf.writeUInt32LE(comment.length, 96);
    comment.copy(buf, 100);
    buf.writeUInt32LE(14, 88 + recSize); // EMR_EOF
    buf.writeUInt32LE(8, 88 + recSize + 4);
    return buf.toString('base64');
  }

  const mtef1 = Buffer.from([5, 0, 1, 0, 1, 2, 3, 4]);
  const mtef2 = Buffer.from([5, 0, 1, 0, 1, 2, 3, 9]);
  const wrapOle = (b64, prefix = 'pkg:', objId = '_1') =>
    `<${prefix}package><${prefix}part ${prefix}name="/word/embeddings/oleObject1.bin"><${prefix}binaryData>${b64}</${prefix}binaryData></${prefix}part>` +
    `<${prefix}part ${prefix}name="/word/document.xml"><${prefix}xmlData><o:OLEObject ObjectID="${objId}" ProgID="Equation.DSMT4"/></${prefix}xmlData></${prefix}part></${prefix}package>`;
  const wrapEmf = b64 =>
    `<pkg:package><pkg:part pkg:name="/word/media/image1.emf"><pkg:binaryData>${b64}</pkg:binaryData></pkg:part></pkg:package>`;

  const sigTs1 = c.toggleSourceSignature(wrapOle(makeCfb(mtef1, 0x11), 'pkg:', '_111'), false);
  const sigTs2 = c.toggleSourceSignature(wrapOle(makeCfb(mtef1, 0x77), '', '_999'), false);
  const sigEmf = c.toggleSourceSignature(wrapEmf(makeEmf(mtef1)), false);
  const sigMutated = c.toggleSourceSignature(wrapOle(makeCfb(mtef2, 0x11)), false);
  assert.equal(sigTs1, sigTs2, 'OLE CFB timestamps and package prefix noise must not change signature');
  assert.equal(sigTs1, sigEmf, 'OLE MTEF and EMF AppsMFCC MTEF signatures must match');
  assert.notEqual(sigTs1, sigMutated, 'genuine MTEF equation change must change signature');
}
{
  // Aborted in-flight requests from finish(error) must NOT inject spurious "HTTP 0" into alert details.
  const c = controller();
  const callbacks = [];
  const alerts = [];
  const targets = [
    { start: 10, end: 11, isOmml: false },
    { start: 20, end: 21, isOmml: false }
  ];
  let sigCalls = 0;
  const doc = plainTextDocument({
    get Content() { return { End: 100 }; },
    Range(start) {
      return {
        StoryType: 1, Start: start,
        End: start + 1,
        Text: '',
        get WordOpenXML() { return '<m:oMath>' + (++sigCalls) + '</m:oMath>'; }
      };
    }
  });
  c.wps = { Application: { ActiveDocument: doc, Selection: { StoryType: 1, Start: 0, End: 100 } } };
  mockToggleProgress(c);
  c.alert = msg => alerts.push(msg);
  c.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: 'x' } }));
  c.batchEquationToLatex(doc, c.wps.Application.Selection, targets);
  assert.equal(alerts.length, 1);
  assert.match(alerts[0], /The equation changed during Toggle LaTeX at 20\./);
  assert.equal(alerts[0].includes('HTTP 0'), false, 'signature abort must not append HTTP 0');
}
{
  // findToggleObjectAt falls back cleanly when binary search hits a broken item;
  // readToggleEquationXml preserves full sourceEnd across fallback recovery.
  const c = controller();
  const targetXml = '<pkg:package><o:OLEObject ProgID="Equation.DSMT4"/></pkg:package>';
  const shape = { Range: { StoryType: 1, Start: 50, End: 76, WordOpenXML: targetXml } };
  const brokenMid = { get Range() { throw Error('stale'); } };
  const collection = {
    Count: 3,
    Item(i) { return i === 2 ? brokenMid : shape; }
  };
  assert.equal(c.findToggleObjectAt(collection, 50), shape);

  const item = {
    start: 50,
    end: 51,
    sourceEnd: 76,
    isOmml: false,
    sourceObject: { Range: { StoryType: 1, Start: 50, End: 76, WordOpenXML: '' } }
  };
  const liveShortShape = { Range: { StoryType: 1, Start: 50, End: 51, WordOpenXML: '' } };
  const doc = plainTextDocument({
    InlineShapes: { Count: 1, Item: () => liveShortShape },
    Range(start, end) {
      return {
        StoryType: 1, Start: start,
        End: end,
        InlineShapes: { Count: 1, Item: () => liveShortShape },
        WordOpenXML: end === 76 ? targetXml : ''
      };
    }
  });
  c.wps = { Application: { ActiveDocument: doc, Selection: {} } };
  assert.equal(c.readToggleEquationXml(doc, item), targetXml);
  assert.equal(item.sourceEnd, 76, 'fallback must not shrink sourceEnd below full field range');
}
console.log('WPS CFB/EMF MTEF signature, HTTP-0 abort suppression, and fallback tests passed');

// 13. Two-phase MathType-first + per-paragraph OMML grouping + explicit flat_opc hints.
const nsPkgUri = 'http://schemas.microsoft.com/office/2006/xmlPackage';
{
  const c = controller();
  const multiOmmlXml = '<pkg:package xmlns:pkg="' + nsPkgUri + '">' +
    '<pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p>' +
    '<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>' +
    '<w:r><w:t xml:space="preserve"> and </w:t></w:r>' +
    '<m:oMath><m:r><m:t>b</m:t></m:r></m:oMath>' +
    '<w:r><w:t xml:space="preserve"> and </w:t></w:r>' +
    '<m:oMath><m:r><m:t>c</m:t></m:r></m:oMath>' +
    '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  const out = c.ommlPackageToPlainText(multiOmmlXml, [
    { ordinal: 0, latex: '$a$' },
    { ordinal: 2, latex: '$c$' }
  ]);
  const parsed = new DOMParser().parseFromString(out, 'application/xml');
  assert.equal(parsed.getElementsByTagNameNS(nsM, 'oMath').length, 1);
  assert.equal(parsed.getElementsByTagNameNS(nsM, 't')[0].textContent, 'b');
  const texts = Array.from(parsed.getElementsByTagNameNS(nsW, 't')).map(node => node.textContent);
  assert.ok(texts.includes('$a$'));
  assert.ok(texts.includes('$c$'));
}

function makeMixedParagraphHost(paragraphsSpec) {
  // Each paragraph in paragraphsSpec has { text, items: [{ kind: 'mt'|'omml', startInPara, endInPara, id, latex }] }
  // Tokens in initial paragraph text: '#' for mt (1 char), 'OOOO' (4 chars) for omml.
  const mtXml = id => '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p>' +
    '<w:r><w:object><o:OLEObject ProgID="Equation.DSMT4" id="' + id + '"/></w:object></w:r>' +
    '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  const ommlNode = id => '<m:oMath xmlns:m="' + nsM + '"><m:r><m:t>' + id + '</m:t></m:r></m:oMath>';

  const paragraphs = paragraphsSpec.map(spec => ({
    text: spec.text,
    tokens: spec.tokens.map(t => Object.assign({}, t)),
  }));

  function buildParaXml(para) {
    let body = '';
    let pos = 0;
    const sorted = para.tokens.slice().sort((a, b) => a.start - b.start);
    for (const tok of sorted) {
      if (tok.start > pos) {
        body += '<w:r><w:t xml:space="preserve">' + para.text.slice(pos, tok.start) + '</w:t></w:r>';
      }
      if (tok.kind === 'mt') {
        body += '<w:r><w:object><o:OLEObject ProgID="Equation.DSMT4" id="' + tok.id + '"/></w:object></w:r>';
      } else {
        body += ommlNode(tok.id);
      }
      pos = tok.end;
    }
    if (pos < para.text.length) {
      body += '<w:r><w:t xml:space="preserve">' + para.text.slice(pos) + '</w:t></w:r>';
    }
    return '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
      '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '" xmlns:o="urn:schemas-microsoft-com:office:office">' +
      '<w:body><w:p>' + body + '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  }

  function paraBounds() {
    let offset = 0;
    return paragraphs.map(p => {
      const start = offset;
      const end = offset + p.text.length;
      offset = end + 1; // + '\r'
      return { para: p, start, end };
    });
  }

  function fullText() {
    return paragraphs.map(p => p.text).join('\r');
  }

  const ops = [];
  let inlineShapeScans = 0;

  const doc = plainTextDocument({
    get Content() { return { End: fullText().length }; },
    get InlineShapeScans() { return inlineShapeScans; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: fullText().length };
      const bounds = paraBounds();
      function findParaForOffset(off) {
        return bounds.find(b => off >= b.start && off <= b.end) || bounds[bounds.length - 1];
      }
      function collectTokens(kind) {
        const out = [];
        for (const b of bounds) {
          for (const tok of b.para.tokens) {
            if (tok.kind !== kind) continue;
            const gStart = b.start + tok.start;
            const gEnd = b.start + tok.end;
            if (gStart >= start && gEnd <= end) {
              out.push({
                Range: {
                  StoryType: 1, Start: gStart,
                  End: gEnd,
                  WordOpenXML: kind === 'mt' ? mtXml(tok.id) : '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '">' + ommlNode(tok.id) + '</w:p></pkg:xmlData></pkg:part></pkg:package>',
                },
                ParentOMathPara: null,
              });
            }
          }
        }
        return { Count: out.length, Item: idx => out[idx - 1] };
      }

      const rangeObj = {
        StoryType: 1, Start: start,
        End: end,
        Font: {},
        get Text() { return fullText().slice(start, end); },
        set Text(value) {
          const b = findParaForOffset(start);
          const lStart = start - b.start;
          const lEnd = end - b.start;
          const delta = value.length - (lEnd - lStart);
          ops.push({ type: 'Text', start, end, value });
          b.para.text = b.para.text.slice(0, lStart) + value + b.para.text.slice(lEnd);
          b.para.tokens = b.para.tokens
            .filter(tok => !(tok.start >= lStart && tok.end <= lEnd))
            .map(tok => tok.start >= lEnd
              ? Object.assign({}, tok, { start: tok.start + delta, end: tok.end + delta })
              : tok);
        },
        get WordOpenXML() {
          const match = bounds.find(b => start >= b.start && end <= b.end);
          if (!match) return '';
          const hit = match.para.tokens.find(tok => match.start + tok.start === start && match.start + tok.end === end);
          if (!hit) return buildParaXml(match.para);
          return hit.kind === 'mt' ? mtXml(hit.id) : '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '">' + ommlNode(hit.id) + '</w:p></pkg:xmlData></pkg:part></pkg:package>';
        },
        get InlineShapes() { if (end - start > 1) inlineShapeScans++; return collectTokens('mt'); },
        get OMaths() { return collectTokens('omml'); },
        Paragraphs: {
          Item() {
            const b = findParaForOffset(start);
            return { StoryType: 1,
              Range: {
                StoryType: 1, Start: b.start,
                End: b.end,
                get WordOpenXML() { return buildParaXml(b.para); },
                get OMaths() {
                  const om = b.para.tokens.filter(t => t.kind === 'omml').map(t => ({
                    Range: { StoryType: 1, Start: b.start + t.start, End: b.start + t.end }
                  }));
                  return { Count: om.length, Item: idx => om[idx - 1] };
                }
              }
            };
          }
        },
        InsertXML(xml) {
          const b = bounds.find(x => x.start === start && x.end === end);
          assert.ok(b, 'InsertXML must target exact paragraph bounds');
          ops.push({ type: 'InsertXML', start, end });
          const tree = new DOMParser().parseFromString(xml, 'application/xml');
          const pNode = tree.getElementsByTagNameNS(nsW, 'p')[0];
          let rebuilt = '';
          const nextTokens = [];
          for (let ci = 0; ci < pNode.childNodes.length; ci++) {
            const child = pNode.childNodes[ci];
            if (child.localName === 'oMath') {
              const idNode = child.getElementsByTagNameNS(nsM, 't')[0];
              const id = idNode ? idNode.textContent : 'om';
              const sPos = rebuilt.length;
              rebuilt += 'OOOO';
              nextTokens.push({ kind: 'omml', id, start: sPos, end: rebuilt.length });
            } else if (child.localName === 'r') {
              const objs = child.getElementsByTagNameNS('urn:schemas-microsoft-com:office:office', 'OLEObject');
              if (objs.length > 0) {
                const id = objs[0].getAttribute('id');
                const sPos = rebuilt.length;
                rebuilt += '#';
                nextTokens.push({ kind: 'mt', id, start: sPos, end: rebuilt.length });
              } else {
                const ts = child.getElementsByTagNameNS(nsW, 't');
                for (let ti = 0; ti < ts.length; ti++) rebuilt += ts[ti].textContent;
              }
            }
          }
          b.para.text = rebuilt;
          b.para.tokens = nextTokens;
        },
        Delete() {},
        Select() {}
      };
      return rangeObj;
    }
  });
  return { doc, fullText, ops };
}

// RB02/RB07: grouped OMML recovery keeps an earlier committed MathType replacement.
for (const failure of ['before', 'after', 'noop']) {
  const context = controller();
  const host = makeMixedParagraphHost([{ text: '# + OOOO + OOOO', tokens: [
    { kind: 'mt', id: 'mt1', start: 0, end: 1 },
    { kind: 'omml', id: 'om1', start: 4, end: 8 },
    { kind: 'omml', id: 'om2', start: 11, end: 15 }
  ] }]);
  const faults = failurePlan();
  faults.failNext('InsertXML', failure);
  const originalRange = host.doc.Range;
  host.doc.Range = (start, end) => {
    const range = originalRange(start, end);
    const originalInsert = range.InsertXML;
    range.InsertXML = xml => faults.run('InsertXML', () => originalInsert.call(range, xml));
    return range;
  };
  const selected = host.doc.Range(0, host.fullText().length);
  context.wps = { Application: { ActiveDocument: host.doc,
    Selection: { StoryType: 1, Start: 0, End: selected.End, Text: selected.Text, Range: selected } } };
  const alerts = [];
  context.alert = message => alerts.push(message);
  context.ensureBridgeRunning = callback => callback();
  context.ajaxPost = mockBridgeAjax(() => ({ status: 200, body: { result: 'converted' } }));
  const { pane } = mockToggleProgress(context);
  context.ToggleLatex();
  assert.equal(host.fullText(), '$converted$ + OOOO + OOOO', failure);
  assert.equal(host.doc.Range(0, host.fullText().length).OMaths.Count, 2, failure);
  assert.match(alerts.at(-1), /Found: 3[\s\S]*Converted: 1[\s\S]*Skipped \/ Errors: 2/, failure);
  assert.equal(context.g_writerRecoveryRequired, null, failure);
  assert.equal(context.g_latexBatchActive, false, failure);
  assert.equal(pane.Visible, false, failure);
}

for (const scenario of [
  {
    name: '[MathType] ... [OMML] same paragraph',
    paras: [{
      text: 'See # and OOOO!',
      tokens: [
        { kind: 'mt', id: 'mt1', start: 4, end: 5 },
        { kind: 'omml', id: 'om1', start: 10, end: 14 }
      ]
    }],
    expectedText: 'See $mt1$ and $om1$!',
    expectedInsertXmlCount: 1,
    expectedTextOps: 1,
    expectedOrder: ['mt1', 'om1']
  },
  {
    name: '[OMML] ... [MathType] same paragraph',
    paras: [{
      text: 'See OOOO and #!',
      tokens: [
        { kind: 'omml', id: 'om1', start: 4, end: 8 },
        { kind: 'mt', id: 'mt1', start: 13, end: 14 }
      ]
    }],
    expectedText: 'See $om1$ and $mt1$!',
    expectedInsertXmlCount: 1,
    expectedTextOps: 1,
    expectedOrder: ['mt1', 'om1']
  },
  {
    name: 'interleaved multi-equation paragraphs',
    paras: [
      {
        text: 'P1 # + OOOO + # + OOOO.',
        tokens: [
          { kind: 'mt', id: 'mt1', start: 3, end: 4 },
          { kind: 'omml', id: 'om1', start: 7, end: 11 },
          { kind: 'mt', id: 'mt2', start: 14, end: 15 },
          { kind: 'omml', id: 'om2', start: 18, end: 22 }
        ]
      },
      {
        text: 'P2 OOOO end',
        tokens: [
          { kind: 'omml', id: 'om3', start: 3, end: 7 }
        ]
      }
    ],
    expectedText: 'P1 $mt1$ + $om1$ + $mt2$ + $om2$.\rP2 $om3$ end',
    expectedInsertXmlCount: 2, // 1 for paragraph 1 (grouped OMMLs), 1 for paragraph 2
    expectedTextOps: 2,
    expectedOrder: ['mt2', 'mt1', 'om3', 'om2', 'om1']
  },
  {
    name: 'OMML-only same paragraph grouped into 1 InsertXML',
    paras: [{
      text: 'Only OOOO and OOOO.',
      tokens: [
        { kind: 'omml', id: 'om1', start: 5, end: 9 },
        { kind: 'omml', id: 'om2', start: 14, end: 18 }
      ]
    }],
    expectedText: 'Only $om1$ and $om2$.',
    expectedInsertXmlCount: 1,
    expectedTextOps: 0,
    expectedOrder: ['om2', 'om1']
  },
  {
    name: 'MathType-only selection',
    paras: [{
      text: 'Only # and #.',
      tokens: [
        { kind: 'mt', id: 'mt1', start: 5, end: 6 },
        { kind: 'mt', id: 'mt2', start: 11, end: 12 }
      ]
    }],
    expectedText: 'Only $mt1$ and $mt2$.',
    expectedInsertXmlCount: 0,
    expectedTextOps: 2,
    expectedOrder: ['mt2', 'mt1']
  }
].flatMap(scenario => ['en', 'vi', 'ru'].map(language => ({ ...scenario, language })))) {
  const c = controller();
  c.window = { EQNTIDE_UI_LANGUAGE: scenario.language };
  const phase = { en: 'Replacing with LaTeX', vi: 'Đang chuyển sang LaTeX', ru: 'Замена на LaTeX' }[scenario.language];
  const host = makeMixedParagraphHost(scenario.paras);
  const alerts = [];
  const sentFroms = [];
  const actionIds = new Set();
  c.alert = msg => alerts.push(msg);
  c.ensureBridgeRunning = cb => cb();
  const selEnd = host.fullText().length;
  const selection = { StoryType: 1, Start: 0, End: selEnd, Text: host.fullText(), Range: host.doc.Range(0, selEnd) };
  c.wps = { Application: { ActiveDocument: host.doc, Selection: selection } };
  const { pane, messages } = mockToggleProgress(c);
  c.ajaxPost = mockBridgeAjax(item => {
    const omMatch = /<m:t>([^<]+)<\/m:t>/.exec(item.data);
    const mtMatch = /id="([^"]+)"/.exec(item.data);
    const id = omMatch ? omMatch[1] : (mtMatch ? mtMatch[1] : 'x');
    sentFroms.push({ id, from: item.from });
    return { status: 200, body: { result: id } };
  }, {
    onBatch(req, cb) {
      actionIds.add(req.action_id);
      cb(200, JSON.stringify(makeBatchReply(req, item => {
        const omMatch = /<m:t>([^<]+)<\/m:t>/.exec(item.data);
        const mtMatch = /id="([^"]+)"/.exec(item.data);
        const id = omMatch ? omMatch[1] : (mtMatch ? mtMatch[1] : 'x');
        sentFroms.push({ id, from: item.from });
        return { status: 200, body: { result: id } };
      })));
    }
  });
  c.ToggleLatex();
  assert.equal(host.fullText(), scenario.expectedText, scenario.name + ': final text');
  assert.equal(host.doc.InlineShapeScans, 1, scenario.name + ': InlineShapes scanned only once before Phase 1');
  assert.equal(host.ops.filter(o => o.type === 'InsertXML').length, scenario.expectedInsertXmlCount, scenario.name + ': InsertXML count');
  assert.equal(host.ops.filter(o => o.type === 'Text').length, scenario.expectedTextOps, scenario.name + ': Text op count');
  assert.deepEqual(sentFroms.map(x => x.id), scenario.expectedOrder, scenario.name + ': conversion order');
  for (const entry of sentFroms) {
    assert.equal(entry.from, entry.id.startsWith('om') ? 'flat_opc_omml' : 'flat_opc_mathtype', scenario.name + ': explicit from');
  }
  assert.equal(actionIds.size, 1, scenario.name + ': one action_id');
  assert.equal(pane.Visible, false, scenario.name + ': progress hidden');
  assert.ok(messages.some(message => message && message.startsWith(phase + ' (0 / ')));
  assert.ok(messages.filter(Boolean).every(message => message.startsWith(phase + ' (')));
  assert.equal(messages.at(-1), null, scenario.name + ': progress cleared');
  assert.deepEqual(alerts, []);
}

// WPS Linux can expose equations only through Document collections for a prose selection.
for (const collectionMode of ['empty', 'missing', 'throws']) {
  for (const selectedKinds of [['mt', 'mt'], ['omml', 'omml'], ['mt', 'omml']]) {
    const context = controller();
    const tokens = [];
    let originalText = '😀 Before ';
    function appendEquation(kind, id) {
      const start = originalText.length;
      originalText += kind === 'omml' ? 'OOOO' : '#';
      tokens.push({ kind, id, start, end: originalText.length });
    }
    appendEquation('omml', 'outside_before');
    originalText += '. ';
    const selectionStart = originalText.length;
    originalText += 'Tìm ';
    appendEquation(selectedKinds[0], 'x');
    originalText += ', hãy ';
    appendEquation(selectedKinds[1], 'a');
    const selectionEnd = originalText.length;
    originalText += '. After ';
    appendEquation('omml', 'outside_after');
    originalText += '.';
    const host = makeMixedParagraphHost([{ text: originalText, tokens }]);
    const originalRange = host.doc.Range;
    function hideCollections(owner) {
      for (const collectionName of ['InlineShapes', 'OMaths']) {
        Object.defineProperty(owner, collectionName, { configurable: true, get() {
          if (collectionMode === 'throws') throw Error('WPS range collection unavailable');
          return collectionMode === 'empty' ? { Count: 0 } : undefined;
        } });
      }
      return owner;
    }
    host.doc.Range = (start, end) => {
      const range = hideCollections(originalRange(start, end));
      const paragraphs = range.Paragraphs;
      if (paragraphs) range.Paragraphs = { Item(index) {
        const paragraph = paragraphs.Item(index);
        hideCollections(paragraph.Range);
        return paragraph;
      } };
      return range;
    };
    for (const collectionName of ['InlineShapes', 'OMaths']) {
      Object.defineProperty(host.doc, collectionName, { get() {
        return originalRange(0, host.fullText().length)[collectionName];
      } });
    }
    const selection = hideCollections({
      StoryType: 1, Start: selectionStart, End: selectionEnd,
      Text: originalText.slice(selectionStart, selectionEnd),
      Range: host.doc.Range(selectionStart, selectionEnd)
    });
    context.wps = { Application: { ActiveDocument: host.doc, Selection: selection } };
    const label = collectionMode + ': ' + selectedKinds.join('/');
    const targets = context.findAllEquationTargetsInRange(selection.Range, host.doc);
    assert.deepEqual(Array.from(targets, item => item.start),
      tokens.filter(item => item.id === 'x' || item.id === 'a').map(item => item.start), label + ': selected targets');
    const converted = [];
    const alerts = [];
    context.alert = message => alerts.push(message);
    context.ensureBridgeRunning = callback => callback();
    context.ajaxPost = mockBridgeAjax(item => {
      const native = /<m:t>([^<]+)<\/m:t>/.exec(item.data);
      const picture = /id="([^"]+)"/.exec(item.data);
      const id = native ? native[1] : picture[1];
      converted.push(id);
      return { status: 200, body: { result: id } };
    });
    context.ToggleLatex();
    assert.equal(host.fullText(), originalText.slice(0, selectionStart) + 'Tìm $x$, hãy $a$' + originalText.slice(selectionEnd), label + ': prose and outside equations preserved');
    assert.deepEqual(converted.slice().sort(), ['a', 'x'], label + ': only selected equations converted');
    assert.deepEqual(alerts, []);
  }
}
console.log('WPS document-collection selection fallback regressions passed');

// Fresh InsertXML imports can remain EMBED fields until Writer reopens the document.
for (const fieldMode of ['inlineShape', 'codeResult', 'hiddenDelimiters']) {
  const exposeInlineShape = fieldMode === 'inlineShape';
  const context = controller();
  const fieldText = '\u0013 EMBED Equation.DSMT4 \u0014#\u0015';
  const prefix = '😀 Trước. Tìm ';
  const middle = ', hãy ';
  const originalText = prefix + fieldText + middle + fieldText + '. Sau.';
  const firstStart = prefix.length;
  const secondStart = firstStart + fieldText.length + middle.length;
  const host = makeMixedParagraphHost([{ text: originalText, tokens: [
    { kind: 'mt', id: 'x', start: firstStart, end: firstStart + fieldText.length },
    { kind: 'mt', id: 'a', start: secondStart, end: secondStart + fieldText.length }
  ] }]);
  const originalRange = host.doc.Range;
  let reopened = false;
  let fieldUpdates = 0;
  function fields() {
    const shapes = originalRange(0, host.fullText().length).InlineShapes;
    return { Count: shapes.Count, Update() { fieldUpdates++; }, Item(index) {
      const shape = shapes.Item(index);
      const source = shape.Range;
      return {
        Code: { StoryType: 1, Start: exposeInlineShape ? undefined : source.Start + 1,
          End: source.End - 3, Text: ' EMBED Equation.DSMT4 ' },
        Result: { StoryType: 1, Start: source.End - 2, End: source.End - 1 },
        get InlineShape() {
          if (!exposeInlineShape) throw Error('InlineShape not indexed yet');
          return shape;
        }
      };
    } };
  }
  host.doc.Range = (start, end) => {
    const range = originalRange(start, end);
    if (fieldMode === 'hiddenDelimiters') {
      const textProperty = Object.getOwnPropertyDescriptor(range, 'Text');
      Object.defineProperty(range, 'Text', {
        get() {
          const text = textProperty.get.call(range);
          return text.length === 1 && /[\u0013\u0014\u0015]/.test(text) ? '' : text;
        },
        set: textProperty.set
      });
    }
    Object.defineProperty(range, 'InlineShapes', { get() {
      return reopened ? originalRange(start, end).InlineShapes : { Count: 0 };
    } });
    return range;
  };
  Object.defineProperty(host.doc, 'Fields', { get: fields });
  Object.defineProperty(host.doc, 'InlineShapes', { get() {
    return reopened ? originalRange(0, host.fullText().length).InlineShapes : { Count: 0 };
  } });
  const selectionStart = '😀 Trước. '.length;
  const selectionEnd = secondStart + fieldText.length;
  const selection = {
    StoryType: 1, Start: selectionStart, End: selectionEnd,
    Text: originalText.slice(selectionStart, selectionEnd),
    Range: host.doc.Range(selectionStart, selectionEnd)
  };
  context.wps = { Application: { ActiveDocument: host.doc, Selection: selection } };
  const label = 'fresh field: ' + fieldMode;
  const targets = context.findAllEquationTargetsInRange(selection.Range, host.doc);
  assert.equal(targets.length, 2, label + ': discovered without reopening');
  assert.deepEqual(Array.from(targets, target => [target.start, target.end]),
    [[firstStart, firstStart + fieldText.length], [secondStart, secondStart + fieldText.length]],
    label + ': whole fields, including hidden codes and delimiters');
  assert.equal(context.findAllEquationTargetsInRange(host.doc.Range(firstStart + 1, firstStart + fieldText.length - 1), host.doc).length,
    0, label + ': a partial field cannot consume unselected text');
  const caret = { StoryType: 1, Start: secondStart + fieldText.length, End: secondStart + fieldText.length,
    Range: host.doc.Range(secondStart + fieldText.length, secondStart + fieldText.length) };
  assert.equal(context.findEquationTarget(caret, host.doc, false).Start, secondStart,
    label + ': caret and Edit Equation share the live-field lookup');
  reopened = true;
  assert.equal(context.findAllEquationTargetsInRange(selection.Range, host.doc).length, 2,
    label + ': reopened fields and InlineShapes must not be counted twice');
  reopened = false;
  const converted = [];
  const alerts = [];
  context.ensureBridgeRunning = callback => callback();
  context.alert = message => alerts.push(message);
  context.ajaxPost = mockBridgeAjax(item => {
    const id = /id="([^"]+)"/.exec(item.data)[1];
    converted.push(id);
    return { status: 200, body: { result: id } };
  });
  context.ToggleLatex();
  assert.equal(host.fullText(), prefix + '$x$' + middle + '$a$. Sau.', label + ': prose preserved, no orphan field codes');
  assert.deepEqual(converted.slice().sort(), ['a', 'x'], label);
  assert.equal(fieldUpdates, 0, label + ': no field updates required');
  assert.deepEqual(alerts, []);
}
console.log('WPS unsaved EMBED field selection regressions passed');

// A marker-sized shape must not shrink an already validated full field replacement.
{
  const context = controller();
  const writes = [];
  let text = 'prefix plus the complete field span and suffix';
  const doc = plainTextDocument({ get Content() { return { End: text.length }; },
    Range(start = 0, end = text.length) { return {
    StoryType: 1, Start: start, End: end, Font: {},
    InlineShapes: { Count: 1, Item: () => ({ Range: { StoryType: 1, Start: 5, End: 6 } }) },
    get Text() { return text.slice(start, end); },
    set Text(value) { writes.push([start, end, value]); text = text.slice(0, start) + value + text.slice(end); }
  }; } });
  context.replaceEquationWithLatex(doc, 5, 31, '$x$', false);
  assert.deepEqual(writes, [[5, 31, '$x$']]);
}

// Other fields, broken wrappers, and fields outside the selection remain untouched.
{
  const context = controller();
  const xml = '<w:p xmlns:w="' + nsW + '" xmlns:o="urn:schemas-microsoft-com:office:office">' +
    '<w:r><w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r></w:p>';
  let xmlReads = 0;
  const source = { Start: 5, End: 31, StoryType: 1, get WordOpenXML() { xmlReads++; return xml; } };
  const field = code => ({ Code: { Text: code }, InlineShape: { Range: source } });
  const fields = [null, field(' PAGE '), field(' EMBED Excel.Sheet.12 '), field(' EMBED Equation.DSMT4 '),
    field(' EMBED Equation.DSMT4Oops! '), { get Code() { throw Error('Stale field wrapper'); } }];
  const doc = { Fields: { Count: fields.length, Item: index => fields[index - 1] } };
  context.wps = { Application: { ActiveDocument: doc } };
  assert.equal(context.findAllEquationTargetsInRange({ Start: 40, End: 80, StoryType: 1 }, doc).length, 0);
  assert.equal(xmlReads, 0, 'outside fields do not export XML');
  assert.equal(context.findAllEquationTargetsInRange({ Start: 0, End: 40, StoryType: 2 }, doc).length, 0);
  assert.equal(xmlReads, 0, 'fields from another story do not export XML');
  assert.equal(context.findAllEquationTargetsInRange({ Start: 0, End: 40, StoryType: 1 }, doc).length, 1);
  assert.equal(xmlReads, 1, 'only the MathType EMBED field is inspected');
  const local = { Start: 0, End: 40, StoryType: 1,
    Fields: { Count: 1, Item: () => ({ Code: { Text: ' EMBED Equation.DSMT4 ' },
      InlineShape: { Range: { Start: 5, End: 31, StoryType: 1, WordOpenXML: '' } } }) } };
  assert.equal(context.findAllEquationTargetsInRange(local, doc).length, 1,
    'empty local field XML must allow a working document field wrapper');
}

// Single-equation collapsed-cursor Toggle LaTeX sends explicit flat_opc_omml / flat_opc_mathtype.
for (const isOmml of [true, false]) {
  const c = controller();
  const sentFroms = [];
  const eqXml = isOmml
    ? '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></pkg:xmlData></pkg:part></pkg:package>'
    : '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '" xmlns:o="urn:schemas-microsoft-com:office:office"><w:r><w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r></w:p></pkg:xmlData></pkg:part></pkg:package>';
  const eqRange = {
    StoryType: 1, Start: 4,
    End: 5,
    WordOpenXML: eqXml,
    OMaths: { Count: isOmml ? 1 : 0, Item: () => ({ Range: { StoryType: 1, Start: 4, End: 5 } }) },
    InlineShapes: { Count: isOmml ? 0 : 1, Item: () => ({ Range: { StoryType: 1, Start: 4, End: 5 } }) },
  };
  const doc = plainTextDocument({
    Range(s, e) {
      return {
        StoryType: 1, Start: s, End: e, Font: {}, Text: '',
        OMaths: { Count: 0 }, InlineShapes: { Count: 0 },
        Select() {}, Delete() {}
      };
    }
  });
  const selection = { StoryType: 1, Start: 4, End: 4, Range: doc.Range(4, 4), Font: {}, Collapse() {} };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.findEquationTarget = () => eqRange;
  c.replaceEquationWithLatex = () => 7;
  c.ajaxPost = mockBridgeAjax(req => {
    sentFroms.push(req.from);
    return { status: 200, body: { result: 'x' } };
  });
  c.ToggleLatex();
  assert.deepEqual(sentFroms, [isOmml ? 'flat_opc_omml' : 'flat_opc_mathtype']);
}
console.log('WPS two-phase MathType-first + grouped OMML + explicit flat_opc tests passed');

// Table-cell multi-line OMML (2-line and 3-line cells ending in \r\u0007) and single-paragraph doc tails
// exclude the structural \r and trim extra breaks emitted by InsertXML(<w:p>).
for (const scenario of [
  {
    name: '2-line table cell ending in \\r\\u0007',
    lines: ['oooo', 'oooo'],
    cellSuffix: '\r\u0007After cell\r',
    expected: ['$eq1$', '$eq2$']
  },
  {
    name: '3-line table cell ending in \\r\\u0007',
    lines: ['A oooo', 'oooo', 'B oooo'],
    cellSuffix: '\r\u0007Next row\r',
    expected: ['A $eq1$', '$eq2$', 'B $eq3$']
  },
  {
    name: 'single-paragraph document tail',
    lines: ['Head oooo tail'],
    cellSuffix: '\r',
    expected: ['Head $eq1$ tail']
  }
]) {
  const c = controller();
  let eqCounter = 0;
  const paragraphs = scenario.lines.map(lineText => {
    const tokens = [];
    const idx = lineText.indexOf('oooo');
    if (idx >= 0) {
      eqCounter++;
      tokens.push({ id: 'eq' + eqCounter, start: idx, end: idx + 4 });
    }
    return { text: lineText, tokens };
  });

  function buildParagraphRecords() {
    let offset = 0;
    return paragraphs.map((p, idx) => {
      const start = offset;
      const isLast = idx === paragraphs.length - 1;
      const trail = isLast ? scenario.cellSuffix : '\r';
      const contentEnd = start + p.text.length;
      const paraEnd = isLast
        ? start + p.text.length + (scenario.cellSuffix.startsWith('\r\u0007') ? 2 : 1)
        : contentEnd + 1;
      offset = contentEnd + trail.length;
      return { para: p, start, contentEnd, paraEnd, trail, isLast };
    });
  }

  let tailAfterCell = scenario.cellSuffix;
  function fullText() {
    let out = '';
    for (let i = 0; i < paragraphs.length; i++) {
      out += paragraphs[i].text + (i === paragraphs.length - 1 ? tailAfterCell : '\r');
    }
    return out;
  }

  function buildParaXml(para) {
    let body = '';
    let pos = 0;
    for (const tok of para.tokens) {
      if (tok.start > pos) {
        body += '<w:r><w:t xml:space="preserve">' + para.text.slice(pos, tok.start) + '</w:t></w:r>';
      }
      body += '<m:oMath><m:r><m:t>' + tok.id + '</m:t></m:r></m:oMath>';
      pos = tok.end;
    }
    if (pos < para.text.length) {
      body += '<w:r><w:t xml:space="preserve">' + para.text.slice(pos) + '</w:t></w:r>';
    }
    return '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
      '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '">' +
      '<w:body><w:p>' + body + '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  }

  function renderXmlToPara(xml) {
    const tree = new DOMParser().parseFromString(xml, 'application/xml');
    const pNode = tree.getElementsByTagNameNS(nsW, 'p')[0];
    let rebuilt = '';
    const nextTokens = [];
    for (let ci = 0; ci < pNode.childNodes.length; ci++) {
      const child = pNode.childNodes[ci];
      if (child.localName === 'oMath') {
        const idNode = child.getElementsByTagNameNS(nsM, 't')[0];
        const id = idNode ? idNode.textContent : 'om';
        const sPos = rebuilt.length;
        rebuilt += 'oooo';
        nextTokens.push({ id, start: sPos, end: rebuilt.length });
      } else if (child.localName === 'r') {
        const ts = child.getElementsByTagNameNS(nsW, 't');
        for (let ti = 0; ti < ts.length; ti++) rebuilt += ts[ti].textContent;
      }
    }
    return { text: rebuilt, tokens: nextTokens };
  }

  const doc = plainTextDocument({
    get Content() { return { End: fullText().length }; },
    Range(start, end) {
      if (start === undefined) return { StoryType: 1, End: fullText().length };
      const records = buildParagraphRecords();
      function findRecord(off) {
        return records.find(r => off >= r.start && off < r.paraEnd) || records[records.length - 1];
      }
      function collectOmaths() {
        const out = [];
        for (const r of records) {
          for (const tok of r.para.tokens) {
            const gStart = r.start + tok.start;
            const gEnd = r.start + tok.end;
            if (gStart >= start && gEnd <= end) {
              out.push({
                Range: {
                  StoryType: 1, Start: gStart, End: gEnd,
                  WordOpenXML: '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><m:oMath><m:r><m:t>' + tok.id + '</m:t></m:r></m:oMath></w:p></pkg:xmlData></pkg:part></pkg:package>'
                },
                ParentOMathPara: null
              });
            }
          }
        }
        return { Count: out.length, Item: idx => out[idx - 1] };
      }
      return {
        StoryType: 1, Start: start, End: end, Font: {},
        get Text() { return fullText().slice(start, end); },
        get WordOpenXML() {
          const rec = findRecord(start);
          const tok = rec.para.tokens.find(t => rec.start + t.start === start && rec.start + t.end === end);
          if (tok) {
            return '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:p xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><m:oMath><m:r><m:t>' + tok.id + '</m:t></m:r></m:oMath></w:p></pkg:xmlData></pkg:part></pkg:package>';
          }
          return buildParaXml(rec.para);
        },
        get OMaths() { return collectOmaths(); },
        Paragraphs: {
          Item() {
            const rec = findRecord(start);
            return {
              StoryType: 1,
              Range: {
                StoryType: 1, Start: rec.start, End: rec.paraEnd,
                get WordOpenXML() { return buildParaXml(rec.para); },
                get OMaths() {
                  const om = rec.para.tokens.map(t => ({
                    Range: { StoryType: 1, Start: rec.start + t.start, End: rec.start + t.end }
                  }));
                  return { Count: om.length, Item: idx => om[idx - 1] };
                }
              }
            };
          }
        },
        InsertXML(xml) {
          const rec = findRecord(start);
          if (rec.isLast) {
            // Simulate WPS Writer: InsertXML(<w:p>) on the content range before \r\u0007 or final \r
            // replaces the content and emits an extra trailing \r before the structural \r.
            assert.equal(start, rec.start, scenario.name + ': must start at paragraph start');
            assert.equal(end, rec.contentEnd, scenario.name + ': must exclude structural \\r');
            const parsed = renderXmlToPara(xml);
            rec.para.text = parsed.text + '\r';
            rec.para.tokens = parsed.tokens;
          } else {
            const parsed = renderXmlToPara(xml);
            rec.para.text = parsed.text;
            rec.para.tokens = parsed.tokens;
          }
        },
        Delete() {
          const rec = findRecord(start);
          const localStart = start - rec.start;
          const localEnd = end - rec.start;
          if (localStart >= 0 && localEnd <= rec.para.text.length) {
            rec.para.text = rec.para.text.slice(0, localStart) + rec.para.text.slice(localEnd);
          }
        },
        Select() {}
      };
    }
  });
  const selEnd = scenario.cellSuffix.startsWith('\r\u0007')
    ? paragraphs.reduce((acc, p, idx) => acc + p.text.length + (idx < paragraphs.length - 1 ? 1 : 2), 0)
    : fullText().length;
  const selection = { StoryType: 1, Start: 0, End: selEnd, Text: fullText().slice(0, selEnd), Range: doc.Range(0, selEnd) };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  const alerts = [];
  c.alert = msg => alerts.push(msg);
  c.ajaxPost = mockBridgeAjax(item => {
    const id = /<m:t>([^<]+)<\/m:t>/.exec(item.data)[1];
    return { status: 200, body: { result: id } };
  });
  c.ToggleLatex();
  assert.equal(fullText(), scenario.expected.join('\r') + scenario.cellSuffix, scenario.name + ': clean replacement with no duplicated line');
  assert.equal(doc.Range(0, fullText().length).OMaths.Count, 0, scenario.name + ': no remaining OMML');
  assert.deepEqual(alerts, []);
}
console.log('WPS table-cell and single-paragraph OMML Toggle LaTeX tests passed');

// MCE-aware top-level visible <m:oMath> traversal and multi-equation <m:oMathPara> replacement.
{
  const c = controller();
  const nsMc = 'http://schemas.openxmlformats.org/markup-compatibility/2006';

  // 1. Nested <m:oMath> inside an <m:oMathPara> and another top-level <m:oMath> after it:
  //    ordinal 0 must replace the whole <m:oMathPara>, and ordinal 1 must hit the second top-level <m:oMath>.
  const nestedPkg = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p>' +
    '<m:oMathPara><m:oMath><m:r><m:t>outer</m:t></m:r><m:oMath><m:r><m:t>inner</m:t></m:r></m:oMath></m:oMath></m:oMathPara>' +
    '<m:oMath><m:r><m:t>second</m:t></m:r></m:oMath>' +
    '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  const nestedConverted = c.ommlPackageToPlainText(nestedPkg, [
    { ordinal: 0, latex: '$$outer$$' },
    { ordinal: 1, latex: '$second$' }
  ]);
  const nestedTree = new DOMParser().parseFromString(nestedConverted, 'application/xml');
  assert.equal(nestedTree.getElementsByTagNameNS(nsM, 'oMathPara').length, 0, 'single oMathPara with nested oMath must be unwrapped');
  assert.equal(nestedTree.getElementsByTagNameNS(nsM, 'oMath').length, 0);
  assert.deepEqual(
    Array.from(nestedTree.getElementsByTagNameNS(nsW, 't'), node => node.textContent),
    ['$$outer$$', '$second$']
  );

  // 2. <mc:AlternateContent>: skip Requires="mtype" Choice, keep Requires="w14" Choice.
  const mcePkg = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '" xmlns:mc="' + nsMc + '" xmlns:mtype="urn:mathtype:oleobject">' +
    '<w:body><w:p>' +
    '<mc:AlternateContent>' +
    '<mc:Choice Requires="mtype"><m:oMath><m:r><m:t>hidden_choice</m:t></m:r></m:oMath></mc:Choice>' +
    '<mc:Fallback><m:oMath><m:r><m:t>visible_fallback</m:t></m:r></m:oMath></mc:Fallback>' +
    '</mc:AlternateContent>' +
    '<mc:AlternateContent>' +
    '<mc:Choice Requires="w14"><m:oMath><m:r><m:t>visible_w14</m:t></m:r></m:oMath></mc:Choice>' +
    '<mc:Fallback><m:oMath><m:r><m:t>hidden_fallback</m:t></m:r></m:oMath></mc:Fallback>' +
    '</mc:AlternateContent>' +
    '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  const mceConverted = c.ommlPackageToPlainText(mcePkg, [
    { ordinal: 0, latex: '$fb$' },
    { ordinal: 1, latex: '$w14$' }
  ]);
  assert.ok(mceConverted.includes('hidden_choice'), 'inactive Requires="mtype" choice must not be indexed');
  assert.ok(mceConverted.includes('hidden_fallback'), 'inactive fallback behind w14 choice must not be indexed');
  assert.ok(!mceConverted.includes('visible_fallback'));
  assert.ok(!mceConverted.includes('visible_w14'));
  const mceTree = new DOMParser().parseFromString(mceConverted, 'application/xml');
  assert.deepEqual(
    Array.from(mceTree.getElementsByTagNameNS(nsW, 't'), node => node.textContent),
    ['$fb$', '$w14$']
  );

  // 3. Multi-equation <m:oMathPara>: replacing middle or all equations must never leave <w:r> inside <m:oMathPara>.
  const multiParaPkg = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p>' +
    '<m:oMathPara><m:oMathParaPr><m:jc m:val="center"/></m:oMathParaPr>' +
    '<m:oMath><m:r><m:t>e1</m:t></m:r></m:oMath>' +
    '<m:oMath><m:r><m:t>e2</m:t></m:r></m:oMath>' +
    '<m:oMath><m:r><m:t>e3</m:t></m:r></m:oMath>' +
    '</m:oMathPara>' +
    '</w:p></w:body></w:document></pkg:xmlData></pkg:part></pkg:package>';
  const midOnly = c.ommlPackageToPlainText(multiParaPkg, 1, '$$e2$$');
  const midTree = new DOMParser().parseFromString(midOnly, 'application/xml');
  const omathParas = Array.from(midTree.getElementsByTagNameNS(nsM, 'oMathPara'));
  assert.equal(omathParas.length, 2, 'splitting middle equation yields two valid oMathPara containers');
  for (const paraEl of omathParas) {
    for (let ci = 0; ci < paraEl.childNodes.length; ci++) {
      assert.notEqual(paraEl.childNodes[ci].localName, 'r', 'w:r must never be a direct child of m:oMathPara');
    }
  }
  assert.equal(midTree.getElementsByTagNameNS(nsM, 'oMath').length, 2);
  assert.equal(midTree.getElementsByTagNameNS(nsW, 't')[0].textContent, '$$e2$$');

  const allReplaced = c.ommlPackageToPlainText(multiParaPkg, [
    { ordinal: 0, latex: '$$e1$$' },
    { ordinal: 1, latex: '$$e2$$' },
    { ordinal: 2, latex: '$$e3$$' }
  ]);
  const allTree = new DOMParser().parseFromString(allReplaced, 'application/xml');
  assert.equal(allTree.getElementsByTagNameNS(nsM, 'oMathPara').length, 0);
  assert.deepEqual(
    Array.from(allTree.getElementsByTagNameNS(nsW, 't'), node => node.textContent),
    ['$$e1$$', '$$e2$$', '$$e3$$']
  );
}
console.log('WPS MCE-aware OMML traversal and multi-oMathPara tests passed');

// Deduplication using effective [start, sourceEnd] bounds, duplicate EMBED suppression,
// full sourceEnd replacement when target.InlineShapes is empty, and Phase 2 reconciliation.
{
  const c = controller();
  const fieldBody = '\u0013 EMBED Equation.DSMT4 \u0014#\u0015';
  const fieldStart = 4;
  const fieldEnd = fieldStart + fieldBody.length;
  const mtXmlStr = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:p xmlns:w="' + nsW + '" xmlns:o="urn:schemas-microsoft-com:office:office"><w:r><w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r></w:p>' +
    '</pkg:xmlData></pkg:part></pkg:package>';
  let fieldXmlReads = 0;

  // Case 1: InlineShape [fieldStart..fieldEnd] + overlapping OMath inside [fieldStart+4..fieldStart+10] + EMBED field [fieldStart..fieldEnd]
  const shapeRange = { StoryType: 1, Start: fieldStart, End: fieldEnd, WordOpenXML: mtXmlStr };
  const fieldRange = {
    StoryType: 1, Start: fieldStart, End: fieldEnd,
    get WordOpenXML() { fieldXmlReads++; return mtXmlStr; }
  };
  const overlapOmath = {
    Range: { StoryType: 1, Start: fieldStart + 4, End: fieldStart + 10, WordOpenXML: '<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>' },
    ParentOMathPara: null
  };
  const doc1 = {
    InlineShapes: { Count: 1, Item: () => ({ Type: 1, OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: shapeRange }) },
    OMaths: { Count: 1, Item: () => overlapOmath },
    Fields: { Count: 1, Item: () => ({ Code: { StoryType: 1, Start: fieldStart + 1, End: fieldEnd - 3, Text: ' EMBED Equation.DSMT4 ' }, Result: { StoryType: 1, Start: fieldEnd - 2, End: fieldEnd - 1 }, InlineShape: { Range: fieldRange } }) }
  };
  const sel1 = { StoryType: 1, Start: 0, End: fieldEnd + 5 };
  const targets1 = c.findAllEquationTargetsInRange(sel1, doc1);
  assert.equal(targets1.length, 1, 'dual/overlapping InlineShape + OMath + EMBED field must deduplicate to 1 target');
  assert.equal(targets1[0].isOmml, false);
  assert.equal(targets1[0].sourceEnd, fieldEnd);
  assert.equal(fieldXmlReads, 0, 'known InlineShape overlapping field must suppress duplicate XML export/parse');

  // Case 2: Marker-sized InlineShape inside wider EMBED field [fieldStart..fieldEnd] keeps the full field span.
  let subFieldXmlReads = 0;
  const subShapeRange = { StoryType: 1, Start: fieldEnd - 2, End: fieldEnd - 1, WordOpenXML: mtXmlStr };
  const wideFieldRange = {
    StoryType: 1, Start: fieldStart, End: fieldEnd,
    get WordOpenXML() { subFieldXmlReads++; return mtXmlStr; }
  };
  const doc2 = {
    InlineShapes: { Count: 1, Item: () => ({ Type: 1, OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: subShapeRange }) },
    OMaths: { Count: 0 },
    Fields: { Count: 1, Item: () => ({ Code: { StoryType: 1, Start: fieldStart + 1, End: fieldEnd - 3, Text: ' EMBED Equation.DSMT4 ' }, Result: { StoryType: 1, Start: fieldEnd - 2, End: fieldEnd - 1 }, InlineShape: { Range: wideFieldRange } }) }
  };
  const targets2 = c.findAllEquationTargetsInRange(sel1, doc2);
  assert.equal(targets2.length, 1);
  assert.equal(targets2[0].start, fieldStart);
  assert.equal(targets2[0].sourceEnd, fieldEnd, 'wider EMBED field must win over inner sub-range InlineShape');
  assert.equal(subFieldXmlReads, 0, 'overlapping InlineShape inside field must suppress redundant XML parsing');
}

// Case 3: Full sourceEnd replacement when target.InlineShapes is empty (Linux WPS) + ZWNJ + Phase 2 boundary reconciliation.
{
  const c = controller();
  const fieldBody = '\u0013 EMBED Equation.DSMT4 \u0014#\u0015';
  const prefix = 'See ';
  const mid = '\u200c + ';
  const omml1Text = 'OOOO';
  const outsideGap = ' outside ';
  const omml2Text = 'OOOO';
  let docText = prefix + fieldBody + mid + omml1Text + outsideGap + omml2Text;
  const mtStart = prefix.length;
  const mtEnd = mtStart + fieldBody.length;
  const om1Start = mtEnd + mid.length;
  const om1End = om1Start + omml1Text.length;
  const om2Start = om1End + outsideGap.length;
  const om2End = om2Start + omml2Text.length;

  let tokens = [
    { kind: 'mt', id: 'mt1', start: mtStart, end: mtEnd },
    { kind: 'omml', id: 'om1', start: om1Start, end: om1End },
    { kind: 'omml', id: 'om2', start: om2Start, end: om2End }
  ];

  const mtPkg = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:p xmlns:w="' + nsW + '" xmlns:o="urn:schemas-microsoft-com:office:office"><w:r><w:object><o:OLEObject id="mt1" ProgID="Equation.DSMT4"/></w:object></w:r></w:p>' +
    '</pkg:xmlData></pkg:part></pkg:package>';
  function omPkg(id) {
    return '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
      '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p><m:oMath><m:r><m:t>' + id + '</m:t></m:r></m:oMath></w:p></w:body></w:document>' +
      '</pkg:xmlData></pkg:part></pkg:package>';
  }
  function shiftTokens(editStart, editEnd, newLen) {
    const delta = newLen - (editEnd - editStart);
    tokens = tokens
      .filter(tok => tok.end <= editStart || tok.start >= editEnd)
      .map(tok => tok.start >= editEnd
        ? Object.assign({}, tok, { start: tok.start + delta, end: tok.end + delta })
        : tok);
  }
  const doc = plainTextDocument({
    get Content() { return { End: docText.length }; },
    get InlineShapes() {
      const mt = tokens.filter(t => t.kind === 'mt').map(t => ({
        Type: 1, OLEFormat: { ProgID: 'Equation.DSMT4' },
        Range: doc.Range(t.start, t.end)
      }));
      return { Count: mt.length, Item: idx => mt[idx - 1] };
    },
    get OMaths() {
      const oms = tokens.filter(t => t.kind === 'omml').map(t => ({
        ParentOMathPara: null,
        Range: doc.Range(t.start, t.end)
      }));
      return { Count: oms.length, Item: idx => oms[idx - 1] };
    },
    Range(start = 0, end = docText.length) {
      return {
        StoryType: 1, Start: start, End: end, Font: {},
        // Simulate Linux WPS: range.InlineShapes is empty, forcing target.Text replacement on [start..end].
        InlineShapes: { Count: 0 },
        get OMaths() {
          const oms = tokens.filter(t => t.kind === 'omml' && t.start >= start && t.end <= end).map(t => ({
            ParentOMathPara: null,
            Range: doc.Range(t.start, t.end)
          }));
          return { Count: oms.length, Item: idx => oms[idx - 1] };
        },
        Paragraphs: {
          Item() {
            return {
              StoryType: 1,
              Range: {
                StoryType: 1, Start: 0, End: docText.length,
                get WordOpenXML() {
                  const oms = tokens.filter(t => t.kind === 'omml').map(t => '<m:oMath><m:r><m:t>' + t.id + '</m:t></m:r></m:oMath>').join('');
                  return '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
                    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p>' + oms + '</w:p></w:body></w:document>' +
                    '</pkg:xmlData></pkg:part></pkg:package>';
                },
                get OMaths() { return doc.OMaths; }
              }
            };
          }
        },
        get Text() { return docText.slice(start, end); },
        set Text(value) {
          docText = docText.slice(0, start) + value + docText.slice(end);
          shiftTokens(start, end, value.length);
        },
        get WordOpenXML() {
          const hit = tokens.find(t => t.start === start && t.end === end);
          if (hit) return hit.kind === 'mt' ? mtPkg : omPkg(hit.id);
          return mtPkg;
        },
        Delete() {
          docText = docText.slice(0, start) + docText.slice(end);
          shiftTokens(start, end, 0);
        },
        InsertXML(xml) {
          const tree = new DOMParser().parseFromString(xml, 'application/xml');
          const ts = Array.from(tree.getElementsByTagNameNS(nsW, 't'), n => n.textContent);
          assert.ok(ts.includes('$om1$'), 'only selected om1 must be replaced in paragraph XML');
          const om1 = tokens.find(t => t.id === 'om1');
          docText = docText.slice(0, om1.start) + '$om1$' + docText.slice(om1.end);
          shiftTokens(om1.start, om1.end, '$om1$'.length);
        },
        Select() {}
      };
    }
  });
  const sel = { StoryType: 1, Start: 0, End: om1End, Text: docText.slice(0, om1End), Range: doc.Range(0, om1End) };
  c.wps = { Application: { ActiveDocument: doc, Selection: sel } };
  c.ensureBridgeRunning = cb => cb();
  const alerts = [];
  c.alert = msg => alerts.push(msg);
  c.ajaxPost = mockBridgeAjax(item => {
    const omMatch = /<m:t>([^<]+)<\/m:t>/.exec(item.data);
    const id = omMatch ? omMatch[1] : 'mt1';
    return { status: 200, body: { result: id } };
  });
  c.ToggleLatex();
  assert.equal(docText, 'See $mt1$ + $om1$ outside OOOO', 'full field replaced, inside ZWNJ cleaned, outside om2 untouched');
  assert.equal(tokens.length, 1);
  assert.equal(tokens[0].id, 'om2');
  assert.deepEqual(alerts, []);
}
console.log('WPS deduplication, full sourceEnd, and Phase 2 reconciliation tests passed');

// Live WPS Writer atomic 1-unit "\r\u0007" cell-end marker + >32-char suffix (surrogate pairs / cell markers).
{
  const c = controller();
  // Model WPS Writer: each element in `units` is 1 WPS range offset unit, even when its `.Text` is 2 UTF-16 chars
  // (e.g., surrogate-pair math char "𝑐" or atomic end-of-cell "\r\u0007").
  let units = ['𝑐', '+', '3', '\r\u0007', 'C', 'e', 'l', 'l', ' ', '2', '\r\u0007', '\r\u0007',
    ...'Mixed: MT1: $\\frac{x}{y}$ and tail padding beyond 32 units!'.split('')];
  let hasOmath = true;
  const ommlXml = '<pkg:package xmlns:pkg="' + nsPkgUri + '"><pkg:part pkg:name="/word/document.xml"><pkg:xmlData>' +
    '<w:document xmlns:w="' + nsW + '" xmlns:m="' + nsM + '"><w:body><w:p><m:oMath><m:r><m:t>c+3</m:t></m:r></m:oMath></w:p></w:body></w:document>' +
    '</pkg:xmlData></pkg:part></pkg:package>';
  const rewrittenXml = ommlXml.replace('<m:oMath><m:r><m:t>c+3</m:t></m:r></m:oMath>', '<w:r><w:t>$$c+3$$</w:t></w:r>');

  const doc = plainTextDocument({
    get Content() { return { End: units.length }; },
    Range(start = 0, end = units.length) {
      return {
        StoryType: 1, Start: start, End: end, Font: {},
        get Text() { return units.slice(start, end).join(''); },
        get WordOpenXML() { return hasOmath && start === 0 && end === 3 ? ommlXml : '<w:p/>'; },
        get OMaths() {
          const hit = hasOmath && start === 0 && end >= 3 ? [{ Range: { StoryType: 1, Start: 0, End: 3 } }] : [];
          return { Count: hit.length, Item: idx => hit[idx - 1] };
        },
        InsertXML() {
          // Must exclude atomic "\r\u0007" at unit [3..4]
          assert.equal(start, 0);
          assert.equal(end, 3);
          hasOmath = false;
          units.splice(0, 3, ...'$$c+3$$\r'.split(''));
        },
        Delete() {
          units.splice(start, end - start);
        }
      };
    }
  });
  assert.equal(c.trimTrailingBreaks(doc, 0, 4), 3, 'trimTrailingBreaks must strip 1-unit atomic \\r\\u0007');
  const paragraph = { StoryType: 1, Start: 0, End: 4, WordOpenXML: ommlXml };
  c.replaceOmmlParagraphXml(doc, paragraph, rewrittenXml, 1);
  assert.equal(units.slice(0, 9).join(''), '$$c+3$$\r\u0007C');
  assert.equal(hasOmath, false);
}
console.log('WPS atomic \\r\\u0007 cell-end marker and 32-unit suffix tests passed');

// Collapsed-cursor Toggle LaTeX failure ($\f|$) reports unified toggle_failed with 3 stats cells (Found/Converted/Skipped).
{
  const c = controller();
  const notices = [];
  const alerts = [];
  c.alert = message => alerts.push(message);
  const origNotify = c.notifyEqnTide;
  c.notifyEqnTide = options => {
    notices.push(options);
    return origNotify(options);
  };
  const docText = '$\\f$';
  const doc = plainTextDocument({
    get Content() { return { End: docText.length }; },
    Range(start = 0, end = docText.length) {
      return {
        StoryType: 1, Start: start, End: end, Font: { Size: 12 },
        get Text() { return docText.slice(start, end); },
        Paragraphs: { Count: 1, Item: () => ({ Range: { StoryType: 1, Start: 0, End: docText.length, Text: docText, Font: { Size: 12 } } }) }
      };
    }
  });
  const selection = {
    StoryType: 1, Start: 3, End: 3, Text: '', Font: { Size: 12 },
    Range: doc.Range(3, 3),
    Paragraphs: { Count: 1, Item: () => ({ Range: doc.Range(0, docText.length) }) }
  };
  c.wps = { Application: { ActiveDocument: doc, Selection: selection } };
  c.ensureBridgeRunning = cb => cb();
  c.ajaxPost = (url, body, cb) => {
    if (url.endsWith('/analyze/latex')) {
      cb(200, JSON.stringify({
        status: 'ok',
        matches: [{ utf16_start: 0, utf16_end: 4, raw: '$\\f$', latex: '\\f', delimiter: '$' }],
        enclosing_index: 0,
        is_bare_latex: false
      }));
      return;
    }
    if (url.endsWith('/convert/snippet')) {
      cb(422, JSON.stringify({ status: 'error', error: 'unsupported or invalid LaTeX command' }));
      return;
    }
    cb(200, JSON.stringify({ status: 'ok' }));
  };
  c.ToggleLatex();
  assert.equal(notices.length, 1);
  assert.equal(notices[0].code, 'toggle_failed');
  assert.equal(notices[0].level, 'error');
  assert.deepEqual(JSON.parse(JSON.stringify(notices[0].stats)), { found: 1, converted: 0, skipped: 1 });
  assert.equal(notices[0].detail, 'unsupported or invalid LaTeX command');
  assert.match(alerts[0], /Found: 1\nConverted: 0\nSkipped \/ Errors: 1/);
}
console.log('WPS collapsed-cursor Toggle LaTeX single-failure stats parity test passed');

require("./helpers/i18n").verifyOfflineNotices(controller());
