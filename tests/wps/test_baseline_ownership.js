const assert = require('node:assert/strict');
const { test } = require('node:test');
const { writerHost, writerController, equationXml } = require('./helpers/writer_host');

for (const position of [-3, 3]) {
  for (const script of ['Subscript', 'Superscript']) {
    test(`BL01/BL02: navigation preserves ordinary ${script} text at ${position}pt`, () => {
      const host = writerHost({ body: { text: 'plain text\r', type: 1 } });
      const story = host.stories.get('body');
      story.range(0, story.text.length).Font.Position = position;
      story.range(0, story.text.length).Font[script] = true;
      host.select(story.range(4, 4));
      Object.assign(host.app.Selection.Font, { Position: position, [script]: true });
      story.dirty = false;
      const before = story.snapshot();
      const caretBefore = { ...host.app.Selection.Font };
      const { context } = writerController(host, { setTimeout() { return 1; }, clearTimeout() {} });
      context.onWindowSelectionChange(host.app.Selection);
      context.onDocumentChange();
      assert.deepEqual(story.snapshot(), before);
      assert.deepEqual(host.app.Selection.Font, caretBefore);
    });
  }
}

test('BL04: successful import preserves existing raised suffix and paragraph formatting', () => {
  const host = writerHost({ body: { text: 'A $x$Z\r', type: 1 } });
  const story = host.stories.get('body');
  Object.assign(story.fonts[5], { Position: 3, Superscript: true, Size: 24 });
  Object.assign(story.fonts[6], { Position: -3, Italic: -1 });
  const suffixBefore = story.fonts.slice(5).map(font => ({ ...font }));
  const { context } = writerController(host);
  assert.ok(context.insertMathTypeAtDocRange(host.doc, story.range(2, 5), { flat_opc: equationXml }, false));
  assert.equal(story.text, 'A \u0001Z\r');
  assert.deepEqual(story.fonts.slice(3), suffixBefore);
});

test('BL06: batch completion cannot normalize an unrelated caret or another story', () => {
  const host = writerHost({ body: { text: 'body\r', type: 1 },
    header: { text: 'head\r', type: 7 } });
  const { context } = writerController(host);
  host.select(host.doc.Range(1, 1));
  host.app.Selection.Font.Position = 3;
  assert.equal(context.resetToggleCaretFormatting(host.doc, 2), undefined);
  assert.equal(host.app.Selection.Font.Position, 3);
  const scoped = context.documentForSourceStory(host.doc, host.stories.get('header').range(1, 1));
  assert.equal(context.resetToggleCaretFormatting(scoped, 1), undefined);
  assert.equal(host.app.Selection.Font.Position, 3);
  assert.equal(context.resetToggleCaretFormatting(host.doc, 1), true);
  assert.equal(host.app.Selection.Font.Position, 0);
});

test('Right-arrow continuation uses the inserted EMBED terminator without shifting its result or suffix', () => {
  const code = ' EMBED Equation.DSMT4 ';
  const host = writerHost({ body: { text: 'A\x13' + code + '\x14\x01\x15Z\r', type: 1 } });
  const story = host.stories.get('body');
  const { context } = writerController(host);
  const resultStart = 3 + code.length;
  const fieldEnd = resultStart + 2;
  const field = { Code: story.range(2, 2 + code.length), Result: story.range(resultStart, resultStart + 1) };
  const inserted = story.range(1, fieldEnd);
  inserted.Fields = { Count: 1, Item() { return field; } };
  inserted.Font.Position = -14;
  story.range(fieldEnd, fieldEnd + 1).Font.Position = 3;
  story.range(fieldEnd + 1, fieldEnd + 2).Font.Position = -3;
  const expected = story.snapshot().fonts;
  expected[fieldEnd - 1].Position = 0;

  assert.equal(context.resetMathTypeFieldEndBaseline(host.doc, inserted, field.Result.End), fieldEnd);
  assert.deepEqual(story.fonts, expected);
  // A collection may expose an adjacent field outside the inserted span.
  const adjacent = story.range(fieldEnd, fieldEnd + 1);
  adjacent.Fields = inserted.Fields;
  inserted.Font.Position = -14;
  assert.equal(context.resetMathTypeFieldEndBaseline(host.doc, adjacent, adjacent.End), adjacent.End);
  assert.equal(story.fonts[fieldEnd - 1].Position, -14);
});

for (const exposeShape of [true, false]) {
  test('interactive import resets the field terminator with shape exposed = ' + exposeShape, () => {
    const host = writerHost({ body: { text: 'A\r', type: 1 } });
    const { context } = writerController(host);
    const story = host.stories.get('body');
    const code = ' EMBED Equation.DSMT4 ';
    const resultStart = 3 + code.length;
    const end = resultStart + 2;
    const source = host.doc.Range(1, 1);
    source.InsertXML = () => {
      source.Text = '\x13' + code + '\x14\x01\x15';
      story.range(1, end).Font.Position = -14;
      if (exposeShape) story.addEquation(1, end);
    };
    host.doc.Range = (start, stop) => {
      const range = story.range(start, stop);
      if (start === 1 && stop === end && story.text.length > end) {
        range.Fields = { Count: 1, Item: () => ({
          Code: story.range(2, 2 + code.length), Result: story.range(resultStart, resultStart + 1)
        }) };
      }
      return range;
    };
    assert.ok(context.insertMathTypeAtDocRange(host.doc, source, { flat_opc: equationXml, depth_pt: 14 }, true));
    assert.equal(host.app.Selection.Start, end);
    assert.equal(story.fonts[end - 1].Position, 0);
    assert.equal(story.fonts[resultStart].Position, -14);
  });
}
