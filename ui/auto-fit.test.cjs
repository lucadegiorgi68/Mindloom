const test = require('node:test');
const assert = require('node:assert/strict');
const { fittedView, canAutoFitAfterCommand } = require('./auto-fit.js');
const view = { x: 400, y: 300, k: 1 };
test('fits a newly created branch while its editor is pending', () => {
  const pending = { id: null, pending: true };
  assert.equal(canAutoFitAfterCommand(true, pending, 'add_child'), true);
  assert.equal(canAutoFitAfterCommand(true, pending, 'add_sibling'), true);
  assert.equal(canAutoFitAfterCommand(false, pending, 'add_child'), false);
  assert.equal(canAutoFitAfterCommand(true, { id: 1 }, 'set_text'), false);
  assert.equal(canAutoFitAfterCommand(true, null, 'preview_text_width'), false);
  assert.equal(canAutoFitAfterCommand(true, null, 'state'), false);
});
test('keeps an already visible map still', () => {
  assert.equal(fittedView({ cx: 0, cy: 0, w: 200, h: 100 }, view, 800, 600), null);
});
test('fits a large map without zooming in', () => {
  const b = { cx: 200, cy: 100, w: 1600, h: 900 };
  const v = fittedView(b, view, 800, 600);
  assert.ok(v.k < 1);
  assert.ok(v.x + (b.cx - b.w / 2) * v.k >= 40 - 1e-8);
  assert.ok(v.x + (b.cx + b.w / 2) * v.k <= 760 + 1e-8);
  assert.ok(v.y + (b.cy - b.h / 2) * v.k >= 80 - 1e-8);
  assert.ok(v.y + (b.cy + b.h / 2) * v.k <= 560 + 1e-8);
});
test('pans without enlarging a small offscreen map', () => {
  const v = fittedView({ cx: 900, cy: 0, w: 100, h: 100 }, view, 800, 600);
  assert.equal(v.k, 1);
  assert.equal(v.x, -190);
});
test('ignores a window too small for the margins', () => {
  assert.equal(fittedView({ cx: 0, cy: 0, w: 1, h: 1 }, view, 50, 50), null);
});
