const assert = require('node:assert/strict');
const path = require('node:path');
const vm = require('node:vm');
const { entryScripts, loadScripts, loadEntry } = require('./entry_scripts');

for (const host of ['wps-docs', 'wps-slides']) {
  const directory = path.resolve(__dirname, '../../addins', host);
  const scripts = entryScripts(directory);
  const context = vm.createContext({ console });
  loadEntry(context, directory);
  for (const callback of ['OnAddinLoad', 'OnAction', 'GetImage', 'InsertEquation', 'EditEquation', 'ToggleLatex']) {
    assert.equal(typeof context[callback], 'function', `${host}: ${callback}`);
  }
  const missing = scripts.filter((_script, index) => index !== 2);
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
