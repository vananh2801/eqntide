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
