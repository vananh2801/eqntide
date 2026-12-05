#!/usr/bin/env node
// Check every shipped ordinary script, including auxiliary entry pages.
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const root = path.resolve(__dirname, '../..');
function scripts(directory) {
  return fs.readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const filename = path.join(directory, entry.name);
    return entry.isDirectory() ? scripts(filename) : entry.name.endsWith('.js') ? [filename] : [];
  }).sort();
}
const files = ['wps-docs', 'wps-slides'].flatMap(host => scripts(path.join(root, 'addins', host)));
for (const filename of files) {
  const result = spawnSync(process.execPath, ['--check', filename], { stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status || 1);
}
console.log(`Verified syntax of ${files.length} shipped WPS scripts.`);
