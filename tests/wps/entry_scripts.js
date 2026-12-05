// Execute the same ordinary scripts, in the same order, as a shipped entry page.
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function entryScripts(addinDirectory, entry = 'index.html') {
  const html = fs.readFileSync(path.join(addinDirectory, entry), 'utf8');
  const scripts = Array.from(html.matchAll(/<script\b[^>]*\bsrc=["']([^"']+)["'][^>]*>/gi), match => match[1]);
  if (!scripts.length) throw Error(`No shipped scripts in ${entry}`);
  for (const script of scripts) {
    if (script.includes('..') || path.isAbsolute(script) || script.includes(':')) {
      throw Error(`Nonlocal entry script: ${script}`);
    }
  }
  return scripts;
}

function loadScripts(context, addinDirectory, scripts) {
  for (const script of scripts) {
    vm.runInContext(fs.readFileSync(path.join(addinDirectory, script), 'utf8'), context, { filename: script });
  }
}

function loadEntry(context, addinDirectory, entry = 'index.html') {
  loadScripts(context, addinDirectory, entryScripts(addinDirectory, entry));
}

module.exports = { entryScripts, loadScripts, loadEntry };
