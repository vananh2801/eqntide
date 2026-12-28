const { loadEntry } = require('./entry_scripts');
// Run via npm test --prefix tests/wps. No WPS process is controlled by this test.
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const { DOMParser } = require('@xmldom/xmldom');
function setup(options = {}) {
  let nextTimer = 0;
  const jobs = new Map();
  const calls = [];
  const editCalls = [];
  const listeners = new Map();
  const requests = [];
  const platform = options.platform || 'Linux x86_64';
  const capabilitiesResponse = options.capabilitiesResponse;
  const existingFiles = new Set(options.existingFiles || []);
  const addInsList = options.addIns || [];

  class MockXhr {
    open(method, url) { this.method = method; this.url = url; this.headers = {}; }
    setRequestHeader(k, v) { this.headers[k] = v; }
    send(body) {
      requests.push({ method: this.method, url: this.url, headers: this.headers, body });
      if (this.url.endsWith('/dialog/notify')) {
        this.readyState = 4;
        this.status = 202;
        this.responseText = '{}';
        if (typeof this.onreadystatechange === 'function') this.onreadystatechange();
        return;
      }
      if (this.url.endsWith('/host/capabilities') && capabilitiesResponse !== undefined) {
        this.readyState = 4;
        this.status = capabilitiesResponse.status;
        this.responseText = capabilitiesResponse.body;
        if (typeof this.onreadystatechange === 'function') this.onreadystatechange();
      }
    }
  }

  const eventApi = {
    Cancel: false,
    AddApiEventListener(name, fn) { listeners.set(name, fn); }
  };

  const c = vm.createContext({
    console: { log() {}, warn() {} },
    navigator: { platform },
    XMLHttpRequest: MockXhr,
    window: { EQNTIDE_BRIDGE_TOKEN: 'test-token' },
    setTimeout(fn) { const id = ++nextTimer; jobs.set(id, fn); return id; },
    clearTimeout(id) { jobs.delete(id); },
    atob: value => Buffer.from(value, 'base64').toString('latin1')
  });
  loadEntry(c, path.join(__dirname, '../../addins/wps-docs'));
  jobs.clear();
  c.wpsLog = () => {};
  c.EditEquation = action => {
    editCalls.push(action);
    c.finishOfficeAction(action, 'completed', false);
  };
  const ribbon = { ActivateTab(id) { calls.push(id); }, InvalidateControl() {} };
  const doc = {
    FullName: '/sample.docx',
    Content: { Start: 0, End: 100 },
    Range(start, end) {
      return {
        StoryType: 1,
        Start: start,
        End: end,
        Text: '',
        Font: { Name: 'Times New Roman', Size: 12, Position: 0 },
        Duplicate: null
      };
    }
  };
  c.wps = {
    ApiEvent: eventApi,
    FileSystem: {
      Exists: p => existingFiles.has(p)
    },
    Application: {
      ActiveDocument: doc,
      Selection: null,
      AddIns: {
        Count: addInsList.length,
        Item: idx => addInsList[idx - 1]
      }
    }
  };
  c.OnAddinLoad(ribbon);

  function makeSelection(kind, start = 5) {
    let xmlReads = 0;
    const range = {
      StoryType: 1,
      Start: start,
      End: start + 1,
      Text: 'x',
      Font: { Name: 'Times New Roman', Size: 12, Position: 0 },
      get WordOpenXML() {
        xmlReads++;
        if (kind === 'xml-ole') return '<o:OLEObject ProgID="Equation.3"/>';
        if (kind === 'ole-and-tagged') return '<v:shape alt="EqnTide equation"/><o:OLEObject ProgID="Equation.DSMT4"/>';
        if (kind === 'emf' || kind === 'plain-emf') {
          return '<pkg:binaryData>' + Buffer.from(kind === 'emf' ? '\x00AppsMFCC\x01' : 'ordinary EMF').toString('base64') + '</pkg:binaryData>';
        }
        return '';
      }
    };
    range.Duplicate = range;
    const picture = { Type: 3, Range: range };
    if (kind === 'tagged') { picture.Type = 3; picture.AlternativeText = 'EqnTide equation'; }
    if (kind === 'ole') { picture.Type = 1; picture.OLEFormat = { ProgID: 'Equation.DSMT4' }; }
    if (kind === 'ole-and-tagged') {
      picture.Type = 1;
      picture.AlternativeText = 'EqnTide equation';
      picture.OLEFormat = { ProgID: 'Equation.DSMT4' };
    }
    if (kind === 'excel-ole') { picture.Type = 1; picture.OLEFormat = { ProgID: 'Excel.Sheet.12' }; }
    if (kind === 'xml-ole') { picture.Type = 1; }
    const selection = {
      StoryType: 1,
      Start: start,
      End: start + 1,
      Text: 'x',
      Font: { Name: 'Times New Roman', Size: 12, Position: 0 },
      Range: range,
      InlineShapes: { Count: 1, Item: () => picture },
      OMaths: { Count: 0 }
    };
    range.InlineShapes = selection.InlineShapes;
    range.OMaths = selection.OMaths;
    if (kind === 'cursor') { selection.End = start; range.End = start; }
    if (kind === 'paragraph') { selection.End = start + 200; range.End = start + 200; }
    if (kind === 'multiple') selection.InlineShapes.Count = 2;
    if (kind === 'omml') {
      selection.InlineShapes.Count = 0;
      selection.OMaths.Count = 1;
    }
    if (kind === 'plain-text') {
      selection.InlineShapes.Count = 0;
    }
    selection._xmlReads = () => xmlReads;
    c.wps.Application.Selection = selection;
    return selection;
  }

  function select(kind, start = 5) {
    const selection = makeSelection(kind, start);
    c.onWindowSelectionChange(selection);
    return selection;
  }

  function dblClick(kind, start = 5) {
    eventApi.Cancel = false;
    const selection = makeSelection(kind, start);
    listeners.get('WindowBeforeDoubleClick')(selection);
    return { selection, cancel: eventApi.Cancel };
  }

  function flush() { const batch = [...jobs.values()]; jobs.clear(); batch.forEach(fn => fn()); }
  return { c, ribbon, calls, editCalls, listeners, requests, eventApi, jobs, select, dblClick, flush };
}

