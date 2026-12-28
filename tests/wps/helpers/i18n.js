const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { DOMParser } = require('@xmldom/xmldom');
const { entryScripts } = require('../entry_scripts');

const labels = {
  en: ['Equations', 'Tools', 'Insert Equation', 'Edit Equation', 'Toggle LaTeX', 'Batch Converter'],
  vi: ['Công thức', 'Công cụ', 'Chèn công thức', 'Sửa công thức', 'Chuyển đổi LaTeX', 'Chuyển đổi hàng loạt'],
  ru: ['Формулы', 'Инструменты', 'Вставить формулу', 'Изменить формулу', 'Преобразовать LaTeX', 'Пакетная обработка']
};
const controls = ['GroupEquation', 'GroupConvert', 'btnInsertEquation', 'btnEditEquation', 'btnToggleLatex', 'btnBatchConverter'];

const tikzLabels = {
  en: ['Insert TikZ Image', 'Edit TikZ Image', 'Toggle TikZ'],
  vi: ['Chèn hình TikZ', 'Sửa hình TikZ', 'Chuyển đổi TikZ'],
  ru: ['Вставить рисунок TikZ', 'Изменить TikZ', 'Преобразовать TikZ']
};

function languageFile(context) {
  let language = 'en';
  context.wps = context.wps || {};
  context.wps.Env = { GetHomePath: () => '/home/test' };
  context.wps.FileSystem = {
    ReadFile(filename) {
      if (!filename.endsWith('/ui.language') || language === null) throw Error('Missing file');
      return language;
    }
  };
  return value => { language = value; };
}

function verifyRibbon(context, directory) {
  const scripts = entryScripts(directory);
  const stateIndex = scripts.indexOf('scripts/state.js');
  assert.deepEqual(scripts.slice(stateIndex, stateIndex + 4), [
    'scripts/state.js', 'scripts/data_paths.js', 'scripts/i18n.js', 'scripts/bridge.js'
  ]);
  const xml = new DOMParser().parseFromString(fs.readFileSync(path.join(directory, 'ribbon.xml'), 'utf8'), 'application/xml');
  assert.equal(xml.getElementsByTagName('tab')[0].getAttribute('label'), 'EqnTide');
  for (const tag of ['group', 'button']) {
    const elements = Array.from(xml.getElementsByTagName(tag));
    assert.equal(elements.length, tag === 'group' ? 3 : 7);
    for (const element of elements) {
      assert.equal(element.hasAttribute('label'), false);
      assert.equal(element.getAttribute('getLabel'), 'GetLabel');
      if (tag === 'button') {
        for (const suffix of ['Screentip', 'Supertip']) {
          assert.equal(element.hasAttribute(suffix.toLowerCase()), false);
          assert.equal(element.getAttribute('get' + suffix), 'Get' + suffix);
        }
      }
    }
  }
  const setLanguage = languageFile(context);
  for (const [language, expected] of Object.entries(labels)) {
    setLanguage(language);
    context.getEqnTideLanguage(true);
    assert.equal(context.GetLabel({ Id: 'GroupTikz' }), 'TikZ');
    const [insertTikz, editTikz, toggleTikz] = tikzLabels[language];
    for (const [id, label] of [['btnInsertTikz', insertTikz], ['btnEditTikz', editTikz], ['btnToggleTikz', toggleTikz]]) {
      assert.equal(context.GetLabel({ Id: id }), label);
      assert.equal(context.GetScreentip({ Id: id }), label);
      const supertip = context.GetSupertip({ Id: id });
      assert.ok(supertip.length > 30);
      assert.equal(supertip, context.EQNTIDE_I18N_CATALOG[language]['ribbon.' + id + '.supertip']);
    }
    controls.forEach((id, index) => {
      assert.equal(context.GetLabel({ Id: id }), expected[index]);
      if (index < 2) return;
      assert.equal(context.GetScreentip({ Id: id }), expected[index]);
      const supertip = context.GetSupertip({ Id: id });
      assert.ok(supertip.length > 30);
      assert.equal(supertip, context.EQNTIDE_I18N_CATALOG[language]['ribbon.' + id + '.supertip']);
      if (directory.endsWith('wps-slides') && id === 'btnEditEquation') assert.match(supertip, /OMML/);
      if (directory.endsWith('wps-slides') && id === 'btnInsertEquation') assert.match(supertip, /current slide|trang chiếu hiện tại|текущий слайд/);
    });
  }
  for (const invalid of [null, '', '  ', 'fr', 'vi-VN']) {
    setLanguage(invalid);
    assert.equal(context.getEqnTideLanguage(true), 'en');
    assert.equal(context.GetLabel({ Id: 'GroupEquation' }), 'Equations');
    assert.equal(context.GetLabel({ Id: 'btnEditTikz' }), 'Edit TikZ Image');
  }
  setLanguage(' VI\n');
  assert.equal(context.getEqnTideLanguage(true), 'vi');

  const listeners = new Map();
  context.g_eventListenerRegistered = false;
  context.wps.ApiEvent = { AddApiEventListener: (name, callback) => listeners.set(name, callback) };
  const invalidations = [];
  const ribbon = {
    Invalidate: () => invalidations.push('all'),
    InvalidateControl: id => invalidations.push(id)
  };
  setLanguage('en');
  context.g_uiLanguage = null;
  context.OnAddinLoad(ribbon);
  assert.equal(context.GetLabel({ Id: 'GroupEquation' }), 'Equations');
  assert.deepEqual(invalidations, [], 'load resolves language synchronously without invalidating Ribbon');
  // Language changes made after startup apply only on the next host restart.
  setLanguage('vi');
  listeners.get('WindowActivate')();
  assert.deepEqual(invalidations, [], 'WindowActivate never invalidates mid-session');
  assert.equal(context.GetLabel({ Id: 'GroupEquation' }), 'Equations');
}

