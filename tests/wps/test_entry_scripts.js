const assert = require('node:assert/strict');
const path = require('node:path');
const vm = require('node:vm');
const { entryScripts, loadScripts, loadEntry } = require('./entry_scripts');

for (const host of ['wps-docs', 'wps-slides']) {
  const directory = path.resolve(__dirname, '../../addins', host);
  const scripts = entryScripts(directory);
  const context = vm.createContext({ console });
  loadEntry(context, directory);
  for (const callback of ['OnAddinLoad', 'OnAction', 'GetImage', 'GetLabel', 'GetScreentip', 'GetSupertip', 'InsertEquation', 'EditEquation', 'ToggleLatex']) {
    assert.equal(typeof context[callback], 'function', `${host}: ${callback}`);
  }
  const launches = [];
  let token = 'token-first';
  context.navigator = { platform: 'Linux' };
  context.window = {};
  context.wps = {
    Env: { GetHomePath: () => '/home/test/' },
    FileSystem: { ReadFile: file => file === '/home/test/.local/share/eqntide/bridge.token' ? token : 'stale' },
    OAAssist: { ShellExecute: (...args) => launches.push(args) }
  };
  assert.deepEqual(Array.from(context.getEqnTideDataFileCandidates('bridge.token')), ['/home/test/.local/share/eqntide/bridge.token']);
  assert.equal(context.getBridgeToken(), token);
  token = 'token-rotated';
  context.refreshBridgeToken(() => {}, true, 'token-first');
  assert.equal(context.getBridgeToken(), token);
  context.ColdStartDesktopEditor();
  assert.deepEqual(launches, [['eqntide://open', ''], ['/usr/bin/xdg-open', 'eqntide://open']]);
  const windows = vm.createContext({ console, wps: {
    Env: {
      GetHomePath: () => 'C:\\Users\\test',
      GetTempPath: () => 'D:/Local/Temp/'
    },
    FileSystem: { ReadFile: filename => ({
      'D:\\Local\\eqntide\\EqnTide\\data\\bridge.token': 'temp-token',
      'C:\\Users\\test\\AppData\\Local\\eqntide\\EqnTide\\data\\bridge.token': 'old-token',
      'C:\\Users\\test\\AppData\\Local\\eqntide\\EqnTide\\data\\ui.language': 'ru'
    })[filename] }
  } });
  loadEntry(windows, directory);
  assert.equal(windows.getBridgeToken(), 'temp-token', host);
  assert.equal(windows.getEqnTideLanguage(), 'ru', host);
  const withoutI18n = scripts.filter(script => script !== 'scripts/i18n.js');
  assert.throws(() => loadScripts(vm.createContext({ console }), directory, withoutI18n), /EqnTide script order/);
  const missing = scripts.filter(script => script !== 'scripts/data_paths.js');
  assert.throws(() => loadScripts(vm.createContext({ console }), directory, missing), /EqnTide script order/);
  const reordered = scripts.slice();
  [reordered[1], reordered[2]] = [reordered[2], reordered[1]];
  assert.throws(() => loadScripts(vm.createContext({ console }), directory, reordered), /EqnTide script order/);
}

const directory = path.resolve(__dirname, '../../addins/wps-docs');
const progress = { textContent: '' };
let message = '2 / 8';
let refresh;
const context = vm.createContext({
  document: { getElementById: () => progress },
  wps: { PluginStorage: { getItem: key => { assert.equal(key, 'eqntide.toggleProgress'); return message; } } },
  setInterval: (callback, delay) => { assert.equal(delay, 250); refresh = callback; }
});
loadEntry(context, directory, 'toggle-progress.html');
assert.equal(progress.textContent, '2 / 8');
message = '8 / 8';
refresh();
assert.equal(progress.textContent, message);
console.log('Shipped entry order, Ribbon callbacks, and progress page regressions passed.');