// 1. Selecting any equation NEVER activates TabEqnTide.
for (const kind of ['tagged', 'ole', 'ole-and-tagged', 'xml-ole', 'emf', 'ordinary', 'plain-emf', 'cursor', 'paragraph', 'multiple', 'omml']) {
  const t = setup();
  t.select(kind);
  t.flush();
  assert.equal(t.calls.length, 0, `selecting ${kind} must not activate TabEqnTide`);
  assert.equal(t.editCalls.length, 0, `selecting ${kind} must not launch EditEquation`);
}

// 2. Linux WPS Writer double-click intercepts MathType OLE & EMF equations, skips OMML/text/ordinary.
for (const kind of ['tagged', 'ole', 'ole-and-tagged', 'xml-ole', 'emf']) {
  const t = setup({ platform: 'Linux x86_64' });
  const result = t.dblClick(kind);
  assert.equal(result.cancel, true, `Linux double-click ${kind} must cancel default`);
  assert.equal(t.editCalls.length, 0, 'EditEquation must be deferred asynchronously');
  t.flush();
  assert.equal(t.editCalls.length, 1, `Linux double-click ${kind} launches EditEquation`);
  assert.equal(t.calls.length, 0, 'double-click does not activate TabEqnTide');
}

for (const kind of ['ordinary', 'plain-emf', 'excel-ole', 'cursor', 'paragraph', 'multiple', 'omml', 'plain-text']) {
  const t = setup({ platform: 'Linux x86_64' });
  const result = t.dblClick(kind);
  assert.equal(result.cancel, false, `double-click ${kind} must leave Cancel false`);
  t.flush();
  assert.equal(t.editCalls.length, 0, `double-click ${kind} must not open EqnTide`);
  if (kind === 'plain-text' || kind === 'omml' || kind === 'excel-ole' || kind === 'cursor') {
    assert.equal(result.selection._xmlReads(), 0, `${kind} fast-path must not read WordOpenXML`);
  }
}

// 3. Windows WPS Writer with MathType installed yields on MathType OLE, still edits standalone EMF.
{
  const t = setup({
    platform: 'Win32',
    capabilitiesResponse: { status: 200, body: JSON.stringify({ mathtype_ole_installed: true }) }
  });
  const capReq = t.requests.find(r => r.url.endsWith('/host/capabilities'));
  assert.ok(capReq, 'Windows OnAddinLoad probes /host/capabilities');
  assert.equal(capReq.headers['X-EqnTide-Token'], 'test-token');

  for (const oleKind of ['ole', 'ole-and-tagged', 'xml-ole']) {
    const res = t.dblClick(oleKind);
    assert.equal(res.cancel, false, `Windows + MathType must yield on ${oleKind}`);
    t.flush();
    assert.equal(t.editCalls.length, 0, `Windows + MathType must not open EqnTide on ${oleKind}`);
  }
  for (const emfKind of ['tagged', 'emf']) {
    const res = t.dblClick(emfKind);
    assert.equal(res.cancel, true, `Windows + MathType still intercepts standalone ${emfKind}`);
    t.flush();
  }
  assert.equal(t.editCalls.length, 2);
}

