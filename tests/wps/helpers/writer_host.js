// Independent stories prevent tests from accidentally treating every range as body text.
const path = require('node:path');
const vm = require('node:vm');
const { DOMParser, XMLSerializer } = require('@xmldom/xmldom');
const { loadEntry } = require('../entry_scripts');
const { failurePlan } = require('./failures');

const equationXml = '<w:object xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"' +
  ' xmlns:o="urn:schemas-microsoft-com:office:office"><o:OLEObject ProgID="Equation.DSMT4"/></w:object>';
const defaultFont = { Name: 'Arial', Size: 12, Bold: 0, Italic: 0,
  Position: 0, Subscript: false, Superscript: false };

function collection(items) {
  return { Count: items.length, Item(index) {
    if (index < 1 || index > items.length) throw Error('Collection index out of bounds');
    return items[index - 1];
  } };
}

function writerHost(definitions = { body: { text: 'Body text\r', type: 1 } }) {
  const faults = failurePlan();
  const pictureCalls = [];
  const stories = new Map();
  const app = { ScreenUpdating: true, ScreenRefresh() {} };
  const doc = { FullName: '/fixture.docx', Name: 'fixture.docx' };

  function createStory(name, definition) {
    const story = { name, type: definition.type, text: definition.text,
      fonts: Array.from({ length: definition.text.length }, () => ({ ...defaultFont })), objects: [], fields: [], dirty: false };

    function replace(start, end, value, font = defaultFont) {
      const insertedFonts = Array.from({ length: value.length }, () => ({ ...font }));
      story.text = story.text.slice(0, start) + value + story.text.slice(end);
      story.fonts.splice(start, end - start, ...insertedFonts);
      story.objects = story.objects.filter(object => object.end <= start || object.start >= end);
      const shift = value.length - (end - start);
      for (const object of story.objects) {
        if (object.start >= end) { object.start += shift; object.end += shift; }
      }
      story.dirty = true;
    }

    function range(start = 0, end = story.text.length, wholeStory = false) {
      let rangeStart = start;
      let rangeEnd = end;
      function currentEnd() { return wholeStory ? story.text.length : rangeEnd; }
      function matchingObjects() {
        return story.objects.filter(object => object.start >= rangeStart && object.end <= currentEnd());
      }
      function matchingFields() {
        const stop = currentEnd();
        return story.fields.filter(item => item.end > rangeStart && item.start < stop).map(item => item.field);
      }
      let customFields = null;
      const font = new Proxy({}, {
        get(_target, property) {
          const values = story.fonts.slice(rangeStart, currentEnd()).map(item => item[property]);
          if (new Set(values).size > 1) return property === 'Name' ? '' : 9999999;
          return story.fonts[rangeStart]?.[property] ?? defaultFont[property];
        },
        set(_target, property, value) {
          for (let index = rangeStart; index < currentEnd(); index++) story.fonts[index][property] = value;
          story.dirty = true;
          return true;
        }
      });
      const result = {
        Document: doc, StoryType: story.type,
        get Start() { return rangeStart; }, set Start(value) { rangeStart = value; },
        get End() { return currentEnd(); }, set End(value) { wholeStory = false; rangeEnd = value; },
        get StoryLength() { return story.text.length; },
        get Duplicate() { return range(rangeStart, currentEnd(), wholeStory); },
        get Text() { return story.text.slice(rangeStart, currentEnd()); },
        set Text(value) { faults.run('Text', () => replace(rangeStart, currentEnd(), value, { ...font })); },
        Font: font,
        InStory(other) { return !!other && other.InStory === result.InStory; },
        SetRange(nextStart, nextEnd) {
          if (nextStart < 0 || nextEnd < nextStart || nextEnd > story.text.length) throw Error('Range out of bounds');
          rangeStart = nextStart; rangeEnd = nextEnd; wholeStory = false;
        },
        WholeStory() { rangeStart = 0; wholeStory = true; },
        Delete() { return faults.run('Delete', () => replace(rangeStart, currentEnd(), '')); },
        InsertXML(xml) {
          return faults.run('InsertXML', () => {
            const decoded = JSON.parse(xml.match(/^<fixture>([\s\S]*)<\/fixture>$/)?.[1] || 'null');
            if (decoded) {
              replace(rangeStart, currentEnd(), decoded.text);
              story.fonts.splice(rangeStart, decoded.fonts.length, ...decoded.fonts);
              for (const object of decoded.objects || []) {
                story.objects.push({ ...object, start: rangeStart + object.start, end: rangeStart + object.end });
              }
            } else {
              replace(rangeStart, currentEnd(), '\u0001\r');
              story.objects.push({ start: rangeStart, end: rangeStart + 1, xml, omml: false });
            }
          });
        },
        get WordOpenXML() {
          const objects = matchingObjects();
          if (objects.length === 1 && objects[0].start === rangeStart && objects[0].end === currentEnd()) return objects[0].xml;
          return '<fixture>' + JSON.stringify({ text: result.Text,
            fonts: story.fonts.slice(rangeStart, currentEnd()),
            objects: objects.map(object => ({ ...object, start: object.start - rangeStart,
              end: object.end - rangeStart })) }) + '</fixture>';
        },
        get InlineShapes() {
          const shapes = collection(matchingObjects().filter(object => !object.omml).map(object => shape(object)));
          shapes.AddPicture = (file, link, save, point) => {
            pictureCalls.push({ file, link, save, start: point.Start, story: story.name });
            return faults.run('AddPicture', () => {
              const position = point.Start;
              replace(position, point.End, '\u0001', { ...story.fonts[position] });
              return story.addPicture(position, '', '<png/>');
            });
          };
          return shapes;
        },
        get OMaths() { return collection(matchingObjects().filter(object => object.omml).map(object => shape(object))); },
        get Fields() { return customFields || collection(matchingFields()); },
        set Fields(value) { customFields = value; },
        get Paragraphs() { return collection([{ Range: range(0, story.text.length, true) }]); },
        Style: { Font: { ...defaultFont } },
        Select() { select(result); }
      };
      result.InStory = story.inStory;
      return result;
    }

    function shape(object) {
      if (object.picture) {
        return { Type: 3,
          get AlternativeText() { return object.alt; }, set AlternativeText(value) { object.alt = value; },
          get Width() { return object.width; }, set Width(value) { object.width = value; },
          get Height() { return object.height; }, set Height(value) { object.height = value; },
          get Range() { return range(object.start, object.end); } };
      }
      return { AlternativeText: 'EqnTide equation', Type: 1,
        OLEFormat: { ProgID: 'Equation.DSMT4' },
        get Range() { return range(object.start, object.end); } };
    }

    story.inStory = function (other) { return !!other && other.InStory === story.inStory; };
    story.range = range;
    story.addPicture = (start, alt, xml) => {
      const object = { start, end: start + 1, xml, alt, picture: true, width: 24, height: 15 };
      story.objects.push(object);
      return shape(object);
    };
    story.addEquation = (start, end = start + 1, omml = false) => {
      const object = { start, end, xml: equationXml, omml };
      story.objects.push(object);
      return shape(object);
    };
    story.snapshot = () => JSON.parse(JSON.stringify({ text: story.text, fonts: story.fonts,
      objects: story.objects, dirty: story.dirty }));
    stories.set(name, story);
    return story;
  }

  function select(range) {
    const caretFont = { ...defaultFont, ...stories.get('body')?.fonts[0] };
    app.Selection = {
      get Start() { return range.Start; }, get End() { return range.End; },
      get Range() { return range; }, get Text() { return range.Text; },
      get Font() { return range.Start === range.End ? caretFont : range.Font; },
      get InlineShapes() { return range.InlineShapes; }, get OMaths() { return range.OMaths; },
      get Paragraphs() { return range.Paragraphs; }
    };
  }

  for (const [name, definition] of Object.entries(definitions)) createStory(name, definition);
  const body = stories.get('body');
  if (!body) throw Error('A body story is required');
  doc.Range = (start, end) => body.range(start, end);
  Object.defineProperty(doc, 'Content', { get() { return body.range(0, body.text.length, true); } });
  for (const name of ['InlineShapes', 'OMaths', 'Fields']) {
    Object.defineProperty(doc, name, { get() { return doc.Content[name]; } });
  }
  app.ActiveDocument = doc;
  select(body.range(0, 0));
  return { app, doc, stories, faults, select, createStory, pictureCalls };
}

function writerController(host, globals = {}) {
  const alerts = [];
  const clock = require('./clock').fakeClock();
  const context = vm.createContext({ console, DOMParser, XMLSerializer, setTimeout: clock.setTimeout, clearTimeout: clock.clearTimeout, ...globals,
    alert(message) { alerts.push(String(message)); }, wps: { Application: host.app } });
  loadEntry(context, path.resolve(__dirname, '../../../addins/wps-docs'));
  context.wpsLog = () => {};
  context.reportClientError = () => {};
  return { context, alerts, clock };
}

module.exports = { writerHost, writerController, collection, equationXml };
