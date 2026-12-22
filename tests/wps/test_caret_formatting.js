const { loadEntry } = require('./entry_scripts');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function controller() {
  const context = vm.createContext({ console, alert(message) { throw Error(message); } });
  loadEntry(context, path.join(__dirname, '../../addins/wps-docs'));
  context.wpsLog = () => {};
  context.ajaxPost = () => {};
  return context;
}

function fixture(content, fonts = {}) {
  const defaults = { Name: 'Arial', Size: 13, Bold: 0, Italic: 0 };
  const document = {
    Content: { End: content.length },
    Range(start, end) {
      return {
        StoryType: 1, Document: document, Start: start, End: end,
        Text: content.slice(start, end), Font: fonts[start] || defaults,
        InlineShapes: { Count: content[start] === '\x01' ? 1 : 0 },
        OMaths: { Count: 0 }, Fields: { Count: 0 },
        Paragraphs: { Item() { return { StoryType: 1, Range: {
          StoryType: 1, Start: 0, End: content.length, Style: { Font: defaults }
        } }; } }
      };
    }
  };
  return document;
}

{
  const context = controller();
  const font = { Name: 'Times New Roman', Size: 72, Bold: -1, Italic: 0 };
  const snapshot = context.captureContinuationFont(font);
  font.Size = 13;
  assert.equal(snapshot.Size, 72, 'snapshot must not be a live Font object');
  const invalid = { Name: '', Size: 9999999, Bold: 9999999,
    get Italic() { throw Error('unsupported'); } };
  assert.equal(Object.keys(context.captureContinuationFont(invalid)).length, 0);
}

{
  const context = controller();
  const large = { Name: 'Times New Roman', Size: 72, Bold: -1, Italic: -1 };
  const small = { Name: 'Arial', Size: 24, Bold: 0, Italic: 0 };
  const document = fixture('A\x01\u200cB\r', { 0: large, 3: small });
  assert.equal(context.continuationFontForRange(document.Range(1, 3), true).Size, 72);
  assert.equal(context.continuationFontForRange(document.Range(0, 3), true).Size, 24);
  const standalone = fixture('\x01\u200c\r');
  assert.equal(context.continuationFontForRange(standalone.Range(0, 1), true).Size, 13);
  const fieldDoc = fixture('Acode\x01\r', { 0: large });
  const originalRange = fieldDoc.Range;
  fieldDoc.Range = (start, end) => {
    const range = originalRange(start, end);
    if (start >= 1 && start < 5) range.Fields = {
      Count: 1, Item() { return { Code: { StoryType: 1, Start: 2 }, Result: { End: 5 } }; }
    };
    return range;
  };
  assert.equal(context.continuationFontForRange(fieldDoc.Range(5, 6), true).Size, 72);
}

// Simulate host import inheriting 13pt at both paragraph end and between text.
for (const content of ['See \r', 'See tiếp\r']) {
  const context = controller();
  const font = { Name: 'Times New Roman', Size: 72, Bold: -1, Italic: -1 };
  const document = fixture(content);
  const range = document.Range(4, 4);
  range.Font = font;
  const selection = { StoryType: 1, Start: 4, End: 4, Font: font, Range: range };
  context.wps = { Application: { ActiveDocument: document, Selection: selection } };
  const continuation = context.beginContinuationSession(range, false);
  context.InsertMathTypeEquation = data => {
    assert.equal(data.font_pt, 24);
    selection.Font = { Size: 13, Position: -5, Subscript: true, Superscript: true };
    return true; // Also represents a successful import without an optional shape handle.
  };
  context.HandleSessionResult({ status: 'ready', font_pt: 24,
    flat_opc: '<o:OLEObject ProgID="Equation.DSMT4"/>' }, continuation);
  assert.equal(selection.Font.Size, 72);
  assert.equal(selection.Font.Name, 'Times New Roman');
  assert.equal(selection.Font.Bold, -1);
  assert.equal(selection.Font.Italic, -1);
  assert.equal(selection.Font.Position, 0);
  assert.equal(selection.Font.Subscript, false);
  assert.equal(selection.Font.Superscript, false);
  assert.equal(context.g_currentAction, null);
  assert.equal(font.Size, 72, 'existing text must not be formatted');
}

{
  const context = controller();
  const document = fixture('text\r');
  const range = document.Range(4, 4);
  range.Font = { Size: 72 };
  const selection = { StoryType: 1, Start: 4, End: 4, Font: { Size: 72 } };
  context.wps = { Application: { ActiveDocument: document, Selection: selection } };
  const cancelled = context.beginContinuationSession(range, false);
  context.cancelPendingSession();
  range.Font = { Size: 24 };
  selection.Font.Size = 24;
  let current = context.beginContinuationSession(range, false);
  let imports = 0;
  context.InsertMathTypeEquation = () => { imports++; return true; };
  const result = { status: 'ready', flat_opc: '<o:OLEObject ProgID="Equation.DSMT4"/>' };
  context.HandleSessionResult(result, cancelled);
  assert.equal(imports, 0);
  context.wps.Application.ActiveDocument = {};
  context.HandleSessionResult(result, current);
  assert.equal(imports, 0);
  assert.equal(context.g_currentAction, null);
  context.wps.Application.ActiveDocument = document;
  current = context.beginContinuationSession(range, false);
  context.HandleSessionResult(result, current);
  assert.equal(selection.Font.Size, 24);
  const failure = context.beginContinuationSession(range, false);
  context.InsertMathTypeEquation = () => false;
  const alerts = [];
  context.alert = message => alerts.push(message);
  context.HandleSessionResult(result, failure);
  assert.equal(alerts.length, 1);
  assert.match(alerts[0], /^Failed to insert equation\.\n\nFailed to insert MathType OLE/);
  assert.equal(context.g_currentAction, null);
  const cancellation = context.beginContinuationSession(range, false);
  context.HandleSessionResult({ status: 'cancelled' }, cancellation);
  assert.equal(context.g_currentAction, null);
}