// 4. Windows WPS Writer without MathType intercepts MathType OLE.
{
  const t = setup({
    platform: 'Win32',
    capabilitiesResponse: { status: 200, body: JSON.stringify({ mathtype_ole_installed: false }) }
  });
  const res = t.dblClick('ole');
  assert.equal(res.cancel, true);
  t.flush();
  assert.equal(t.editCalls.length, 1);
}

// 5. Windows cold-bridge fallback detects MathType via AddIns or standard install path.
{
  const withExe = setup({
    platform: 'Win32',
    existingFiles: ['C:\\Program Files (x86)\\MathType\\MathType.exe']
  });
  assert.equal(withExe.dblClick('ole').cancel, false, 'cold fallback yields when MathType.exe exists');

  const withAddin = setup({
    platform: 'Win32',
    addIns: [{ Name: 'MathType Commands 2016.dotm', Installed: true }]
  });
  assert.equal(withAddin.dblClick('ole').cancel, false, 'cold fallback yields when MathType add-in loaded');

  const withoutAny = setup({ platform: 'Win32' });
  assert.equal(withoutAny.dblClick('ole').cancel, true, 'cold fallback opens EqnTide when no MathType found');
  withoutAny.flush();
  assert.equal(withoutAny.editCalls.length, 1);
}

// 6. Busy action guard prevents concurrent double-click sessions.
{
  const t = setup({ platform: 'Linux x86_64' });
  const firstAction = t.c.beginOfficeAction('edit');
  assert.ok(firstAction);
  const res = t.dblClick('ole');
  assert.equal(res.cancel, false);
  t.flush();
  assert.equal(t.editCalls.length, 0);
  t.c.finishOfficeAction(firstAction, 'completed', false);
}

// No user-facing switch or storage callbacks remain.
const xml = new DOMParser().parseFromString(fs.readFileSync(path.join(__dirname, '../../addins/wps-docs/ribbon.xml'), 'utf8'), 'application/xml');
const toggle = Array.from(xml.getElementsByTagName('toggleButton')).find(n => n.getAttribute('id') === 'btnAutoEquationTab');
assert.equal(toggle, undefined);
assert.equal(setup().c.OnAutoEquationTab, undefined);
const toggleLatex = Array.from(xml.getElementsByTagName('button')).find(n => n.getAttribute('id') === 'btnToggleLatex');
assert.equal(toggleLatex.hasAttribute('label'), false);
assert.equal(toggleLatex.getAttribute('getLabel'), 'GetLabel');
assert.equal(toggleLatex.getAttribute('getScreentip'), 'GetScreentip');
assert.equal(toggleLatex.getAttribute('getSupertip'), 'GetSupertip');

// Ribbon GetImage resolves PNG assets; legacy upgrade & taskpane are removed.
{
  const { c } = setup();
  const expected = {
    btnInsertEquation: 'assets/icons/pencil-plus-32.png',
    btnEditEquation: 'assets/icons/edit-32.png',
    btnToggleLatex: 'assets/icons/tex-32.png',
    btnInsertTikz: 'assets/icons/photo-plus-32.png',
    btnEditTikz: 'assets/icons/photo-edit-32.png',
    btnToggleTikz: 'assets/icons/photo-code-32.png',
    btnBatchConverter: 'assets/icons/file-type-docx-32.png'
  };
  const buttons = Array.from(xml.getElementsByTagName('button')).map(n => n.getAttribute('id'));
  assert.deepEqual(buttons, Object.keys(expected));
  for (const [id, relPath] of Object.entries(expected)) {
    assert.equal(c.GetImage({ Id: id }), relPath, `GetImage(${id})`);
    assert.ok(fs.existsSync(path.join(__dirname, '../../addins/wps-docs', relPath)), `Missing ${relPath}`);
  }
  assert.equal(c.GetImage({ Id: 'btnUpgradeLegacy' }), 'assets/icon-32.png');
  assert.equal(c.GetImage({ Id: 'unknown' }), 'assets/icon-32.png');
  assert.equal(c.UpgradeLegacyEquations, undefined);
  assert.equal(c.OpenTaskpane, undefined);
  for (const removed of ['taskpane.html', 'taskpane.css', 'taskpane.js']) {
    assert.equal(fs.existsSync(path.join(__dirname, '../../addins/wps-docs', removed)), false, `${removed} must be removed`);
  }
}