function verifyOfflineNotices(context, isSlides = false) {
  const setLanguage = languageFile(context);
  const alerts = [];
  context.alert = message => alerts.push(message);
  const expected = {
    vi: ['Không thể chèn công thức.', 'Tìm thấy', 'Đã chuyển đổi', 'Bỏ qua / Lỗi'],
    ru: ['Не удалось вставить формулу.', 'Найдено', 'Преобразовано', 'Пропуски / Ошибки']
  };
  for (const [language, text] of Object.entries(expected)) {
    setLanguage(language);
    context.getEqnTideLanguage(true);
    // Changing the disk file after startup does not alter the active host session.
    setLanguage('en');
    context.notifyEqnTide({ allowBridge: false, code: 'insert_failed', message: 'Failed to insert equation.',
      stats: { found: 3, converted: 1, skipped: 2 }, detail: 'Diagnostic detail' });
    assert.equal(alerts.pop(), `${text[0]}\n\n${text[1]}: 3\n${text[2]}: 1\n${text[3]}: 2\n\nDiagnostic detail`);
    context.notifyEqnTide({ allowBridge: false, code: 'unknown_code', message: 'Custom message' });
    assert.equal(alerts.pop(), 'Custom message');
    context.notifyEqnTide({ allowBridge: false, message: 'No code' });
    assert.equal(alerts.pop(), 'No code');
  }
  if (isSlides) {
    for (const language of ['en', 'vi', 'ru']) {
      setLanguage(language);
      context.getEqnTideLanguage(true);
      context.notifyEqnTide({ allowBridge: false, code: 'omml_unsupported_in_slides', message: 'English fallback' });
      const message = alerts.pop();
      assert.match(message, /WPS Slides/);
      assert.equal(message, context.EQNTIDE_I18N_CATALOG[language]['dialog.omml_unsupported_in_slides']);
      assert.doesNotMatch(message, /\{host\}/);
    }
  }
  // Preserve the English payload online and format fallback in the active host session language.
  let request;
  let payload;
  context.getBridgeToken = () => 'test-token';
  context.XMLHttpRequest = class {
    constructor() { request = this; }
    open() {}
    setRequestHeader() {}
    send(body) { payload = JSON.parse(body); }
  };
  setLanguage('ru');
  context.getEqnTideLanguage(true);
  context.notifyEqnTide({ code: 'insert_failed', message: 'Failed to insert equation.' });
  assert.equal(payload.code, 'insert_failed');
  assert.equal(payload.message, 'Failed to insert equation.');
  setLanguage('en');
  request.onerror();
  request.ontimeout();
  assert.deepEqual(alerts, ['Не удалось вставить формулу.']);
}

module.exports = { verifyRibbon, verifyOfflineNotices };
