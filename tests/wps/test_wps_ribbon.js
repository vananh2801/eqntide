const { loadEntry } = require('./entry_scripts');
// Run via npm test --prefix tests/wps. No WPS process is controlled by this test.
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const { DOMParser } = require('@xmldom/xmldom');
function setup(saved = null) {
  let nextTimer = 0;
  const jobs = new Map();
  const storage = new Map(saved === null ? [] : [['eqntide.autoEquationTab', saved]]);
  const calls = [];
  const c = vm.createContext({
    console: { log() {}, warn() {} },
    setTimeout(fn) { const id = ++nextTimer; jobs.set(id, fn); return id; },
    clearTimeout(id) { jobs.delete(id); },
    localStorage: { getItem: key => storage.get(key), setItem: (key, value) => storage.set(key, value) },
    atob: value => Buffer.from(value, 'base64').toString('latin1')
  });
  loadEntry(c, path.join(__dirname, '../../addins/wps-docs'));
  jobs.clear();
  c.wpsLog = () => {};
  const ribbon = { ActivateTab(id) { calls.push(id); }, InvalidateControl() {} };
  c.wps = { Application: { ActiveDocument: { FullName: '/sample.docx' }, Selection: null } };
  c.OnAddinLoad(ribbon);
  function select(kind, start = 5) {
    const picture = { Range: { StoryType: 1, Start: start, End: start + 1, WordOpenXML: '' } };
    if (kind === 'tagged') picture.AlternativeText = 'EqnTide equation';
    if (kind === 'ole') picture.OLEFormat = { ProgID: 'Equation.DSMT4' };
    if (kind === 'xml-ole') picture.Range.WordOpenXML = '<o:OLEObject ProgID="Equation.3"/>';
    if (kind === 'emf' || kind === 'plain-emf') {
      picture.Range.WordOpenXML = '<pkg:binaryData>' + Buffer.from(kind === 'emf' ? '\x00AppsMFCC\x01' : 'ordinary EMF').toString('base64') + '</pkg:binaryData>';
    }
    const selection = { StoryType: 1, Start: start, End: start + 1, InlineShapes: { Count: 1, Item: () => picture } };
    if (kind === 'cursor') selection.End = start;
    if (kind === 'paragraph') selection.End += 10;
    if (kind === 'multiple') selection.InlineShapes.Count = 2;
    if (kind === 'omml') selection.InlineShapes.Count = 0;
    c.wps.Application.Selection = selection;
    c.onWindowSelectionChange(selection);
    return selection;
  }
  function flush() { const batch = [...jobs.values()]; jobs.clear(); batch.forEach(fn => fn()); }
  return { c, ribbon, calls, storage, jobs, select, flush };
}
for (const kind of ['tagged', 'ole', 'xml-ole', 'emf']) {
  const t = setup(); t.select(kind);
  assert.equal(t.calls.length, 0, 'activation must be deferred');
  t.flush(); assert.deepEqual(t.calls, ['TabEqnTide']);
  t.c.onWindowSelectionChange(t.c.wps.Application.Selection); t.flush();
  assert.equal(t.calls.length, 1, 'do not fight manual tab changes on same selection');
  t.select('cursor'); t.flush(); t.select(kind); t.flush();
  assert.equal(t.calls.length, 2);
}
for (const kind of ['ordinary', 'plain-emf', 'cursor', 'paragraph', 'multiple', 'omml']) {
  const t = setup(); t.select(kind); t.flush(); assert.equal(t.calls.length, 0, kind);
}
{
  const t = setup();
  const selection = t.select('tagged');
  selection.Range = { InlineShapes: selection.InlineShapes };
  selection.InlineShapes = { Count: 0 };
  t.flush(); assert.deepEqual(t.calls, ['TabEqnTide'], 'support Range.InlineShapes fallback');
}
{
  const t = setup('false');
  t.select('tagged'); t.flush();
  assert.deepEqual(t.calls, ['TabEqnTide'], 'legacy disabled setting must be ignored');
  assert.equal(t.storage.get('eqntide.autoEquationTab'), 'false');
}
{
  const t = setup(); t.select('tagged'); t.select('ordinary', 20); t.flush();
  assert.equal(t.calls.length, 0, 'cancel stale selection');
  t.select('tagged'); t.c.wps.Application.ActiveDocument.FullName = '/other.docx'; t.flush();
  assert.equal(t.calls.length, 0, 'cancel stale document');
}
{
  const t = setup();
  t.ribbon.ActivateTab = id => { t.calls.push(id); t.c.onWindowSelectionChange(t.c.wps.Application.Selection); };
  t.select('tagged'); t.flush(); t.flush(); assert.equal(t.calls.length, 1, 'no recursive activation');
}
{
  const t = setup(); delete t.ribbon.ActivateTab;
  t.select('tagged'); assert.doesNotThrow(t.flush);
}
// No user-facing switch or storage callbacks remain.
const xml = new DOMParser().parseFromString(fs.readFileSync(path.join(__dirname, '../../addins/wps-docs/ribbon.xml'), 'utf8'), 'application/xml');
const toggle = Array.from(xml.getElementsByTagName('toggleButton')).find(n => n.getAttribute('id') === 'btnAutoEquationTab');
assert.equal(toggle, undefined);
assert.equal(setup().c.OnAutoEquationTab, undefined);
const toggleLatex = Array.from(xml.getElementsByTagName('button')).find(n => n.getAttribute('id') === 'btnToggleLatex');
assert.equal(toggleLatex.getAttribute('label'), 'Toggle LaTeX');
assert.equal(toggleLatex.hasAttribute('getLabel'), false);

// Ribbon GetImage resolves distinct PNG assets per control ID; legacy upgrade & taskpane are removed.
{
  const { c } = setup();
  const expected = {
    btnInsertEquation: 'assets/icons/pencil-plus-32.png',
    btnEditEquation: 'assets/icons/edit-32.png',
    btnToggleLatex: 'assets/icons/tex-32.png',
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