// Bridge token header X-EqnTide-Token is sent on API calls (and skipped on /health).
{
  function makeXhrCtx(sourceRel) {
    const sent = [];
    class MockXhr {
      open(method, url) { this.method = method; this.url = url; this.headers = {}; }
      setRequestHeader(k, v) { this.headers[k] = v; }
      send() { sent.push({ method: this.method, url: this.url, headers: this.headers }); }
    }
    const ctx = vm.createContext({
      console,
      XMLHttpRequest: MockXhr,
      setTimeout() { return 1; },
      clearTimeout() {},
      setInterval() { return 1; },
      window: { addEventListener() {}, EQNTIDE_BRIDGE_TOKEN: 'secret-token-value' },
      document: { getElementById: () => ({ addEventListener() {} }) }
    });
    loadEntry(ctx, path.join(__dirname, '../../addins/wps-docs'));
    return { ctx, sent };
  }

  for (const rel of ['main.js']) {
    const { ctx, sent } = makeXhrCtx(rel);
    ctx.ajaxGet('http://127.0.0.1:17890/health', () => {});
    ctx.ajaxGet('http://127.0.0.1:17890/session/abc/wait', () => {});
    ctx.ajaxPost('http://127.0.0.1:17890/convert/snippet', '{}', () => {});
    assert.equal(sent[0].headers['X-EqnTide-Token'], undefined, `${rel} /health omits token`);
    assert.equal(sent[1].headers['X-EqnTide-Token'], 'secret-token-value', `${rel} GET includes token`);
    assert.equal(sent[2].headers['X-EqnTide-Token'], 'secret-token-value', `${rel} POST includes token`);
  }
}
console.log('WPS equation tab regression tests passed');


// Progress task pane polling stops when cleared or hidden, and Delete() clears g_toggleProgressPane.
{
  const storage = new Map();
  let intervalId = 0;
  const intervals = new Map();
  const docListeners = new Map();
  const winListeners = new Map();
  const pane = { DockPosition: 0, Visible: false, Height: 0, deleted: false, Delete() { this.deleted = true; } };
  const headChildren = [];
  const head = {
    appendChild(node) { headChildren.push(node); node.parentNode = head; },
    removeChild(node) {
      const idx = headChildren.indexOf(node);
      if (idx >= 0) headChildren.splice(idx, 1);
      node.parentNode = null;
    }
  };
  const ctx = vm.createContext({
    console: { log() {}, warn() {} },
    URL,
    location: { href: 'http://127.0.0.1:17890/wps-addin/index.html' },
    setTimeout(fn) { fn(); return 1; },
    clearTimeout() {},
    setInterval(fn) { const id = ++intervalId; intervals.set(id, fn); return id; },
    clearInterval(id) { intervals.delete(id); },
    wps: {
      PluginStorage: {
        getItem: key => storage.get(key),
        setItem: (key, val) => storage.set(key, val),
        removeItem: key => storage.delete(key)
      },
      CreateTaskPane: () => pane
    },
    window: { addEventListener: (name, fn) => winListeners.set(name, fn) },
    document: {
      hidden: false,
      head,
      createElement: () => ({}),
      getElementById: () => ({ textContent: '' }),
      addEventListener: (name, fn) => docListeners.set(name, fn)
    }
  });
  loadEntry(ctx, path.join(__dirname, '../../addins/wps-docs'));

  const progressTracker = ctx.createToggleProgress(10);
  progressTracker.update('Inserting', 0);
  assert.equal(pane.Visible, true);
  assert.ok(storage.get(ctx.TOGGLE_PROGRESS_KEY));

  // Simulate toggle-progress.html running scripts/progress.js while batch is active.
  vm.runInContext(fs.readFileSync(path.join(__dirname, '../../addins/wps-docs/scripts/progress.js'), 'utf8'), ctx);
  assert.equal(intervals.size, 1, 'progress.js starts polling while batch progress is active');

  progressTracker.clear();
  assert.equal(pane.Visible, false);
  assert.equal(pane.deleted, true);
  assert.equal(ctx.g_toggleProgressPane, null);
  for (const tick of intervals.values()) tick();
  assert.equal(intervals.size, 0, 'progress.js stops polling once storage key is cleared');

  // Re-arm on storage event, then stop on pagehide/visibilitychange.
  storage.set(ctx.TOGGLE_PROGRESS_KEY, 'Inserting (1 / 10)...');
  winListeners.get('storage')({ key: ctx.TOGGLE_PROGRESS_KEY });
  assert.equal(intervals.size, 1);
  ctx.document.hidden = true;
  docListeners.get('visibilitychange')();
  assert.equal(intervals.size, 0, 'visibilitychange stops polling when pane hides');

  // refreshBridgeToken cleans up injected <script> elements.
  ctx.g_bridgeToken = null;
  ctx.refreshBridgeToken(() => {}, true);
  assert.equal(headChildren.length, 1);
  headChildren[0].onload();
  assert.equal(headChildren.length, 0, 'token <script> node is removed after onload');
}

require("./helpers/i18n").verifyRibbon(setup().c, path.join(__dirname, "../../addins/wps-docs"));