console.log('WPS continuation formatting tests passed');

// WPS can return a new JavaScript wrapper for ActiveDocument on every read.
{
  const context = controller();
  const document = fixture('Text here', { 4: { Size: 72 } });
  const selection = { StoryType: 1, Start: 4, End: 4, Range: document.Range(4, 4), Font: { Size: 72 } };
  context.wps = { Application: { Selection: selection,
    get ActiveDocument() { return { ...document, FullName: '/tmp/font-test.docx', Windows: { Item() { return { Hwnd: 172 }; } } }; } } };
  let launch = null;
  let wait = null;
  let payload = null;
  context.ensureBridgeRunning = callback => callback();
  context.ajaxPost = (url, body, callback) => {
    payload = JSON.parse(body);
    callback(200, JSON.stringify({ status: 'ok', session_id: 'font-session' }));
  };
  context.LaunchDesktopEditor = session => { launch = session; };
  context.WaitSession = (session, callback) => { wait = callback; };
  context.InsertEquation();
  assert.equal(launch, 'font-session', 'fresh host wrappers must not block opening the editor');
  assert.equal(payload.font_pt, 72);
  context.InsertMathTypeEquation = () => {
    selection.Font = { Size: 13 };
    return true;
  };
  wait({ status: 'ready', flat_opc: '<o:OLEObject ProgID="Equation.DSMT4"/>' });
  assert.equal(selection.Font.Size, 72);
}

// Exercise the Toggle TeX entry point through the conversion callback.
{
  const context = controller();
  const document = fixture('See $x$\r', { 4: { Name: 'Arial', Size: 72, Bold: -1, Italic: 0 } });
  const selection = { StoryType: 1, Start: 5, End: 5, Range: document.Range(5, 5), Font: { Size: 72 } };
  context.wps = { Application: { ActiveDocument: document, Selection: selection } };
  context.detectEnclosingLatexAtCursor = (_doc, _sel, callback) => callback(null, {
    range: document.Range(4, 7), text: '$x$', latex: 'x', start: 4, end: 7, strictlyInside: true
  });
  context.ensureBridgeRunning = callback => callback();
  context.ajaxPost = (url, body, callback) => callback(200, JSON.stringify({ result: '<package/>' }));
  context.insertMathTypeAtDocRange = () => {
    selection.Start = 7;
    selection.End = 7;
    selection.Font = { Size: 13 };
    return {};
  };
  context.refreshToggleScreen = () => {};
  context.ToggleLatex();
  assert.equal(selection.Font.Size, 72);
  assert.equal(selection.Font.Bold, -1);
}
console.log('WPS Insert wrapper identity and Toggle TeX continuation tests passed');

// Font inheritance after navigating away must come from persisted document XML.
{
  const { DOMParser, XMLSerializer } = require('@xmldom/xmldom');
  const context = controller();
  const namespace = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
  const source = `<w:document xmlns:w="${namespace}" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p>` +
    '<w:r><w:rPr><w:sz w:val="144"/></w:rPr><w:t>See </w:t></w:r>' +
    '<w:r><w:rPr><w:position w:val="-38"/><w:sz w:val="26"/></w:rPr>' +
    '<w:object><o:OLEObject ProgID="Equation.DSMT4"/></w:object></w:r>' +
    '<w:r><w:rPr><w:sz w:val="26"/></w:rPr><w:t>suffix</w:t></w:r>' +
    '</w:p></w:body></w:document>';
  const snapshot = { Name: 'A&B "Text"', Size: 72, Bold: -1, Italic: 0 };
  const persisted = context.persistMathTypeContinuation(source, snapshot);
  const tree = new DOMParser().parseFromString(persisted, 'application/xml');
  const runs = tree.getElementsByTagNameNS(namespace, 'r');
  assert.equal(runs.length, 3, 'font persistence must not swallow adjacent runs');
  assert.equal(runs[0].textContent, 'See ');
  assert.equal(runs[2].textContent, 'suffix');
  const properties = runs[1].getElementsByTagNameNS(namespace, 'rPr')[0];
  const value = name => properties.getElementsByTagNameNS(namespace, name)[0].getAttributeNS(namespace, 'val');
  assert.equal(value('sz'), '144');
  assert.equal(value('szCs'), '144');
  assert.equal(properties.getElementsByTagNameNS(namespace, 'sz').length, 1);
  assert.equal(value('position'), '-38', 'equation baseline must remain unchanged');
  assert.equal(value('b'), '1');
  assert.equal(value('i'), '0');
  assert.equal(properties.getElementsByTagNameNS(namespace, 'rFonts')[0].getAttributeNS(namespace, 'ascii'), snapshot.Name);
  assert.equal(runs[2].getElementsByTagNameNS(namespace, 'sz')[0].getAttributeNS(namespace, 'val'), '26');
  // Navigation and save/reopen both discard transient Selection.Font state.
  const reopened = new DOMParser().parseFromString(new XMLSerializer().serializeToString(tree), 'application/xml');
  const objectRun = reopened.getElementsByTagNameNS(namespace, 'object')[0].parentNode;
  assert.equal(Number(objectRun.getElementsByTagNameNS(namespace, 'sz')[0].getAttributeNS(namespace, 'val')) / 2, 72);
  assert.equal(context.persistMathTypeContinuation(persisted, snapshot), persisted, 'format persistence is idempotent');
}
console.log('WPS persisted object-run font and navigation inheritance tests passed');
