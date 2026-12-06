// Supply rich snapshots for legacy fixtures that model uniform plain-text runs.
function plainTextDocument(document) {
  const originalRange = document.Range;
  document.Range = function (...args) {
    const range = originalRange.apply(document, args);
    if (!range) return range;
    if (typeof range.Start !== 'number' && typeof args[0] === 'number') range.Start = args[0];
    if (typeof range.End !== 'number' && typeof args[1] === 'number') range.End = args[1];
    if ('WordOpenXML' in range || typeof range.Text !== 'string') return range;
    Object.defineProperty(range, 'WordOpenXML', { get() {
      return '<test-text>' + JSON.stringify({ text: range.Text, font: { ...range.Font } }) + '</test-text>';
    } });
    const originalInsert = range.InsertXML;
    if (typeof originalInsert === 'function') range.InsertXML = function (xml) {
      const match = /^<test-text>([\s\S]*)<\/test-text>$/.exec(xml);
      if (!match) return originalInsert.call(this, xml);
      const snapshot = JSON.parse(match[1]);
      range.Text = snapshot.text;
      if (range.Font) Object.assign(range.Font, snapshot.font);
    };
    return range;
  };
  return document;
}

module.exports = { plainTextDocument };
