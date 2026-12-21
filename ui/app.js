'use strict';
// Mindloom frontend. All behaviour lives in Rust; this file draws the scene
// it returns and turns pointer and keyboard input into commands.

const NS = 'http://www.w3.org/2000/svg';
const $ = (id) => document.getElementById(id);
const tauri = window.__TAURI__;

let S = null;            // latest state from Rust
let sel = null;          // selected node id
let view = { x: 0, y: 0, k: 1 };
let autoFit = true;
let editing = null;      // { id, fresh }
let busy = false;
let selLink = null;      // selected link id
let linkMode = false;    // waiting for the second node of a new link
let selFree = null;      // selected free image id

// ---------- Rust bridge ----------
async function call(cmd, args = {}) {
  if (tauri) return tauri.core.invoke('run_command', { name: cmd, args });
  const r = await fetch('/invoke/' + cmd, { method: 'POST', body: JSON.stringify(args) });
  const j = await r.json();
  if (!r.ok) throw new Error(j.error || 'request failed');
  return j;
}

// Commands run strictly in order, so fast typing can never reorder edits.
// `args` can be a function, for arguments that take time to prepare: it runs
// when the turn of the command comes.
let queue = Promise.resolve();
function act(cmd, args = {}) {
  if (cmd !== 'set_note') keepNote(); // what is being written comes first
  if (cmd !== 'set_label') keepLabel();
  const run = async () => {
    try {
      const st = await call(cmd, typeof args === 'function' ? await args() : args);
      if (st.scene) {
        if (NEW_MAP.includes(cmd)) { formulaBodies.clear(); triedFormulas.clear(); }
        await fetchFormulas(st);
        const previous = S?.scene.bounds;
        S = st; render();
        // Navigation and previews must not undo a manually chosen view.
        if (previous && canAutoFitAfterCommand(autoFit, editing, cmd) &&
            boundsExpanded(previous, st.scene.bounds)) {
          autoFitView();
        }
        renderMissing();
      }
      return st;
    } catch (e) {
      toast(String(e.message || e));
      return null;
    }
  };
  const p = queue.then(run, run);
  queue = p.catch(() => {});
  return p;
}

function toast(msg, info = false) {
  const t = $('toast');
  t.textContent = msg; t.hidden = false;
  t.classList.toggle('info', info);
  clearTimeout(toast.h);
  toast.h = setTimeout(() => (t.hidden = true), info ? 4000 : 2600);
}

// ---------- Rendering ----------
const world = $('world');
function el(name, attrs = {}, parent) {
  const e = document.createElementNS(NS, name);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
}
const pathOf = (pts) => pts.map((p, i) => (i ? 'L' : 'M') + p.x.toFixed(1) + ' ' + p.y.toFixed(1)).join(' ') + 'Z';
const lineOf = (pts) => pts.map((p, i) => (i ? 'L' : 'M') + p.x.toFixed(1) + ' ' + p.y.toFixed(1)).join(' ');
const nodeById = (id) => S.scene.nodes.find((n) => n.id === id);
const meta = (id) => S.nodes.find((n) => n.id === id);

// Sizes are shown, and read from the editor, to one decimal.
const tidySize = (s) => Math.round(s * 10) / 10;

function applyView() {
  world.setAttribute('transform', `translate(${view.x} ${view.y}) scale(${view.k})`);
  placeTile();
  placeWidthHandles();
  placeLabelBox();
}

// The ground comes from Rust: without a chosen colour it is that of the page.
function drawCanvas() {
  const c = S.scene.canvas, root = document.documentElement.style;
  svg.style.background = c.chosen ? c.color : '';
  if (c.chosen) root.setProperty('--on-canvas', c.text_color); else root.removeProperty('--on-canvas');
  $('tile').innerHTML = c.tile;
  $('tile').setAttribute('width', c.tile_size);
  $('tile').setAttribute('height', c.tile_size);
  $('ground').toggleAttribute('hidden', !c.tile);
  placeTile();
  $('cv-auto').classList.toggle('on', !c.chosen);
  for (const b of $('cv-swatches').children) b.classList.toggle('on', c.chosen && b.dataset.color === c.color);
  $('cv-color').value = c.color;
  for (const b of document.querySelectorAll('[data-pattern]')) b.classList.toggle('on', b.dataset.pattern === c.pattern);
}
// The pattern moves and grows with the map. From afar its squares double, so it
// never turns into a grey veil.
function placeTile() {
  if (!S) return;
  let k = view.k;
  while (S.scene.canvas.tile_size * k < 14) k *= 2;
  $('tile').setAttribute('patternTransform', `translate(${view.x} ${view.y}) scale(${k})`);
}

function render() {
  document.body.classList.toggle('dark', S.scene.dark_mode);
  for (const b of document.querySelectorAll('[data-dark]')) b.classList.toggle('on', b.dataset.dark === String(S.scene.dark_mode));
  for (const b of document.querySelectorAll('[data-layout]')) b.classList.toggle('on', b.dataset.layout === S.layout);
  drawCanvas();
  drawTheme();
  $('shades').innerHTML = S.scene.shadows.filters;
  for (const b of document.querySelectorAll('[data-shadows]')) b.classList.toggle('on', b.dataset.shadows === S.scene.shadows.kind);
  const { size, least, most } = S.text_size;
  $('t-size').textContent = tidySize(size);
  $('t-smaller').disabled = size <= least;
  $('t-bigger').disabled = size >= most;
  $('t-smaller').title = size <= least ? 'The text is already as small as it can be' : 'Smaller: all the text of the map gets the same size';
  $('t-bigger').title = size >= most ? 'The text is already as large as it can be' : 'Larger: all the text of the map gets the same size';
  if (!thick) showThickness(S.thickness.percent);
  $('b-undo').disabled = !S.can_undo;
  $('b-redo').disabled = !S.can_redo;
  $('title').textContent = (S.modified ? '\u25cf ' : '') + S.title;
  $('title').title = S.modified ? 'There are unsaved changes' : '';
  showWindowTitle();
  setupFonts(S.fonts);
  if (sel !== null && !nodeById(sel)) sel = null;
  if (selLink !== null && !S.scene.links.some((l) => l.id === selLink)) selLink = null;
  if (selFree !== null && !S.scene.images.some((i) => i.id === selFree)) selFree = null;
  world.replaceChildren();
  const bg = el('g', {}, world);
  for (const b of S.scene.branches) {
    if (b.style === 'Dotted') {
      el('path', { d: lineOf(b.centerline), fill: 'none', stroke: b.color, 'stroke-width': b.width * 0.5,
        'stroke-linecap': 'round', 'stroke-dasharray': `1 ${b.width * 1.2}` }, bg);
    } else {
      el('path', { d: pathOf(b.outline), fill: b.color, stroke: b.color, 'stroke-width': 0.6,
        'stroke-linejoin': 'round' }, bg);
    }
  }
  drawLabels(bg);
  drawFreeImages();
  drawLinks();
  for (const n of S.scene.nodes) drawNode(n);
  drawSelection();
  drawImageHandles();
  drawLinkHandles();
  drawBranchDots();
  placeWidthHandles();
  updateFormatBar();
  updateLinkBar();
  updateImageBar();
  updateNotePanel();
  placeLabelBox();
  drawFound();
  if (search.open && search.seen !== S) refreshSearch({ keep: true });
}

// ---------- Labels of the branches ----------
// Rust gives the line each label is written on. Around every branch there is an
// area for the double click that writes its label.
function drawLabels(parent) {
  for (const b of S.scene.branches) {
    el('path', { class: 'branchhit', d: lineOf(b.centerline), 'data-branch': b.to }, parent);
    const l = b.label;
    if (!l) continue;
    el('path', { class: 'branchhit words', d: pathOf(l.area), 'data-branch': b.to }, parent);
    if (labelling?.id === b.to) continue; // its box shows the text
    el('path', { id: 'label-' + b.to, d: l.path, fill: 'none' }, parent);
    const t = el('text', { 'text-anchor': 'middle', 'font-family': l.font_stack, 'font-size': l.size }, parent);
    el('textPath', { href: '#label-' + b.to, startOffset: '50%' }, t).textContent = l.text;
  }
}
const labelBox = $('labelbox');
let labelling = null; // { id, before }: the node whose branch is being labelled
const labelTyped = () => labelling !== null && labelBox.value !== labelling.before;
const branchTo = (id) => S.scene.branches.find((b) => b.to === id);
// Where the box goes, on the map: where the label is, or the middle of the branch.
function labelSpot(b) {
  const a = b.label?.area;
  if (!a) return b.middle;
  const p = a[Math.floor(a.length / 4)], q = a[a.length - 1 - Math.floor(a.length / 4)];
  return { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2 };
}
function openLabel(id) {
  if (editing) commitEdit();
  keepLabel(); keepNote();
  if (isCentral(id)) { toast('No branch reaches a central idea', true); return; }
  const b = branchTo(id);
  if (!b) return;
  sel = id; selLink = null; selFree = null;
  setPopup('formatbar', null);
  iconOpen = webOpen = null;
  labelling = { id, before: meta(id).label || '' };
  labelBox.value = labelling.before;
  labelBox.hidden = false;
  // The map moves just enough to show the box.
  const p = labelSpot(b), x = view.x + p.x * view.k, y = view.y + p.y * view.k;
  view.x += Math.max(140, Math.min(innerWidth - 140 - noteRoom(), x)) - x;
  view.y += Math.max(90, Math.min(innerHeight - 120, y)) - y;
  applyView();
  render();
  labelBox.focus(); labelBox.select();
}
function placeLabelBox() {
  if (!labelling) return;
  const b = branchTo(labelling.id);
  if (!b) { closeLabel(); return; } // folded or deleted meanwhile
  const p = labelSpot(b), size = (b.label?.size || Math.max(8, nodeById(b.to).font_size * 0.7)) * view.k;
  labelBox.style.left = view.x + p.x * view.k + 'px';
  labelBox.style.top = view.y + p.y * view.k + 'px';
  labelBox.style.fontFamily = nodeById(b.to).font_stack;
  labelBox.style.fontSize = Math.max(12, Math.min(40, size)) + 'px';
  sizeLabelBox();
}
// As wide as what is written in it.
function sizeLabelBox() {
  labelBox.style.width = '0px';
  labelBox.style.width = Math.min(innerWidth - 40, Math.max(120, labelBox.scrollWidth + 8)) + 'px';
}
function closeLabel() {
  const was = labelling;
  labelling = null; labelBox.hidden = true;
  return was;
}
// Puts in the map what was written in the box, and closes it: one step.
function keepLabel() {
  if (!labelling) return;
  const typed = labelTyped(), text = labelBox.value, { id } = closeLabel();
  if (typed) act('set_label', { id, text }); else render();
}
labelBox.addEventListener('input', sizeLabelBox);
labelBox.addEventListener('blur', keepLabel);
labelBox.addEventListener('keydown', (e) => {
  if (e.isComposing) { e.stopPropagation(); return; }
  if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); e.stopPropagation(); keepLabel(); }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeLabel(); render(); }
  else ownKeys(e);
});
labelBox.addEventListener('paste', (e) => e.stopPropagation());
$('f-label').onclick = () => sel !== null && openLabel(sel);

// The attribute that gives an element its shadow, if it has one.
const shaded = (name) => (name ? { filter: `url(#${name})` } : {});

function drawNode(n) {
  const r = n.rect, fill = n.fill ? n.fill.color : 'none';
  const g = el('g', { 'data-id': n.id }, world);
  el('rect', { x: r.cx - r.w / 2 - 4, y: r.cy - r.h / 2 - 4, width: r.w + 8, height: r.h + 8, class: 'hit',
    'data-id': n.id }, g);
  const at = { transform: `translate(${r.cx} ${r.cy})` };
  const frame = n.shape === 'Marker' ? ['path', { ...at, d: n.frame, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }]
    : n.shape === 'RoundedBox' ? ['rect', { x: r.cx - r.w / 2, y: r.cy - r.h / 2, width: r.w, height: r.h, rx: 14 }]
    : n.shape_path ? ['path', { ...at, d: n.shape_path }] : null;
  if (frame) {
    const [tag, shape] = frame, width = n.shape === 'Marker' ? 8 : 3;
    // The copy that casts the shadow is a little smaller, so no gap shows around the frame.
    if (n.shadow) {
      el(tag, { ...shape, fill: '#000', stroke: '#000', 'stroke-width': width - 2, 'pointer-events': 'none',
        ...shaded(n.shadow) }, g);
    }
    el(tag, { ...shape, fill, stroke: n.color, 'stroke-width': width, 'pointer-events': 'none' }, g);
  }
  if (n.image) {
    const i = n.image.rect, href = assetHref(n.image.asset, n.image.key);
    const box = { x: i.cx - i.w / 2, y: i.cy - i.h / 2, width: i.w, height: i.h, 'pointer-events': 'none', ...shaded(n.image.shadow) };
    if (href) el('image', { ...box, href, preserveAspectRatio: 'none', 'data-nimg': n.id }, g);
    else el('rect', { ...box, class: 'imgph', 'data-nimg': n.id }, g);
  }
  if (n.icon) drawIcon(n.icon, g);
  if (n.signs.length) drawSigns(n, g);
  if (editing && editing.id === n.id) return; // the editor overlay shows the text
  const bg = n.background;
  const ink = (bg || n.fill)?.text_color; // none: the colour of the page
  if (bg) {
    const b = bg.rect;
    el('rect', { class: 'textbg', x: b.cx - b.w / 2, y: b.cy - b.h / 2, width: b.w, height: b.h, rx: 6,
      fill: bg.color, 'pointer-events': 'none', ...shaded(bg.shadow) }, g);
  }
  const label = (x, y, anchor, line, m, stack = n.font_stack, size = n.font_size) => {
    const t = el('text', { x, y, 'text-anchor': anchor, 'font-family': stack, 'font-size': size,
      'font-weight': m.bold ? 700 : 400, 'font-style': m.italic ? 'italic' : 'normal' }, g);
    const strokes = [m.underline && 'underline', m.strike && 'line-through'].filter(Boolean).join(' ');
    // Blanks at the ends are drawn too, so the stroke has no gaps.
    if (strokes) { t.style.textDecoration = strokes; t.style.whiteSpace = 'pre'; }
    if (ink) t.style.fill = ink;
    t.textContent = line;
  };
  if (n.runs.length) {
    for (const run of n.runs) {
      if (run.kind === 'text') {
        label(run.x, run.y, 'start', run.text, run.marks, stackOf(run.font), run.size);
        continue;
      }
      const f = el('g', { class: 'formula', transform: `translate(${run.x} ${run.y}) scale(${run.scale})` }, g);
      f.innerHTML = formulaBodies.get(run.key) || '';
      if (ink) f.style.color = ink;
    }
  } else {
    const lines = n.text.split('\n');
    lines.forEach((line, i) =>
      label(n.text_x, n.text_baseline - (lines.length - 1 - i) * n.font_size * 1.25, 'middle', line, n));
  }
  if (n.collapsed && n.has_children) {
    const left = n.side === 'Left';
    const fx = left ? r.cx - r.w / 2 - 14 : r.cx + r.w / 2 + 14;
    const f = el('g', { class: 'fold' }, g);
    el('circle', { cx: fx, cy: r.cy, r: 9 }, f);
    const t = el('text', { x: fx, y: r.cy + 4, 'text-anchor': 'middle' }, f);
    t.textContent = '+';
  }
}

function drawSelection() {
  if (sel === null) return;
  const n = nodeById(sel);
  if (!n) return;
  const r = n.rect;
  el('rect', { class: 'sel', x: r.cx - r.w / 2 - 6, y: r.cy - r.h / 2 - 6, width: r.w + 12, height: r.h + 12,
    rx: 12 }, world);
  // A central idea (the first or a later one) grows branches on both sides.
  const sides = n.central ? [-1, 1] : [n.side === 'Left' ? -1 : 1];
  for (const d of sides) {
    const g = el('g', { class: 'plus', 'data-plus': sel }, world);
    el('circle', { cx: r.cx + d * (r.w / 2 + 22), cy: r.cy, r: 11, 'data-plus': sel }, g);
    const t = el('text', { x: r.cx + d * (r.w / 2 + 22), y: r.cy + 5, 'text-anchor': 'middle',
      'font-size': 16 }, g);
    t.textContent = '+';
  }
}

// ---------- Icons ----------
// The drawings come once from Rust; the scene only names them.
const iconBodies = new Map(); // name -> shapes
async function loadIcons() {
  const { groups } = await call('icons');
  for (const g of groups) {
    const title = document.createElement('h3'), box = document.createElement('div');
    title.textContent = g.name;
    box.className = 'icons';
    for (const { name, body } of g.icons) {
      iconBodies.set(name, body);
      const b = document.createElement('button');
      b.title = name.replaceAll('-', ' '); b.dataset.icon = name;
      b.innerHTML = `<svg viewBox="0 0 24 24">${body}</svg>`;
      b.onclick = () => sel !== null && act('set_icon', { id: sel, name });
      box.appendChild(b);
    }
    $('ic-list').append(title, box);
  }
  const none = document.createElement('p');
  none.textContent = 'No icon with this name'; none.hidden = true;
  $('ic-list').append(none);
  if (S) render();
}

function drawIcon(i, parent) {
  const r = i.rect, g = el('g', { class: 'icon', fill: 'none', stroke: i.color, 'stroke-width': 2,
    'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'pointer-events': 'none',
    transform: `translate(${r.cx - r.w / 2} ${r.cy - r.h / 2}) scale(${r.w / 24})` }, parent);
  if (i.known) g.innerHTML = iconBodies.get(i.name) || '';
  else el('rect', { x: 2, y: 2, width: 20, height: 20, rx: 3, 'stroke-dasharray': '3 4' }, g);
}

// ---------- Notes and web addresses ----------
const signOf = (n, kind) => n?.signs.find((s) => s.kind === kind)?.text ?? '';
function drawSigns(n, parent) {
  const box = el('g', { class: 'signs' }, parent);
  for (const s of n.signs) {
    const r = s.rect, g = el('g', { class: 'sign', 'data-sign': s.kind, fill: 'none', stroke: s.color, 'stroke-width': 2,
      'stroke-linecap': 'round', 'stroke-linejoin': 'round',
      transform: `translate(${r.cx - r.w / 2} ${r.cy - r.h / 2}) scale(${r.w / 24})` }, box);
    g.innerHTML = iconBodies.get(s.icon) || '';
    el('rect', { class: 'area', x: -2, y: -2, width: 28, height: 28 }, g);
    const start = [...s.text].slice(0, 300).join('');
    el('title', {}, g).textContent = s.kind === 'Note' && start !== s.text ? start + '\u2026' : s.text;
  }
}

let noteOpen = false;
let pad = { id: null, text: '' }; // whose note is in the panel, and as it is in the map
const noteTyped = () => noteOpen && pad.id !== null && $('np-text').value !== pad.text;
// Puts in the map what was written in the panel: one step.
function keepNote() {
  if (!noteTyped()) return;
  pad.text = $('np-text').value;
  act('set_note', { id: pad.id, text: pad.text });
}
function updateNotePanel() {
  const panel = $('notepanel'), box = $('np-text');
  panel.hidden = !noteOpen;
  $('f-note').classList.toggle('on', noteOpen);
  if (!noteOpen) return;
  panel.style.top = belowBars() + 'px';
  if (pad.id !== sel) keepNote();
  const n = sel === null ? null : nodeById(sel), text = signOf(n, 'Note');
  // What is being written stays, whatever else is drawn again.
  if (pad.id !== sel || !noteTyped()) {
    if (box.value !== text) box.value = text;
    pad = { id: n ? sel : null, text };
  }
  box.disabled = !n;
  box.placeholder = n ? 'Write a note' : 'Select a node to see its note';
  $('np-node').textContent = n ? n.text.replace(/\s+/g, ' ') : '';
  markNote(false);
}
// ---------- Search ----------
const search = { open: false, found: [], cur: -1, id: null, seen: null };
const words = $('s-words');
// Where panels on the right can start: under the toolbar and the search box.
function belowBars() {
  const bar = $('searchbar');
  return (bar.hidden ? $('toolbar') : bar).getBoundingClientRect().bottom + 8;
}
function openSearch() {
  if (editing) commitEdit();
  keepNote();
  search.open = true;
  const bar = $('searchbar');
  bar.hidden = false;
  bar.style.top = $('toolbar').getBoundingClientRect().bottom + 8 + 'px';
  $('b-search').classList.add('on');
  words.focus(); words.select();
  refreshSearch({ keep: true });
  updateNotePanel();
}
function closeSearch() {
  Object.assign(search, { open: false, found: [], cur: -1, seen: null });
  $('searchbar').hidden = true;
  $('b-search').classList.remove('on');
  words.blur();
  drawFound(); updateNotePanel();
}
// Asks Rust for the results. While typing the first one is chosen at once,
// from the selected node on; when the map changes the current one stays.
async function refreshSearch({ go = false, keep = false } = {}) {
  if (!search.open) return;
  const typed = words.value, seen = S, from = keep ? search.id : sel;
  let r = { found: [], start: 0 };
  if (typed.trim()) {
    try {
      await queue; // after the edits sent before
      r = await call('search', from === null ? { words: typed } : { words: typed, from });
    } catch (e) {
      toast(String(e.message || e));
      return;
    }
  }
  if (!search.open || words.value !== typed) return; // typed on meanwhile
  search.seen = seen;
  search.found = r.found;
  const still = r.found.findIndex((f) => f.id === search.id);
  search.cur = keep && still >= 0 ? still : r.found.length ? r.start : -1;
  if (!keep || still < 0) search.id = r.found[search.cur]?.id ?? null;
  $('s-count').textContent = r.found.length ? `${search.cur + 1} of ${r.found.length}` : typed.trim() ? 'No results' : '';
  if (go && search.cur >= 0) await goToResult(search.cur);
  else { drawFound(); markNote(false); }
}
async function goToResult(i) {
  const f = search.found[i];
  if (!f) return;
  search.cur = i; search.id = f.id;
  $('s-count').textContent = `${i + 1} of ${search.found.length}`;
  // Hidden in a folded branch: the folds above it open, in one step.
  if (!nodeById(f.id) && !await act('reveal', { id: f.id })) return;
  if (search.id !== f.id) return;
  sel = f.id; render();
  ensureVisible(f.id);
  markNote(true);
}
function stepResult(by) {
  const n = search.found.length;
  if (n) goToResult(search.cur < 0 ? 0 : (search.cur + by + n) % n);
}
// The area of a label, with some air before its first letter and after its last.
function airy(area) {
  const half = area.length / 2, out = area.slice();
  for (const [i, j] of [[0, 1], [half - 1, half - 2], [half, half + 1], [area.length - 1, area.length - 2]]) {
    const p = area[i], q = area[j], d = Math.hypot(p.x - q.x, p.y - q.y) || 1;
    out[i] = { x: p.x + (p.x - q.x) / d * 4, y: p.y + (p.y - q.y) / d * 4 };
  }
  return out;
}
// Rings around the results in sight: around the node, or around its sign when
// the words are only in the note or the address, or around the label of its branch.
function drawFound() {
  world.querySelector('.found-rings')?.remove();
  if (!search.open || !search.found.length) return;
  const g = el('g', { class: 'found-rings' }, world);
  search.found.forEach((f, i) => {
    const n = nodeById(f.id);
    if (!n) return;
    const label = !f.text && f.label && branchTo(f.id)?.label;
    if (label) {
      el('path', { d: pathOf(airy(label.area)), class: 'found small' + (i === search.cur ? ' cur' : '') }, g);
      return;
    }
    const sign = f.text ? null : n.signs.find((s) => s.kind === (f.note.length ? 'Note' : 'Web'));
    const r = sign ? sign.rect : n.rect, pad = sign ? 4 : 8;
    el('rect', { x: r.cx - r.w / 2 - pad, y: r.cy - r.h / 2 - pad, width: r.w + pad * 2, height: r.h + pad * 2,
      rx: sign ? 6 : 12, class: ['found', sign && 'small', i === search.cur && 'cur'].filter(Boolean).join(' ') }, g);
  });
}
// Marks the words in the note on show, behind its text, if it is as in the map.
function markNote(scroll) {
  const marks = $('np-marks'), box = $('np-text');
  const f = search.open && noteOpen && pad.id !== null && box.value === pad.text
    ? search.found.find((x) => x.id === pad.id) : null;
  if (!f?.note.length) { marks.replaceChildren(); return; }
  const chars = Array.from(box.value), parts = [];
  let at = 0;
  for (const [a, b] of f.note) {
    parts.push(chars.slice(at, a).join(''));
    const m = document.createElement('mark');
    m.textContent = chars.slice(a, b).join('');
    parts.push(m);
    at = b;
  }
  parts.push(chars.slice(at).join('') + '\n');
  marks.replaceChildren(...parts);
  if (scroll && search.found[search.cur]?.id === pad.id) {
    box.scrollTop = Math.max(0, marks.querySelector('mark').offsetTop - 24);
  }
  marks.scrollTop = box.scrollTop;
}
$('np-text').addEventListener('scroll', () => { $('np-marks').scrollTop = $('np-text').scrollTop; });
$('np-text').addEventListener('input', () => markNote(false));
$('b-search').onclick = () => (search.open ? closeSearch() : openSearch());
$('s-close').onclick = closeSearch;
$('s-next').onclick = () => stepResult(1);
$('s-prev').onclick = () => stepResult(-1);
words.addEventListener('input', () => refreshSearch({ go: true }));
const isFindKey = (e) => (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'f';
$('searchbar').addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeSearch(); }
  else if (e.key === 'Enter' && e.target === words) { e.preventDefault(); e.stopPropagation(); stepResult(e.shiftKey ? -1 : 1); }
  else if (isFindKey(e)) { e.preventDefault(); e.stopPropagation(); words.select(); }
  else ownKeys(e);
});
$('searchbar').addEventListener('paste', (e) => e.stopPropagation());

// What the panel takes from the right side of the window.
const noteRoom = () => (noteOpen ? $('notepanel').offsetWidth + 10 : 0);
function openNote() {
  noteOpen = true;
  updateNotePanel();
  if (sel !== null) ensureVisible(sel);
  if (!$('np-text').disabled) $('np-text').focus();
}
function closeNote() {
  keepNote();
  noteOpen = false; pad = { id: null, text: '' };
  $('np-text').blur();
  updateNotePanel();
}
$('f-note').onclick = () => (noteOpen ? closeNote() : openNote());
$('np-close').onclick = closeNote;
// Keys in a box of text stay there, except those of the files.
function ownKeys(e) {
  const mod = e.ctrlKey || e.metaKey;
  if (!(mod && 'sonf'.includes(e.key.toLowerCase()))) e.stopPropagation();
}
$('notepanel').addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeNote(); } else ownKeys(e);
});
$('notepanel').addEventListener('paste', (e) => e.stopPropagation());

let webOpen = null; // the node the address is being given to
let webShown = ''; // its address as it is in the map
function toggleWeb() {
  webOpen = webOpen === sel ? null : sel;
  iconOpen = null; setPopup('formatbar', null);
  if (webOpen !== null) $('w-address').value = webShown = signOf(nodeById(sel), 'Web');
  updateFormatBar();
  if (webOpen !== null) $('w-address').select();
}
$('f-web').onclick = toggleWeb;
function updateWebPicker(n) {
  const box = $('webpick'), now = signOf(n, 'Web');
  if (webOpen !== sel) webOpen = null;
  box.hidden = webOpen === null || !n;
  if (box.hidden) return;
  if ($('w-address').value === webShown) $('w-address').value = now;
  webShown = now;
  $('w-remove').disabled = !now;
  placeAbove(box, $('f-add'));
}
// Resolves to true if the address in the box is now that of the node.
async function keepWeb() {
  const id = webOpen, address = $('w-address').value;
  return id !== null && (address === webShown || !!await act('set_web', { id, address }));
}
const closeWeb = () => { webOpen = null; $('w-address').blur(); updateFormatBar(); };
$('webpick').addEventListener('keydown', async (e) => {
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeWeb(); }
  else if (e.key === 'Enter' && e.target === $('w-address')) {
    e.preventDefault(); e.stopPropagation();
    const id = webOpen;
    if (await keepWeb() && webOpen === id) closeWeb();
  } else ownKeys(e);
});
$('webpick').addEventListener('paste', (e) => e.stopPropagation());
$('w-open').onclick = async () => { const id = webOpen; if (await keepWeb()) openWeb(id); };
$('w-remove').onclick = async () => { if (await act('set_web', { id: webOpen, address: null })) closeWeb(); };
// Rust checks the address every time, and in the app opens it by itself.
async function openWeb(id) {
  try {
    await queue;
    if (tauri) await tauri.core.invoke('open_link', { id });
    else window.open((await call('web_address', { id })).address, '_blank', 'noopener');
  } catch (e) {
    toast(String(e.message || e));
  }
}

let iconOpen = null; // the node the picker is open for
$('f-icon').onclick = () => {
  iconOpen = iconOpen === sel ? null : sel;
  webOpen = null; setPopup('formatbar', null);
  $('ic-search').value = ''; filterIcons();
  updateFormatBar();
  if (iconOpen !== null) $('ic-search').focus();
};
$('ic-none').onclick = () => sel !== null && act('set_icon', { id: sel, name: null });
for (const b of document.querySelectorAll('#ic-place button')) b.onclick = () => act('set_icon', { id: sel, place: b.dataset.place });
for (const b of document.querySelectorAll('#ic-size button')) b.onclick = () => act('set_icon', { id: sel, size: b.dataset.size });

function filterIcons() {
  const words = $('ic-search').value.toLowerCase().split(/[\s-]+/).filter(Boolean);
  let any = false;
  for (const box of document.querySelectorAll('#ic-list .icons')) {
    let some = false;
    for (const b of box.children) {
      b.hidden = !words.every((w) => b.dataset.icon.includes(w));
      some ||= !b.hidden;
    }
    box.hidden = box.previousElementSibling.hidden = !some;
    any ||= some;
  }
  const none = $('ic-list').querySelector('p');
  if (none) none.hidden = any;
}
$('ic-search').oninput = filterIcons;
// What is typed in the search stays there; on the buttons, only the keys that
// press them. The rest are the usual keys of the map.
$('iconpick').addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); iconOpen = null; updateFormatBar(); return; }
  const searching = e.target === $('ic-search'), mod = e.ctrlKey || e.metaKey;
  if (searching && mod && 'son'.includes(e.key.toLowerCase())) return;
  if (searching || [' ', 'Enter', 'Tab'].includes(e.key)) e.stopPropagation();
});
$('iconpick').addEventListener('paste', (e) => e.stopPropagation());

function updateIconPicker(m, n) {
  const box = $('iconpick');
  if (iconOpen !== sel || n?.image) iconOpen = null;
  box.hidden = iconOpen === null || !m;
  if (box.hidden) return;
  const icon = m.icon;
  $('ic-none').classList.toggle('on', !icon);
  for (const b of document.querySelectorAll('#ic-list button')) b.classList.toggle('on', b.dataset.icon === icon?.name);
  for (const [name, key] of [['#ic-place', 'place'], ['#ic-size', 'size']]) {
    for (const b of document.querySelectorAll(name + ' button')) {
      b.disabled = !icon;
      b.classList.toggle('on', b.dataset[key] === icon?.[key]);
    }
  }
  placeAbove(box, $('f-add'));
}
// Puts a panel over the format bar, level with the button that opens it.
function placeAbove(box, button) {
  const b = button.getBoundingClientRect(), half = box.offsetWidth / 2;
  box.style.left = Math.max(half + 8, Math.min(innerWidth - half - 8, b.left + b.width / 2)) + 'px';
  box.style.top = $('formatbar').getBoundingClientRect().top - box.offsetHeight - 8 + 'px';
}

// ---------- Images ----------
// Pictures are stored once in Rust. The scene only names them, so the bytes
// are fetched on first use and kept here, keyed by fingerprint (an id can be
// handed out again after an undo, the fingerprint cannot).
const pictures = new Map(); // key -> data URL
const loadingPictures = new Set();
function assetHref(asset, key) {
  const hit = pictures.get(key);
  if (hit) return hit;
  if (!loadingPictures.has(key)) {
    loadingPictures.add(key);
    call('get_asset', { id: asset }).then((r) => {
      pictures.set(key, `data:${r.mime};base64,${r.data}`);
      loadingPictures.delete(key);
      if (S) render();
    }).catch(() => loadingPictures.delete(key));
  }
  return null;
}

function drawFreeImages() {
  for (const f of S.scene.images) {
    const r = f.rect, href = assetHref(f.asset, f.key);
    const box = { x: r.cx - r.w / 2, y: r.cy - r.h / 2, width: r.w, height: r.h, 'data-fid': f.id, 'data-fimg': f.id,
      ...shaded(f.shadow) };
    if (href) el('image', { ...box, href, preserveAspectRatio: 'none', class: 'fimg' }, world);
    else el('rect', { ...box, class: 'imgph fimg' }, world);
  }
}

// The picture that is selected, either a free one or the one inside the selected node.
function imageBox() {
  if (selFree !== null) {
    const f = S.scene.images.find((i) => i.id === selFree);
    return f ? { kind: 'free', id: f.id, rect: f.rect } : null;
  }
  const n = sel === null ? null : nodeById(sel);
  return n && n.image ? { kind: 'node', id: n.id, rect: n.image.rect } : null;
}

const CORNERS = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
function drawImageHandles() {
  const b = imageBox();
  if (!b || editing) return;
  const r = b.rect;
  if (b.kind === 'free') {
    el('rect', { class: 'sel fsel', x: r.cx - r.w / 2 - 3, y: r.cy - r.h / 2 - 3, width: r.w + 6, height: r.h + 6 }, world);
  }
  for (const [a, c] of CORNERS) {
    el('circle', { class: 'ih ' + (a * c > 0 ? 'nwse' : 'nesw'), cx: r.cx + a * r.w / 2, cy: r.cy + c * r.h / 2,
      r: 7, 'data-ih': `${a},${c}` }, world);
  }
}

// Shows a picture at another width without asking Rust: used while a handle
// or the slider is moving. The change is sent once, when it is released.
function previewImageWidth(b, width) {
  const r = b.rect, h = width * r.h / r.w;
  const img = world.querySelector(b.kind === 'free' ? `[data-fimg="${b.id}"]` : `[data-nimg="${b.id}"]`);
  if (img) {
    img.setAttribute('x', r.cx - width / 2); img.setAttribute('y', r.cy - h / 2);
    img.setAttribute('width', width); img.setAttribute('height', h);
  }
  for (const hd of world.querySelectorAll('.ih')) {
    const [a, c] = hd.getAttribute('data-ih').split(',').map(Number);
    hd.setAttribute('cx', r.cx + a * width / 2); hd.setAttribute('cy', r.cy + c * h / 2);
  }
  const fs = world.querySelector('.fsel');
  if (fs) {
    fs.setAttribute('x', r.cx - width / 2 - 3); fs.setAttribute('y', r.cy - h / 2 - 3);
    fs.setAttribute('width', width + 6); fs.setAttribute('height', h + 6);
  }
}
const clampWidth = (w) => Math.max(24, Math.min(2400, w));

function updateImageBar() {
  const b = imageBox(), bar = $('imagebar');
  bar.hidden = !b || !!editing;
  if (bar.hidden) return;
  bar.style.bottom = $('formatbar').hidden ? '46px' : 54 + $('formatbar').offsetHeight + 'px';
  const w = Math.round(b.rect.w);
  $('i-size').value = w;
  $('i-size-val').textContent = w + ' px';
  $('i-replace').hidden = b.kind === 'free';
  $('i-remove').textContent = b.kind === 'free' ? 'Delete' : 'Remove';
}

$('i-size').oninput = (e) => {
  const b = imageBox();
  if (!b) return;
  const w = Number(e.target.value);
  $('i-size-val').textContent = w + ' px';
  previewImageWidth(b, w);
};
$('i-size').onchange = (e) => {
  const b = imageBox();
  if (b) act('set_image_width', { kind: b.kind, id: b.id, width: Number(e.target.value) });
};
$('i-replace').onclick = async () => {
  const f = await pickImage();
  if (f && sel !== null) addImage(f, 'attach', { id: sel });
};
$('i-remove').onclick = () => {
  const b = imageBox();
  if (!b) return;
  if (b.kind === 'free') act('delete_free_image', { id: b.id });
  else act('remove_node_image', { id: b.id });
};

const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'image/svg+xml'];
const loadImageEl = (url) => new Promise((res, rej) => {
  const i = new Image();
  i.onload = () => res(i);
  i.onerror = () => rej(new Error('Could not read this image'));
  i.src = url;
});
const blobToBase64 = (blob) => new Promise((res, rej) => {
  const r = new FileReader();
  r.onload = () => res(String(r.result).split(',')[1]);
  r.onerror = () => rej(new Error('Could not read this image'));
  r.readAsDataURL(blob);
});

// Reads a file into { mime, data (base64), w, h }. Big pictures are scaled
// down first (longest side 1600 px) so maps and save files stay light.
async function readImage(file) {
  if (!IMAGE_TYPES.includes(file.type)) throw new Error('Use a PNG, JPEG, GIF, WebP or SVG image');
  const url = URL.createObjectURL(file);
  try {
    const img = await loadImageEl(url);
    let w = img.naturalWidth || 300, h = img.naturalHeight || 200;
    let blob = file, mime = file.type;
    const MAXSIDE = 1600;
    if (mime !== 'image/svg+xml' && (Math.max(w, h) > MAXSIDE || file.size > 2.5e6)) {
      const k = Math.min(1, MAXSIDE / Math.max(w, h));
      const c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(w * k)); c.height = Math.max(1, Math.round(h * k));
      c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
      mime = mime === 'image/jpeg' ? 'image/jpeg' : 'image/png';
      blob = await new Promise((r) => c.toBlob(r, mime, 0.9));
      if (!blob) throw new Error('Could not process this image');
      w = c.width; h = c.height;
    }
    if (blob.size > 8e6) throw new Error('This image is too large (8 MB at most)');
    return { mime, data: await blobToBase64(blob), w, h };
  } finally {
    URL.revokeObjectURL(url);
  }
}

function pickImage() {
  return new Promise((resolve) => {
    const inp = $('img-input');
    inp.value = '';
    inp.onchange = () => resolve(inp.files[0] || null);
    inp.click();
  });
}

// mode "node": new child of opts.parent. "attach": into node opts.id.
// "free": on the canvas at opts.x, opts.y.
async function addImage(file, mode, opts = {}) {
  let img;
  try { img = await readImage(file); } catch (e) { toast(String(e.message || e)); return; }
  const st = await act('add_image', { mode, mime: img.mime, data: img.data, pixel_width: img.w, pixel_height: img.h, ...opts });
  if (!st) return;
  selLink = null;
  if (mode === 'free') { selFree = st.new_free; sel = null; render(); return; }
  selFree = null; sel = st.new_id; render(); ensureVisible(st.new_id);
}
const viewCentre = () => toWorld(innerWidth / 2, innerHeight / 2);

$('b-img-node').onclick = async () => {
  const f = await pickImage();
  if (f) addImage(f, 'node', { parent: sel ?? S.root });
};
$('b-img-free').onclick = async () => {
  const f = await pickImage();
  if (f) { const c = viewCentre(); addImage(f, 'free', { x: c.x, y: c.y }); }
};
$('f-image').onclick = async () => {
  const f = await pickImage();
  if (f && sel !== null) addImage(f, 'attach', { id: sel });
};

// Paste an image: ask whether it becomes a node or a free picture. The
// target node is fixed at paste time, so a click elsewhere cannot change it.
let pendingPaste = null; // { file, parent }
function askPasteMode(file) {
  pendingPaste = { file, parent: sel ?? S.root };
  const n = nodeById(pendingPaste.parent);
  $('pc-node').textContent = n && n.text.trim() ? `Node under "${n.text.trim().split('\n')[0].slice(0, 24)}"` : 'Node';
  $('pastechoice').hidden = false;
  $('pc-node').focus();
}
function closePaste(mode) {
  const p = pendingPaste;
  pendingPaste = null;
  $('pastechoice').hidden = true;
  if (!p || !mode) return;
  if (mode === 'node') addImage(p.file, 'node', { parent: p.parent });
  else { const c = viewCentre(); addImage(p.file, 'free', { x: c.x, y: c.y }); }
}
$('pc-node').onclick = () => closePaste('node');
$('pc-free').onclick = () => closePaste('free');
$('pc-cancel').onclick = () => closePaste(null);
addEventListener('paste', (e) => {
  if (editing || leaving || asking || pendingPaste) return;
  const branch = copiedBranch(e.clipboardData?.getData('text/html') || '');
  if (branch) { e.preventDefault(); addBranch('paste_branch', () => ({ json: branch, parent: sel })); return; }
  const item = [...(e.clipboardData?.items || [])].find((i) => i.kind === 'file' && i.type.startsWith('image/'));
  const f = item && item.getAsFile();
  if (!f) return;
  e.preventDefault();
  askPasteMode(f);
});
// Drop an image file: onto a node it becomes a child node, elsewhere a free picture.
addEventListener('dragover', (e) => {
  if ([...(e.dataTransfer?.types || [])].includes('Files')) e.preventDefault();
});
addEventListener('drop', (e) => {
  const f = [...(e.dataTransfer?.files || [])].find((x) => x.type.startsWith('image/'));
  if (!f) return;
  e.preventDefault();
  if (leaving || asking) return;
  const w = toWorld(e.clientX, e.clientY), t = nodeAt(w, null);
  if (t) addImage(f, 'node', { parent: t.id });
  else addImage(f, 'free', { x: w.x, y: w.y });
});

// ---------- Branches ----------
// A copied branch travels in the clipboard as HTML: the outline, which other
// programs show, inside an element that carries the branch itself.
function branchHtml(c) {
  const box = document.createElement('div');
  box.setAttribute('data-mindloom', c.json);
  for (const row of c.text.trimEnd().split('\n')) {
    const line = document.createElement('div');
    line.textContent = row.replace(/\t/g, '\u00a0\u00a0\u00a0\u00a0');
    box.appendChild(line);
  }
  return box.outerHTML;
}
function copiedBranch(html) {
  if (!html.includes('data-mindloom')) return null;
  return new DOMParser().parseFromString(html, 'text/html').querySelector('[data-mindloom]')?.getAttribute('data-mindloom') || null;
}

// The clipboard must be asked for while the key is being handled, so it gets
// the promise of a content. Resolves to true once the copy is really there.
async function copyBranch(id, cut = false) {
  const copy = act('copy_branch', { id, cut }).then((c) => {
    if (!c) throw null; // already reported
    return c;
  });
  const as = (type, make) => copy.then((c) => new Blob([make(c)], { type }));
  const content = { 'text/plain': as('text/plain', (c) => c.text), 'text/html': as('text/html', branchHtml) };
  for (const p of Object.values(content)) p.catch(() => {});
  let written = true;
  try {
    await navigator.clipboard.write([new ClipboardItem(content)]);
  } catch (e) {
    written = false; // not allowed here, or nothing to write
  }
  const c = await copy.catch(() => null);
  if (!c) return false;
  if (written || copyByEvent(c)) return true;
  toast('Could not copy this branch');
  return false;
}
// The older way to the clipboard, where the one above is not allowed.
function copyByEvent(c) {
  let done = false;
  const fill = (e) => {
    e.preventDefault(); e.stopPropagation();
    e.clipboardData.setData('text/plain', c.text);
    e.clipboardData.setData('text/html', branchHtml(c));
    done = true;
  };
  addEventListener('copy', fill, true);
  try { document.execCommand('copy'); } finally { removeEventListener('copy', fill, true); }
  return done;
}
async function cutBranch(id) {
  if (await copyBranch(id, true)) await act('delete', { id });
}

// While a command is choosing the next selection, keys wait for it: they must
// never act on the node that was selected before.
let selecting = null;
function selects(work) {
  return (...args) => {
    const p = work(...args).finally(() => { if (selecting === p) selecting = null; });
    selecting = p;
    return p;
  };
}

// Runs a command that adds a branch, and selects it.
const addBranch = selects(async (cmd, args) => {
  const st = await act(cmd, args);
  if (!st) return;
  sel = st.new_id; selLink = null; selFree = null;
  render(); ensureVisible(sel);
});

const ARROWS = { ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down' };
// Arrow keys move the selection; with Alt they move the branch.
const arrowKey = selects(async (direction, alt) => {
  if (selLink !== null || selFree !== null) return;
  if (!alt) {
    const r = await act('neighbour', { id: sel, direction });
    if (!r || r.id === null || editing) return;
    sel = r.id; render();
  } else if (sel === null) return;
  else if (direction === 'Up' || direction === 'Down') await act('reorder', { id: sel, direction });
  else await act('set_side', { id: sel, side: direction });
  if (sel !== null && !editing) ensureVisible(sel);
});

// ---------- Formulas ----------
// Rust finds the formulas in a label, places them and keeps their drawings.
// Here they are only typeset, with MathJax, and handed over as SVG.
const NEW_MAP = ['new', 'load_json', 'import_opml', 'open_file', 'recover'];
const formulaBodies = new Map(); // key -> drawing, as checked by Rust
const triedFormulas = new Set(); // keys that could not be rendered
const typeset = new Map(); // key -> { svg } or { error }

// MathJax is big, so it is loaded by the first formula that needs it.
let mathLoading = null;
function loadMath() {
  if (mathLoading) return mathLoading;
  window.MathJax = {
    startup: { typeset: false },
    tex: { packages: ['base', 'ams', 'boldsymbol', 'cancel', 'color', 'mhchem', 'textmacros', 'unicode', 'upgreek'] },
    // Each drawing carries its own outlines, so it can be stored on its own.
    svg: { fontCache: 'none' },
    options: { enableMenu: false, enableAssistiveMml: false },
  };
  mathLoading = new Promise((resolve, reject) => {
    const s = document.createElement('script');
    s.src = 'vendor/mathjax/tex-svg-full.js';
    s.onload = resolve;
    s.onerror = () => reject(new Error('Could not load the formula renderer'));
    document.head.appendChild(s);
  }).then(() => MathJax.startup.promise);
  mathLoading.catch(() => { mathLoading = null; });
  return mathLoading;
}

async function typesetFormula(f) {
  if (typeset.has(f.key)) return typeset.get(f.key);
  await loadMath();
  let out;
  try {
    MathJax.texReset(); // formulas must not depend on the ones before them
    const svg = MathJax.tex2svg(f.tex, { display: f.display }).querySelector('svg');
    const bad = svg.querySelector('[data-mjx-error]');
    // MathJax draws the rules inside tables through its style sheet, which
    // does not travel with the drawing.
    for (const l of svg.querySelectorAll('[data-line], [data-frame]')) {
      l.setAttribute('stroke-width', 70);
      l.setAttribute('fill', 'none');
      if (l.classList.contains('mjx-dashed')) l.setAttribute('stroke-dasharray', '140');
      if (l.classList.contains('mjx-dotted')) {
        l.setAttribute('stroke-dasharray', '0 140'); l.setAttribute('stroke-linecap', 'round');
      }
    }
    out = bad ? { error: bad.getAttribute('data-mjx-error') } : { svg: new XMLSerializer().serializeToString(svg) };
  } catch (e) {
    out = { error: String(e.message || e) };
  }
  typeset.set(f.key, out);
  return out;
}

// The formulas that can be typeset, in the form Rust takes them.
async function renderings(list) {
  const out = [];
  for (const f of list) {
    const r = await typesetFormula(f);
    if (r.svg) out.push({ tex: f.tex, display: f.display, svg: r.svg });
  }
  return out;
}
const parseText = async (text) => (await call('parse_text', { text })).lines;
async function formulasOf(text) {
  if (!text.includes('\\(')) return [];
  try {
    return await renderings((await parseText(text)).flat().filter((s) => s.key));
  } catch (e) {
    toast(String(e.message || e));
    return []; // the text is saved anyway, and shows its source
  }
}

// Drawings do not travel with every scene: the ones not seen yet are fetched.
async function fetchFormulas(st) {
  const keys = new Set(st.scene.nodes.flatMap((n) => n.runs).filter((r) => r.key && !formulaBodies.has(r.key)).map((r) => r.key));
  if (!keys.size) return;
  const got = (await call('get_formulas', { keys: [...keys] })).formulas;
  for (const k in got) formulaBodies.set(k, got[k]);
}

// Renders what the map lacks, for example after importing an outline.
async function renderMissing() {
  const todo = S.missing_formulas.filter((f) => !triedFormulas.has(f.key));
  if (!todo.length) return;
  for (const f of todo) triedFormulas.add(f.key);
  try {
    const formulas = await renderings(todo);
    if (!formulas.length) return;
    const st = await act('store_formulas', { formulas });
    const left = new Set(st?.missing_formulas.map((f) => f.key));
    if (st) for (const f of todo) if (!left.has(f.key)) triedFormulas.delete(f.key);
  } catch (e) {
    toast(String(e.message || e));
  }
}

// Live preview under the editor.
let previewRun = 0;
async function updatePreview() {
  const run = ++previewRun, box = $('preview'), text = textOf(readEditor());
  if (!text.includes('\\(')) { box.hidden = true; placeMathBar(); return; }
  const rows = [];
  try {
    for (const line of await parseText(text)) {
      const row = document.createElement('div'), reasons = [];
      for (const s of line) {
        const part = document.createElement('span');
        const r = s.key ? await typesetFormula(s) : null;
        if (!r) part.textContent = s.text;
        else if (r.svg) part.innerHTML = r.svg;
        else {
          part.className = 'bad'; part.textContent = s.tex;
          const why = document.createElement('div');
          why.className = 'why'; why.textContent = r.error;
          reasons.push(why);
        }
        row.appendChild(part);
      }
      rows.push(row, ...reasons);
    }
  } catch (e) {
    toast(String(e.message || e));
  }
  if (run !== previewRun || !editing) return; // something newer was typed
  box.replaceChildren(...rows);
  box.hidden = !rows.length;
  placeMathBar();
}

function placeMathBar() {
  const bar = $('mathbar'), e = editor.getBoundingClientRect();
  bar.hidden = editor.hidden;
  if (bar.hidden) return;
  const half = bar.offsetWidth / 2, below = e.bottom + 6;
  bar.style.left = Math.max(half + 8, Math.min(innerWidth - half - 8, e.left + e.width / 2)) + 'px';
  bar.style.top = (below + bar.offsetHeight < innerHeight ? below : Math.max(8, e.top - 6 - bar.offsetHeight)) + 'px';
}

// Puts the delimiters around the selected text, or leaves the cursor between them.
function insertFormula(before, after) {
  const s = getSelection(), picked = s.toString().replace(/\s*\n\s*/g, ' ');
  // Inside an empty formula, for example to turn it into a reaction.
  const t = s.anchorNode, at = s.anchorOffset;
  if (s.isCollapsed && t?.nodeType === Node.TEXT_NODE && t.data.slice(at - 2, at) === '\\(' && t.data.slice(at, at + 2) === '\\)') {
    s.setBaseAndExtent(t, at - 2, t, at + 2);
  }
  document.execCommand('insertText', false, before + picked + after);
  for (let i = 0; i < after.length; i++) s.modify('move', 'backward', 'character');
}
// Pressing the bar must not take the focus: losing it closes the editor.
$('mathbar').addEventListener('mousedown', (e) => e.preventDefault());
$('m-formula').onclick = () => insertFormula('\\(', '\\)');
$('m-reaction').onclick = () => insertFormula('\\(\\ce{', '}\\)');

// ---------- Fonts ----------
// The catalogue lives in Rust. Here it only becomes @font-face rules and the
// picker, so adding a font never needs a change in this file.
let fontsReady = false;
function setupFonts(fonts) {
  if (fontsReady) return;
  fontsReady = true;
  const css = fonts.flatMap((f) => f.files.map((x) =>
    `@font-face{font-family:'${f.name}';font-weight:${x.weight};src:url(fonts/${x.file}) format('woff2');font-display:swap;}`));
  const st = document.createElement('style');
  st.textContent = css.join('\n');
  document.head.appendChild(st);
  const picker = $('f-font');
  for (const f of fonts) {
    const o = document.createElement('option');
    o.value = f.name; o.textContent = f.name; o.style.fontFamily = f.stack;
    picker.appendChild(o);
  }
  picker.onchange = (e) => { if (sel !== null) act('set_format', { id: sel, font: e.target.value }); };
  // Preload so the first render and the editor never flash a fallback face.
  for (const f of fonts) document.fonts.load(`20px '${f.name}'`).catch(() => {});
}
const stackOf = (name) => (S.fonts.find((f) => f.name === name) || S.fonts[0]).stack;

// ---------- Links ----------
function drawLinks() {
  const g = el('g', {}, world);
  for (const l of S.scene.links) {
    if (l.id === selLink) {
      el('path', { class: 'linksel', d: l.path, 'stroke-width': l.width + 10 }, g);
    }
    el('path', { d: l.path, fill: 'none', stroke: l.color, 'stroke-width': l.width, 'stroke-linecap': 'round',
      'stroke-dasharray': l.style === 'Dashed' ? `${l.width * 3} ${l.width * 2.4}` : 'none',
      'pointer-events': 'none' }, g);
    for (const head of [l.arrow_end, l.arrow_start]) {
      if (!head.length) continue;
      el('polygon', { points: head.map((p) => `${p.x},${p.y}`).join(' '), fill: l.color, stroke: l.color,
        'stroke-width': 1, 'stroke-linejoin': 'round', 'pointer-events': 'none' }, g);
    }
    el('path', { class: 'linkhit', d: l.path, 'data-link': l.id }, g);
  }
}

// Where a link visibly starts and ends (the arrow tip when there is one).
function linkEnds(l) {
  const nums = l.path.split(/[ML\s]+/).filter(Boolean).map(Number);
  const first = { x: nums[0], y: nums[1] };
  const last = { x: nums[nums.length - 2], y: nums[nums.length - 1] };
  return {
    start: l.arrow_start.length ? l.arrow_start[0] : first,
    end: l.arrow_end.length ? l.arrow_end[0] : last,
  };
}
// Bow of the curve for a pointer at world position w. The curve's midpoint
// sits 0.75 * bend * length away from the straight line between the nodes.
function bendFor(l, w) {
  const dx = l.cb.x - l.ca.x, dy = l.cb.y - l.ca.y;
  const dist = Math.hypot(dx, dy) || 1;
  const nx = -dy / dist, ny = dx / dist;
  const off = (w.x - (l.ca.x + l.cb.x) / 2) * nx + (w.y - (l.ca.y + l.cb.y) / 2) * ny;
  return Math.max(-1.5, Math.min(1.5, off / (0.75 * dist)));
}
function drawLinkHandles() {
  const l = selLink === null ? null : S.scene.links.find((x) => x.id === selLink);
  if (!l || editing) return;
  const { start, end } = linkEnds(l);
  const g = el('g', { class: 'linkhandles' }, world);
  const add = (which, p, cls) => el('circle', { class: 'lh ' + cls, cx: p.x, cy: p.y, r: 7, 'data-lh': which }, g);
  add('from', start, 'lh-end');
  add('to', end, 'lh-end');
  add('bend', l.mid, 'lh-bend');
}
function nodeAt(w, skip) {
  return S.scene.nodes.find((n) => n.id !== skip && Math.abs(w.x - n.rect.cx) < n.rect.w / 2 + 6 &&
    Math.abs(w.y - n.rect.cy) < n.rect.h / 2 + 6);
}

function addLinkSwatch(c) {
  const i = document.createElement('i');
  i.style.background = c; i.title = c;
  i.onclick = () => selLink !== null && act('set_link', { id: selLink, color: c });
  $('link-swatches').appendChild(i);
}
for (const b of document.querySelectorAll('#link-style button')) {
  b.onclick = () => selLink !== null && act('set_link', { id: selLink, style: b.dataset.style });
}
for (const b of document.querySelectorAll('#link-arrow button')) {
  b.onclick = () => selLink !== null && act('set_link', { id: selLink, arrow: b.dataset.arrow });
}
$('link-delete').onclick = () => selLink !== null && act('delete_link', { id: selLink });

function updateLinkBar() {
  const l = selLink === null ? null : S.scene.links.find((x) => x.id === selLink);
  $('linkbar').hidden = !l || !!editing;
  if (!l) return;
  for (const b of document.querySelectorAll('#link-style button')) b.classList.toggle('on', b.dataset.style === l.style);
  for (const b of document.querySelectorAll('#link-arrow button')) b.classList.toggle('on', b.dataset.arrow === l.arrow);
}

function setLinkMode(on) {
  linkMode = on;
  svg.classList.toggle('linking', on);
  if (!on) $('toast').hidden = true;
}
function startLink() {
  if (sel === null) { toast('Select a node first, then press Link'); return; }
  setLinkMode(true);
  toast('Now click the node to link to (Esc cancels)', true);
}
async function finishLink(target) {
  const from = sel;
  setLinkMode(false);
  if (from === null || target === from) return;
  const st = await act('add_link', { from, to: target });
  if (st) { sel = null; selLink = st.new_link; render(); }
}

// ---------- Width of the text ----------
// The selected node, if its text can be made narrower or wider.
const widthNode = () => {
  const n = sel === null ? null : nodeById(sel);
  // One character has nowhere to go: a handle that does not move would mislead.
  return n?.wrap && (n.wrap.limit || n.wrap.most - n.wrap.least > 1) ? n : null;
};
// Where the handle of a side goes: at the edge of the text or, if that is out
// of the window, at the edge of the window, or a long text could not be reached.
function widthHandleX(n, d) {
  const r = n.wrap.rect, edge = r.cx + d * (r.w / 2 + WIDTH_GAP);
  const seen = toWorld(d > 0 ? innerWidth - noteRoom() - 30 : 30, 0).x;
  // Never past the narrowest the text can be.
  const least = n.central ? r.cx + d * n.wrap.least / 2 : r.cx - d * (r.w / 2 - n.wrap.least);
  return d * Math.min(d * edge, Math.max(d * seen, d * least + WIDTH_GAP));
}
const WIDTH_GAP = 4; // between the text and the middle of the bar
// A handle at the middle of the edge of the text, away from the branch; a
// central idea has one on each side. Drawn again when the view moves.
function placeWidthHandles() {
  world.querySelectorAll('.wh').forEach((g) => g.remove());
  const n = widthNode();
  if (!n || editing) return;
  const r = n.wrap.rect, h = Math.min(30, Math.max(14, r.h * 0.6));
  // The bar sits just outside the text; around it a wider area, about 24
  // pixels on the screen, takes the pointer, so the node is not grabbed instead.
  const grip = 24 / view.k;
  for (const d of n.central ? [-1, 1] : [n.side === 'Left' ? -1 : 1]) {
    const x = widthHandleX(n, d), g = el('g', { class: 'wh', 'data-wh': d }, world);
    el('rect', { class: 'grip', x: x - grip / 2, y: r.cy - Math.max(h, grip) / 2, width: grip,
      height: Math.max(h, grip) }, g);
    el('rect', { class: 'bar', x: x - 3, y: r.cy - h / 2, width: 6, height: h, rx: 3 }, g);
  }
}
// While the handle moves, Rust lays the map out again at that width without
// changing it; the width is chosen, in one step, on release. One request at a
// time: the latest width waits for the one being shown.
async function previewWidth(d) {
  if (d.busy) { d.again = true; return; }
  d.busy = true;
  try {
    const { preview } = await call('preview_text_width', { id: d.id, width: d.width });
    if (drag !== d) return; // released meanwhile: the real state wins
    const kept = search.seen === S;
    S = { ...d.base, scene: preview };
    if (kept) search.seen = S;
    render();
  } catch (e) {
    toast(String(e.message || e));
  } finally {
    d.busy = false;
  }
  if (d.again && drag === d) { d.again = false; previewWidth(d); }
}

// ---------- Thickness of the branches ----------
// As for the width of a text: Rust shows the map while the slider moves, and
// the thickness is chosen, in one step, on release.
let thick = null;
function showThickness(percent) {
  const { least, most } = S.thickness;
  Object.assign($('t-thick'), { min: least, max: most, value: percent });
  $('t-thick-val').textContent = Math.round(percent) + '%';
}
function previewThickness(d) {
  if (d.waiting) return; // it will show the latest one
  d.waiting = true;
  const run = async () => {
    d.waiting = false;
    if (thick !== d) return;
    try {
      const { preview } = await call('preview_thickness', { percent: d.percent });
      if (thick !== d) return; // released meanwhile: the real state wins
      const kept = search.seen === S;
      S = { ...S, scene: preview };
      if (kept) search.seen = S;
      render();
    } catch (e) {
      toast(String(e.message || e));
    }
  };
  queue = queue.then(run, run);
}
async function chooseThickness(percent) {
  thick = null;
  if (!await act('set_thickness', { percent })) act('state');
}

// ---------- Bending branches ----------
// The branch that reaches the selected node shows two dots to drag.
const bentBranch = () => (sel === null ? null : S.scene.branches.find((b) => b.to === sel && b.dots));
function drawBranchDots() {
  const b = bentBranch();
  if (!b || editing) return;
  b.dots.forEach((p, i) => el('circle', { class: 'bd', cx: p.x, cy: p.y, r: 6, 'data-bd': i }, world));
}
// The curve through the dots, drawn while one moves. Rust shapes the real one.
function previewBend(b, dots) {
  world.querySelector('.lh-preview')?.remove();
  const at = (k) => {
    const r1 = 27 * dots[0][k] - 8 * b.start[k] - b.end[k], r2 = 27 * dots[1][k] - b.start[k] - 8 * b.end[k];
    return [(2 * r1 - r2) / 18, (2 * r2 - r1) / 18];
  };
  const [x1, x2] = at('x'), [y1, y2] = at('y');
  const path = el('path', { class: 'lh-preview', fill: 'none',
    d: `M${b.start.x} ${b.start.y} C${x1} ${y1} ${x2} ${y2} ${b.end.x} ${b.end.y}` });
  world.insertBefore(path, world.querySelector('.bd'));
  world.querySelectorAll('.bd').forEach((c, i) => { c.setAttribute('cx', dots[i].x); c.setAttribute('cy', dots[i].y); });
}
for (const b of document.querySelectorAll('#f-branch button')) {
  b.onclick = () => sel !== null && act('set_branch_style', { id: sel, style: b.dataset.style });
}

// ---------- Format bar ----------
function addSwatch(box, color, choose) {
  const b = document.createElement('button');
  b.style.background = b.title = b.dataset.color = color;
  b.onclick = () => choose(color);
  $(box).appendChild(b);
}
$('f-color').oninput = (e) => sel !== null && act('set_color', { id: sel, color: e.target.value });
for (const b of document.querySelectorAll('#shapes button')) {
  b.onclick = () => sel !== null && act('set_shape', { id: sel, shape: b.dataset.shape });
}
$('f-bold').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, bold: !m.bold }); };
$('f-italic').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, italic: !m.italic }); };
$('f-underline').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, underline: !m.underline }); };
$('f-strike').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, strike: !m.strike }); };
const allItems = (m, kind) => m.lines.some((l) => l.list === kind) && m.lines.every((l) => l.list === kind || !l.parts.length);
for (const [b, kind] of [['f-bullet', 'Bullet'], ['f-number', 'Number']]) {
  $(b).onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, list: allItems(m, kind) ? 'None' : kind }); };
}

const allAligned = (m, align) => m.lines.every((l) => l.align === align);
for (const b of document.querySelectorAll('#f-align button')) {
  b.onclick = () => sel !== null && act('set_format', { id: sel, align: b.dataset.align });
}

// Soft colours for the ground of a text, so it stays easy to read.
const BACKGROUNDS = ['#ffe3e0', '#ffe9cc', '#fff4bf', '#e0f5d0', '#d2f3f1', '#d9ebff', '#e8dfff', '#fbe0f4', '#e6e9ef'];
const setBackground = (color) => sel !== null && act('set_background', { id: sel, color });
for (const c of BACKGROUNDS) addSwatch('bg-swatches', c, setBackground);
$('bg-none').onclick = () => setBackground(null);
// While the colour is being chosen it is only shown; the choice is one step.
$('bg-color').oninput = (e) => world.querySelector(`g[data-id="${sel}"] .textbg`)?.setAttribute('fill', e.target.value);
$('bg-color').onchange = (e) => setBackground(e.target.value);

for (const b of document.querySelectorAll('#f-fill button')) {
  b.onclick = () => sel !== null && act('set_fill', { id: sel, fill: b.dataset.fill });
}

$('f-smaller').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, font_size: m.font_size - 2 }); };
$('f-bigger').onclick = () => { const m = meta(sel); m && act('set_format', { id: sel, font_size: m.font_size + 2 }); };

function updateFormatBar() {
  const bar = $('formatbar');
  bar.hidden = sel === null || !!editing;
  if (bar.hidden) { setPopup('formatbar', null); updateIconPicker(null); updateWebPicker(null); return; }
  const m = meta(sel), n = nodeById(sel);
  for (const b of document.querySelectorAll('#shapes button')) b.classList.toggle('on', b.dataset.shape === m.shape);
  for (const b of document.querySelectorAll('#f-branch button')) b.classList.toggle('on', b.dataset.style === m.branch_style);
  $('f-label').textContent = m.label || 'Add a label';
  $('f-label').disabled = n.central;
  $('f-label').classList.toggle('on', !!m.label);
  for (const b of document.querySelectorAll('#f-fill button')) {
    b.disabled = m.shape === 'None';
    b.classList.toggle('on', !b.disabled && b.dataset.fill === m.fill);
  }
  $('f-icon').disabled = !!n.image;
  $('f-icon').classList.toggle('on', !!n.icon);
  updateIconPicker(m, n);
  $('f-web').classList.toggle('on', !!signOf(n, 'Web'));
  updateWebPicker(n);
  $('f-font').value = m.font;
  $('f-bold').classList.toggle('on', m.bold);
  $('f-italic').classList.toggle('on', m.italic);
  $('f-underline').classList.toggle('on', m.underline);
  $('f-strike').classList.toggle('on', m.strike);
  $('f-bullet').classList.toggle('on', allItems(m, 'Bullet'));
  $('f-number').classList.toggle('on', allItems(m, 'Number'));
  for (const b of document.querySelectorAll('#f-align button')) b.classList.toggle('on', allAligned(m, b.dataset.align));
  $('bg-none').classList.toggle('on', !m.background);
  for (const b of $('bg-swatches').children) b.classList.toggle('on', b.dataset.color === m.background);
  $('bg-color').value = m.background || '#ffffff';
  for (const b of $('swatches').children) b.classList.toggle('on', b.dataset.color === n.color);
  $('f-color').value = $('f-dot').style.background = n.color;
  $('b-fold').textContent = n.collapsed ? 'Unfold' : 'Fold';
  $('b-fold').disabled = !n.has_children;
  $('b-delete').disabled = sel === S.root;
  placePopup('formatbar');
}

// ---------- Menus and panels ----------
// A button with `data-popup` opens the box with that id, under the toolbar or
// above the format bar, one at a time for each. A menu closes after a choice or
// a press elsewhere; a panel stays, so its choices can be tried on the map.
const popups = { toolbar: null, formatbar: null }; // the button whose box is open
const boxOf = (button) => $(button.dataset.popup);
const isMenu = (button) => boxOf(button).getAttribute('role') === 'menu';
const controls = (box) => [...box.querySelectorAll('button, select, input')].filter((c) => !c.disabled && c.offsetParent);

function setPopup(bar, button) {
  const was = popups[bar];
  if (was === button) return;
  if (was) { boxOf(was).hidden = true; was.setAttribute('aria-expanded', 'false'); }
  popups[bar] = button;
  if (!button) return;
  if (bar === 'formatbar') { iconOpen = webOpen = null; $('iconpick').hidden = $('webpick').hidden = true; }
  boxOf(button).hidden = false;
  button.setAttribute('aria-expanded', 'true');
  placePopup(bar);
}
function placePopup(bar) {
  const button = popups[bar];
  if (!button) return;
  const box = boxOf(button);
  if (bar === 'formatbar') { placeAbove(box, button); return; }
  const b = button.getBoundingClientRect();
  box.style.left = Math.max(8, Math.min(innerWidth - box.offsetWidth - 8, b.left - 4)) + 'px';
  box.style.top = b.bottom + 12 + 'px';
}
// Moves the focus by one control, around the ends.
function stepFocus(box, by) {
  const list = controls(box), at = list.indexOf(document.activeElement);
  list[at < 0 ? (by > 0 ? 0 : list.length - 1) : (at + by + list.length) % list.length]?.focus();
}
// After a press with the mouse the keys go back to the map.
const letGo = (e) => { if (e.detail) e.target.closest('button')?.blur(); };

for (const button of document.querySelectorAll('[data-popup]')) {
  const bar = button.closest('#toolbar, #formatbar').id, box = boxOf(button);
  button.setAttribute('aria-haspopup', isMenu(button) ? 'menu' : 'true');
  button.setAttribute('aria-expanded', 'false');
  button.setAttribute('aria-controls', box.id);
  button.onclick = (e) => {
    const open = popups[bar] !== button;
    setPopup(bar, open ? button : null);
    if (!open) return;
    if (!e.detail) stepFocus(box, 1); // opened from the keyboard
    else if (isMenu(button)) box.focus();
  };
  box.addEventListener('click', (e) => {
    letGo(e);
    if (isMenu(button) && e.target.closest('button') && popups[bar] === button) setPopup(bar, null);
  });
  box.addEventListener('keydown', (e) => {
    const inside = document.activeElement !== box, step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (e.key === 'Escape' || (e.key === 'Tab' && isMenu(button))) {
      e.preventDefault(); e.stopPropagation();
      setPopup(bar, null);
      if (inside) button.focus();
    } else if (e.ctrlKey || e.metaKey || e.altKey) {
      if (isMenu(button) && !['Control', 'Meta', 'Alt'].includes(e.key)) setPopup(bar, null);
    } else if (e.target.type === 'range' && step && e.key !== 'ArrowUp' && e.key !== 'ArrowDown') e.stopPropagation(); // moves the slider
    else if (step) { e.preventDefault(); e.stopPropagation(); stepFocus(box, step); }
    else if (['Enter', ' ', 'Tab'].includes(e.key)) e.stopPropagation();
    else if (isMenu(button) && e.key !== 'Shift') setPopup(bar, null); // a key of the map
  });
}
addEventListener('pointerdown', (e) => {
  for (const bar in popups) {
    const button = popups[bar];
    if (button && isMenu(button) && !boxOf(button).contains(e.target) && !button.contains(e.target)) setPopup(bar, null);
  }
}, true);
addEventListener('resize', () => { placePopup('toolbar'); placePopup('formatbar'); });

for (const bar of [$('toolbar'), $('formatbar')]) {
  bar.addEventListener('click', letGo);
  bar.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const button = e.target.closest('button'), opens = button?.dataset.popup;
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault(); e.stopPropagation();
      stepFocus(bar, e.key === 'ArrowRight' ? 1 : -1);
    } else if (e.key === 'Escape') {
      e.preventDefault(); e.stopPropagation();
      if (popups[bar.id]) setPopup(bar.id, null); else e.target.blur();
    } else if (opens && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault(); e.stopPropagation();
      setPopup(bar.id, button); stepFocus(boxOf(button), 1);
    } else if (button && ['Enter', ' ', 'Tab'].includes(e.key)) e.stopPropagation();
  });
}
// F10 goes to the toolbar, and from there to the format bar, if it is there.
function focusBars() {
  const next = $('toolbar').contains(document.activeElement) && !$('formatbar').hidden ? 'formatbar' : 'toolbar';
  controls($(next))[0].focus();
}
if (/Mac/.test(navigator.platform)) {
  for (const k of document.querySelectorAll('.popup kbd')) k.textContent = k.textContent.replace('Ctrl', 'Cmd');
}

// ---------- View helpers ----------
const toWorld = (sx, sy) => ({ x: (sx - view.x) / view.k, y: (sy - view.y) / view.k });
function boundsExpanded(a, b) {
  const epsilon = 0.01;
  return b.cx - b.w / 2 < a.cx - a.w / 2 - epsilon ||
    b.cx + b.w / 2 > a.cx + a.w / 2 + epsilon ||
    b.cy - b.h / 2 < a.cy - a.h / 2 - epsilon ||
    b.cy + b.h / 2 > a.cy + a.h / 2 + epsilon;
}
function autoFitView() {
  if (!S) return;
  const next = fittedView(S.scene.bounds, view, innerWidth, innerHeight);
  if (next) { view = next; applyView(); }
}
function fit() {
  if (!S) return;
  const b = S.scene.bounds, W = innerWidth, H = innerHeight;
  const k = Math.min(2, Math.min((W - 120) / Math.max(b.w, 1), (H - 190) / Math.max(b.h, 1)));
  view = { k, x: W / 2 - b.cx * k, y: H / 2 + 10 - b.cy * k };
  applyView();
}

// After a change of the window size the central idea goes to the middle of the
// window, with the same zoom. With several, it is the one nearest to the middle
// of the window as it was.
let windowSize = { w: innerWidth, h: innerHeight };
function centreCentralIdea() {
  const was = windowSize;
  if (!innerWidth || !innerHeight) return; // minimised
  windowSize = { w: innerWidth, h: innerHeight };
  if (!S || (was.w === innerWidth && was.h === innerHeight)) return;
  const mid = toWorld(was.w / 2, was.h / 2);
  const far = (n) => Math.hypot(n.rect.cx - mid.x, n.rect.cy - mid.y);
  const ideas = S.scene.nodes.filter((n) => n.central);
  if (!ideas.length) return;
  const { rect } = ideas.reduce((a, b) => (far(b) < far(a) ? b : a));
  const { x, y } = view;
  view.x = innerWidth / 2 - rect.cx * view.k;
  view.y = innerHeight / 2 - rect.cy * view.k;
  applyView();
  if (!editing) return;
  // The text being typed stays in sight, and its editor moves with the map.
  if (editing.id !== null) ensureVisible(editing.id);
  const at = editor.dataset, dx = view.x - x, dy = view.y - y;
  if (at.beside) at.beside = +at.beside + dx;
  if (at.below) at.below = +at.below + dy;
  at.sx = +at.sx + dx; at.sy = +at.sy + dy;
  sizeEditor(+at.sx, +at.sy);
  placeMathBar();
}

// ---------- Pointer interaction ----------
const svg = $('canvas');
let drag = null;
let lastDown = { id: -1, t: 0 };

svg.addEventListener('pointerdown', (e) => {
  if (pendingPaste) closePaste(null);
  if (editing) { commitEdit(); }
  keepLabel();
  const plus = e.target.closest('[data-plus]');
  if (plus) { e.stopPropagation(); addChild(Number(plus.getAttribute('data-plus'))); return; }
  const hit = e.target.closest('[data-id]');
  const sign = e.target.closest('[data-sign]')?.getAttribute('data-sign');
  const linkHit = e.target.closest('[data-link]');
  svg.setPointerCapture(e.pointerId);
  if (linkMode) {
    if (hit) finishLink(Number(hit.getAttribute('data-id'))); else setLinkMode(false);
    return;
  }
  const ih = e.target.closest('[data-ih]');
  const b = ih && imageBox();
  if (b) {
    const corner = ih.getAttribute('data-ih').split(',').map(Number);
    drag = { kind: 'resize', b, corner, width: b.rect.w, moved: false, sx: e.clientX, sy: e.clientY };
    return;
  }
  const wh = e.target.closest('[data-wh]');
  const wn = wh && widthNode();
  if (wn) {
    const now = performance.now(), key = 'width' + sel;
    if (lastDown.id === key && now - lastDown.t < 400) {
      lastDown = { id: -1, t: 0 };
      act('set_text_width', { id: sel, width: null });
      return;
    }
    lastDown = { id: key, t: now };
    const r = wn.wrap.rect, dir = Number(wh.getAttribute('data-wh'));
    // The width up to the handle, which can be short of the edge of the text.
    const reach = dir * (widthHandleX(wn, dir) - r.cx) - WIDTH_GAP;
    drag = { kind: 'width', id: sel, wrap: wn.wrap, dir, central: wn.central, from: wn.central ? reach * 2 : reach + r.w / 2,
      base: S, moved: false, sx: e.clientX, sy: e.clientY, x0: toWorld(e.clientX, 0).x };
    return;
  }
  const bd = e.target.closest('[data-bd]');
  if (bd && bentBranch()) {
    const now = performance.now(), key = 'bend' + sel;
    if (lastDown.id === key && now - lastDown.t < 400) {
      lastDown = { id: -1, t: 0 };
      act('unbend_branch', { id: sel });
      return;
    }
    lastDown = { id: key, t: now };
    drag = { kind: 'bend', id: sel, b: bentBranch(), dot: Number(bd.getAttribute('data-bd')), moved: false, sx: e.clientX, sy: e.clientY };
    return;
  }
  const lh = e.target.closest('[data-lh]');
  if (lh && selLink !== null) {
    drag = { kind: 'link', which: lh.getAttribute('data-lh'), id: selLink, moved: false, sx: e.clientX, sy: e.clientY };
    return;
  }
  if (!hit && linkHit) {
    // Pressing on the curve selects it, and dragging from there bends it.
    sel = null; selLink = Number(linkHit.getAttribute('data-link')); render();
    drag = { kind: 'link', which: 'bend', id: selLink, moved: false, sx: e.clientX, sy: e.clientY };
    return;
  }
  selLink = null;
  const fhit = e.target.closest('[data-fid]');
  if (!hit && fhit) {
    // A free picture: select it, and dragging from here moves it.
    const id = Number(fhit.getAttribute('data-fid'));
    sel = null; selFree = id; render();
    drag = { kind: 'free', id, sx: e.clientX, sy: e.clientY, moved: false };
    return;
  }
  selFree = null;
  if (hit) {
    const id = Number(hit.getAttribute('data-id'));
    // Double click is detected by hand: redrawing on pointerdown detaches the
    // clicked element, so the browser's own dblclick event is unreliable.
    const now = performance.now();
    if (lastDown.id === id && now - lastDown.t < 400) {
      lastDown = { id: -1, t: 0 };
      sel = id; drag = null; render();
      // Deferred so the browser's own mousedown focus change cannot blur the editor.
      setTimeout(() => startEdit(id, false), 0);
      return;
    }
    lastDown = sign ? { id: -1, t: 0 } : { id, t: now };
    sel = id; render();
    drag = { kind: 'node', id, sx: e.clientX, sy: e.clientY, moved: false, shift: e.shiftKey, sign };
  } else {
    const branch = e.target.closest('[data-branch]')?.getAttribute('data-branch');
    const now = performance.now(), key = 'branch' + branch;
    if (branch && lastDown.id === key && now - lastDown.t < 400) {
      lastDown = { id: -1, t: 0 };
      drag = null;
      setTimeout(() => openLabel(Number(branch)), 0); // deferred, as for the editor
      return;
    }
    if (branch) lastDown = { id: key, t: now };
    sel = null; render();
    drag = { kind: 'pan', sx: e.clientX, sy: e.clientY, vx: view.x, vy: view.y };
    svg.classList.add('panning');
  }
});

svg.addEventListener('pointermove', (e) => {
  if (!drag) return;
  const dx = e.clientX - drag.sx, dy = e.clientY - drag.sy;
  if (drag.kind === 'link') {
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
    if (drag.moved) previewLinkDrag(drag, toWorld(e.clientX, e.clientY));
    return;
  }
  if (drag.kind === 'bend') {
    if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
    if (!drag.moved) return;
    const p = drag.b.dots[drag.dot];
    drag.to = { x: p.x + dx / view.k, y: p.y + dy / view.k };
    previewBend(drag.b, drag.b.dots.map((q, i) => (i === drag.dot ? drag.to : q)));
    return;
  }
  if (drag.kind === 'width') {
    if (Math.abs(dx) > 2) drag.moved = true;
    if (!drag.moved) return;
    // The edge on the side of the branch stays; a central idea narrows from both.
    const moved = drag.dir * (toWorld(e.clientX, 0).x - drag.x0);
    const w = drag.from + (drag.central ? 2 : 1) * moved;
    drag.width = Math.min(drag.wrap.most, Math.max(drag.wrap.least, w));
    previewWidth(drag);
    return;
  }
  if (drag.kind === 'resize') {
    if (Math.abs(dx) + Math.abs(dy) > 2) drag.moved = true;
    if (!drag.moved) return;
    // Project the pointer on the diagonal through the dragged corner, so the
    // picture keeps its proportions and the dot stays under the pointer.
    const r = drag.b.rect, w = toWorld(e.clientX, e.clientY), half = Math.hypot(r.w, r.h) / 2;
    const t = ((w.x - r.cx) * drag.corner[0] * r.w / 2 + (w.y - r.cy) * drag.corner[1] * r.h / 2) / half;
    drag.width = clampWidth(r.w * t / half);
    previewImageWidth(drag.b, drag.width);
    return;
  }
  if (drag.kind === 'free') {
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
    if (drag.moved) {
      world.querySelectorAll('.ih, .fsel').forEach((n) => n.remove());
      world.querySelector(`[data-fimg="${drag.id}"]`)?.setAttribute('transform', `translate(${dx / view.k} ${dy / view.k})`);
    }
    return;
  }
  if (drag.kind === 'pan') {
    view.x = drag.vx + dx; view.y = drag.vy + dy; applyView();
  } else {
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
    if (drag.moved) {
      const g = world.querySelector(`g[data-id="${drag.id}"]`);
      if (g) g.setAttribute('transform', `translate(${dx / view.k} ${dy / view.k})`);
    }
  }
});

function linkOf(id) { return S.scene.links.find((x) => x.id === id); }

// Live feedback while a link is dragged: nothing is sent to Rust until release,
// so a whole drag is a single undo step.
function previewLinkDrag(d, w) {
  const l = linkOf(d.id);
  if (!l) return;
  world.querySelector('.lh-preview')?.remove();
  world.querySelectorAll('.node-target').forEach((n) => n.classList.remove('node-target'));
  const { start, end } = linkEnds(l);
  const g = world.querySelector('.linkhandles');
  if (d.which === 'bend') {
    const b = bendFor(l, w);
    const dx = l.cb.x - l.ca.x, dy = l.cb.y - l.ca.y, nx = -dy, ny = dx; // bend is a fraction of length
    const c1 = { x: l.ca.x + dx * 0.25 + nx * b, y: l.ca.y + dy * 0.25 + ny * b };
    const c2 = { x: l.ca.x + dx * 0.75 + nx * b, y: l.ca.y + dy * 0.75 + ny * b };
    el('path', { class: 'lh-preview', fill: 'none',
      d: `M${start.x} ${start.y} C${c1.x} ${c1.y} ${c2.x} ${c2.y} ${end.x} ${end.y}` }, world);
    const h = g?.querySelector('[data-lh="bend"]');
    if (h) { h.setAttribute('cx', w.x); h.setAttribute('cy', w.y); }
  } else {
    const fixed = d.which === 'from' ? end : start;
    el('path', { class: 'lh-preview', fill: 'none', d: `M${fixed.x} ${fixed.y} L${w.x} ${w.y}` }, world);
    const h = g?.querySelector(`[data-lh="${d.which}"]`);
    if (h) { h.setAttribute('cx', w.x); h.setAttribute('cy', w.y); }
    const t = nodeAt(w, d.which === 'from' ? l.to : l.from);
    if (t) world.querySelector(`g[data-id="${t.id}"]`)?.classList.add('node-target');
  }
}

async function finishLinkDrag(d, w) {
  world.querySelector('.lh-preview')?.remove();
  const l = linkOf(d.id);
  if (!d.moved || !l) return;
  if (d.which === 'bend') {
    await act('set_link', { id: d.id, bend: bendFor(l, w) });
    return;
  }
  const t = nodeAt(w, d.which === 'from' ? l.to : l.from);
  if (!t) { render(); toast('Drop the end of the link on a node', true); return; }
  const next = d.which === 'from' ? { from: t.id, to: l.to } : { from: l.from, to: t.id };
  if (next.from === l.from && next.to === l.to) { render(); return; }
  const st = await act('set_link', { id: d.id, ...next });
  if (!st) render(); // refused: put the handle back
}

svg.addEventListener('pointerup', async (e) => {
  const d = drag; drag = null;
  svg.classList.remove('panning');
  if (d && d.kind === 'link') { await finishLinkDrag(d, toWorld(e.clientX, e.clientY)); return; }
  if (d && d.kind === 'bend') {
    if (d.moved) lastDown = { id: -1, t: 0 }; // two quick drags are no double click
    if (d.moved && !await act('bend_branch', { id: d.id, dot: d.dot, ...d.to })) render();
    return;
  }
  if (d && d.kind === 'width') {
    if (!d.moved) return;
    lastDown = { id: -1, t: 0 }; // two quick drags are no double click
    if (!await act('set_text_width', { id: d.id, width: d.width })) { S = d.base; render(); }
    return;
  }
  if (d && d.kind === 'resize') {
    if (d.moved && Math.round(d.width) !== Math.round(d.b.rect.w)) {
      await act('set_image_width', { kind: d.b.kind, id: d.b.id, width: d.width });
    } else if (d.moved) render();
    return;
  }
  if (d && d.kind === 'free') {
    if (d.moved) await act('move_free_image', { id: d.id, dx: (e.clientX - d.sx) / view.k, dy: (e.clientY - d.sy) / view.k });
    return;
  }
  if (d && d.sign && !d.moved) {
    if (d.sign === 'Note') openNote(); else openWeb(d.id);
    return;
  }
  if (!d || d.kind !== 'node' || !d.moved) return;
  if (d.id === S.root) { render(); return; }
  const dx = (e.clientX - d.sx) / view.k, dy = (e.clientY - d.sy) / view.k;
  const w = toWorld(e.clientX, e.clientY);
  const target = e.shiftKey
    ? S.scene.nodes.find((n) => n.id !== d.id && Math.abs(w.x - n.rect.cx) < n.rect.w / 2 + 6 &&
        Math.abs(w.y - n.rect.cy) < n.rect.h / 2 + 6)
    : null;
  if (target) await act('reparent', { id: d.id, parent: target.id });
  else await act('move_node', { id: d.id, dx, dy });
});

svg.addEventListener('wheel', (e) => {
  e.preventDefault();
  const f = Math.exp(-e.deltaY * 0.0015);
  const k = Math.min(4, Math.max(0.15, view.k * f));
  const w = toWorld(e.clientX, e.clientY);
  view.k = k; view.x = e.clientX - w.x * k; view.y = e.clientY - w.y * k;
  applyView();
}, { passive: false });

// ---------- Editing ----------
const editor = $('editor');

// The editor holds one <div> per line, with data-list and data-align, plain
// b, i, u, s elements for the marks, and spans for words with a font or a size
// of their own. Rust reads and writes the same thing as lines of parts; nothing
// else that ends up in the editor is ever read.
const MARK_TAGS = { bold: 'b', italic: 'i', underline: 'u', strike: 's' };
const PART_KEYS = [...Object.keys(MARK_TAGS), 'font', 'size'];
// Look of the text that has none of its own, and the zoom sizes are shown at.
let base = { font: 'Open Sans', size: 20, k: 1 };
// Catalogue name of the first family of a CSS list, or null.
function fontNamed(css) {
  const first = css.split(',')[0].trim().replace(/^["']|["']$/g, '').toLowerCase();
  return S.fonts.find((f) => f.name.toLowerCase() === first)?.name || null;
}
// Null for what is not a size in pixels, like the keyword of a size on its way.
const sizeOf = (css) => (/^[\d.]+px$/.test(css) ? tidySize(parseFloat(css) / base.k) : null);

function writeEditor(lines) {
  editor.replaceChildren(...(lines.length ? lines : [{ list: 'None', parts: [] }]).map((l) => {
    const row = document.createElement('div');
    row.dataset.list = l.list;
    row.dataset.align = l.align || 'Center';
    for (const p of l.parts) {
      let node = document.createTextNode(p.text);
      for (const m in MARK_TAGS) {
        if (!p[m]) continue;
        const e = document.createElement(MARK_TAGS[m]);
        e.appendChild(node); node = e;
      }
      if (p.font || p.size) {
        const e = document.createElement('span');
        if (p.font) e.style.fontFamily = `"${p.font}"`;
        if (p.size) e.style.fontSize = p.size * base.k + 'px';
        e.appendChild(node); node = e;
      }
      row.appendChild(node);
    }
    if (!l.parts.length) row.appendChild(document.createElement('br'));
    return row;
  }));
}

function readEditor() {
  const lines = [];
  let cur = null;
  const open = ([list, align]) => { cur = { list, align, parts: [] }; lines.push(cur); };
  const walk = (node, marks, kind) => {
    for (const c of node.childNodes) {
      if (c.nodeType === Node.TEXT_NODE) {
        if (!cur) open(kind);
        c.data.split('\n').forEach((text, i) => {
          if (i) open(kind);
          // Editing can cut a text in pieces that look the same: they are one.
          const last = cur.parts[cur.parts.length - 1];
          if (last && PART_KEYS.every((m) => last[m] === marks[m])) last.text += text;
          else if (text) cur.parts.push({ text, ...marks });
        });
      } else if (c.nodeName === 'BR') {
        // The last break of a line only holds the line open.
        if (!cur) open(kind);
        if (c.nextSibling) open(kind);
      } else if (c.nodeName === 'DIV' || c.nodeName === 'P') {
        const own = [c.dataset.list || 'None', c.dataset.align || 'Center'];
        open(own);
        walk(c, marks, own);
        cur = null;
      } else if (c.nodeType === Node.ELEMENT_NODE) {
        const s = c.style, line = s.textDecorationLine || s.textDecoration || '';
        const weight = s.fontWeight, tag = c.nodeName;
        const font = fontNamed(s.fontFamily) || marks.font || base.font;
        const size = sizeOf(s.fontSize) || marks.size || base.size;
        walk(c, {
          bold: weight ? weight === 'bold' || +weight >= 600 : marks.bold || tag === 'B' || tag === 'STRONG',
          italic: s.fontStyle ? s.fontStyle === 'italic' : marks.italic || tag === 'I' || tag === 'EM',
          underline: marks.underline || tag === 'U' || line.includes('underline'),
          strike: marks.strike || tag === 'S' || tag === 'STRIKE' || tag === 'DEL' || line.includes('line-through'),
          // Null is the look of the node.
          font: font === base.font ? null : font,
          size: size === base.size ? null : size,
        }, kind);
      }
    }
  };
  walk(editor, { bold: false, italic: false, underline: false, strike: false, font: null, size: null }, ['None', 'Center']);
  return lines;
}
const textOf = (lines) => lines.map((l) => l.parts.map((p) => p.text).join('')).join('\n');

// The lines the selection touches.
function pickedRows() {
  const s = getSelection();
  if (!s.rangeCount || !editor.contains(s.anchorNode)) return [];
  const r = s.getRangeAt(0);
  return [...editor.children].filter((d) => r.intersectsNode(d));
}

function toggleMark(command) {
  document.execCommand('styleWithCSS', false, false);
  document.execCommand(command);
  updateMarkButtons();
}
function toggleList(kind) {
  const rows = pickedRows(), off = rows.every((d) => d.dataset.list === kind);
  for (const d of rows) d.dataset.list = off ? 'None' : kind;
  editorChanged();
}
function setAlign(align) {
  for (const d of pickedRows()) d.dataset.align = align;
  editorChanged();
}

// The browser applies a font by name, also to what is about to be typed with no
// selection. For sizes it only has seven steps: the largest stands in for the
// one wanted, which replaces it wherever it lands.
const STAND_IN = 'xxx-large';
let newSize = null; // the size the stand-in is for
let nextSize = null; // { node, offset, size }: size of the text typed at this caret
function applyFont(name) {
  document.execCommand('styleWithCSS', false, true);
  document.execCommand('fontName', false, name);
  editorChanged();
}
function applySize(size) {
  const s = getSelection();
  newSize = size;
  document.execCommand('styleWithCSS', false, true);
  document.execCommand('fontSize', false, 7);
  nextSize = s.isCollapsed ? { node: s.anchorNode, offset: s.anchorOffset, size } : null;
  editorChanged();
}
function settleSizes() {
  for (const e of editor.querySelectorAll('[style*="font-size"]')) {
    if (e.style.fontSize.endsWith(STAND_IN)) e.style.fontSize = newSize * base.k + 'px';
  }
}
// Font and size at the start of the selection, or of what is typed next.
function currentStyle() {
  const s = getSelection();
  if (!s.rangeCount || !editor.contains(s.anchorNode)) return base;
  if (nextSize && (s.anchorNode !== nextSize.node || s.anchorOffset !== nextSize.offset)) nextSize = null;
  const r = s.getRangeAt(0);
  let at = r.startContainer;
  if (!s.isCollapsed) {
    // The first text selected, which can come after where the selection starts.
    const texts = document.createTreeWalker(editor, NodeFilter.SHOW_TEXT);
    for (let t = texts.nextNode(); t; t = texts.nextNode()) {
      if (r.intersectsNode(t) && !(t === r.startContainer && r.startOffset === t.length)) { at = t; break; }
    }
  }
  const look = getComputedStyle(at.nodeType === Node.TEXT_NODE ? at.parentNode : at);
  const font = s.isCollapsed ? document.queryCommandValue('fontName') : look.fontFamily;
  return { font: fontNamed(font) || fontNamed(look.fontFamily) || base.font, size: nextSize?.size || sizeOf(look.fontSize) || base.size };
}

const SIZES = [10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 48, 60, 72];
let menuOpen = null; // 'font', 'size' or null
function toggleMenu(kind) {
  menuOpen = menuOpen === kind ? null : kind;
  const now = currentStyle(), menu = $('m-menu');
  const items = menuOpen === 'font' ? S.fonts.map((f) => f.name)
    : [...new Set([...SIZES, now.size])].sort((a, b) => a - b);
  menu.replaceChildren(...items.map((v) => {
    const b = document.createElement('button');
    b.textContent = v;
    if (menuOpen === 'font') b.style.fontFamily = stackOf(v);
    b.classList.toggle('on', v === now[menuOpen]);
    b.onclick = () => { const apply = menuOpen === 'font' ? applyFont : applySize; closeMenu(); apply(v); };
    return b;
  }));
  menu.hidden = !menuOpen;
  placeMathBar();
}
function closeMenu() { menuOpen = null; $('m-menu').hidden = true; }
$('m-font').onclick = () => toggleMenu('font');
$('m-size').onclick = () => toggleMenu('size');

function updateMarkButtons() {
  if (editor.hidden) return;
  const now = currentStyle();
  $('m-font').textContent = now.font; $('m-font').style.fontFamily = stackOf(now.font);
  $('m-size').textContent = now.size;
  for (const b of document.querySelectorAll('#mathbar [data-mark]')) b.classList.toggle('on', document.queryCommandState(b.dataset.mark));
  const rows = pickedRows();
  for (const b of document.querySelectorAll('#mathbar [data-align]')) {
    b.classList.toggle('on', rows.length > 0 && rows.every((d) => (d.dataset.align || 'Center') === b.dataset.align));
  }
  for (const b of document.querySelectorAll('#mathbar [data-list]')) {
    b.classList.toggle('on', rows.length > 0 && rows.every((d) => d.dataset.list === b.dataset.list));
  }
}
for (const b of document.querySelectorAll('#mathbar [data-mark]')) b.onclick = () => toggleMark(b.dataset.mark);
for (const b of document.querySelectorAll('#mathbar [data-list]')) b.onclick = () => toggleList(b.dataset.list);
for (const b of document.querySelectorAll('#mathbar [data-align]')) b.onclick = () => setAlign(b.dataset.align);
document.addEventListener('selectionchange', () => { if (editing) updateMarkButtons(); });

function focusEditor(selectAll) {
  editor.focus();
  const s = getSelection();
  s.selectAllChildren(editor);
  if (!selectAll) s.collapseToEnd();
}

// `beside` and `below` keep its left or its top still while it grows.
// `wrap` is the largest width chosen for the text, on the screen.
function placeEditor(sx, sy, fontSize, stack, bg, { beside = '', below = '', room = 0, after = 0, wrap = 0 } = {}) {
  editor.dataset.beside = beside; editor.dataset.below = below;
  editor.dataset.after = after;
  const taken = room + after + noteRoom();
  const most = taken ? `max(160px, calc(100vw - ${taken + 40}px))` : 'calc(100vw - 20px)';
  // Padding and border of the editor come on top of the text.
  editor.style.maxWidth = wrap ? `min(${wrap + 24}px, ${most})` : (taken ? most : '');
  editor.style.fontFamily = stack || stackOf('Open Sans');
  editor.style.fontSize = fontSize * view.k + 'px';
  editor.style.background = bg ? bg.color : '';
  editor.style.color = bg ? bg.text_color : '';
  editor.dataset.sx = sx; editor.dataset.sy = sy;
  sizeEditor(sx, sy);
  updatePreview();
}

// Pans the view just enough to bring a node inside the usable window area.
function ensureVisible(id) {
  const n = nodeById(id);
  if (!n) return;
  const r = n.rect, m = { l: 40, r: 40 + noteRoom(), t: 90, b: 120 };
  const x0 = view.x + (r.cx - r.w / 2) * view.k, x1 = view.x + (r.cx + r.w / 2) * view.k;
  const y0 = view.y + (r.cy - r.h / 2) * view.k, y1 = view.y + (r.cy + r.h / 2) * view.k;
  if (x1 > innerWidth - m.r) view.x -= x1 - (innerWidth - m.r);
  if (x0 < m.l) view.x += m.l - x0;
  if (y1 > innerHeight - m.b) view.y -= y1 - (innerHeight - m.b);
  if (y0 < m.t) view.y += m.t - y0;
  applyView();
}

function startEdit(id, fresh, keepValue = false) {
  const n = nodeById(id);
  if (!n) return;
  ensureVisible(id);
  const wasPending = editing && editing.pending;
  editing = { id, fresh };
  sel = id; render();
  const r = n.rect;
  base = { font: n.font, size: tidySize(n.font_size), k: view.k };
  if (!keepValue) writeEditor(meta(id).lines);
  editor.hidden = false;
  // What it starts from, to tell at the end whether anything was changed.
  if (!keepValue) editing.before = JSON.stringify(readEditor());
  // A picture node has its text as a caption under the picture.
  const ey = n.image ? n.text_baseline - n.font_size * 0.35 : r.cy;
  // An icon stays in sight, beside or above the text.
  const icon = n.icon?.rect, at = {};
  if (icon && meta(id).icon.place === 'Above') at.below = view.y + (icon.cy + icon.h / 2) * view.k + 2;
  else if (icon) { at.beside = view.x + (icon.cx + icon.w / 2) * view.k + 2; at.room = icon.w * view.k; }
  if (n.signs.length) {
    const first = n.signs[0].rect, last = n.signs.at(-1).rect;
    at.after = (last.cx - first.cx + first.w) * view.k + 8;
  }
  if (n.wrap?.limit) at.wrap = n.wrap.limit * view.k;
  placeEditor(view.x + n.text_x * view.k, view.y + (at.beside ? icon.cy : ey) * view.k, n.font_size, n.font_stack,
    n.background || n.fill, at);
  if (!keepValue) focusEditor(!wasPending);
  else if (document.activeElement !== editor) focusEditor(false);
  updateMarkButtons();
}

// Opens the editor at once, before Rust has created the node, so no
// keystrokes are lost during the round trip. `create` resolves to the state
// that holds `new_id`.
function startPendingEdit(create) {
  const from = sel !== null && nodeById(sel) ? nodeById(sel).rect : { cx: 0, cy: 0, w: 0 };
  const sx = view.x + (from.cx + (from.w / 2 + 90)) * view.k, sy = view.y + from.cy * view.k;
  base = { font: 'Open Sans', size: S.text_size.size, k: view.k };
  writeEditor([]);
  editor.hidden = false;
  const mine = { id: null, fresh: true, pending: true };
  editing = mine;
  placeEditor(sx, sy, base.size);
  focusEditor(false);
  mine.ready = Promise.resolve().then(create).then((st) => {
    if (!st) { if (editing === mine) { editing = null; editor.hidden = true; $('mathbar').hidden = true; } return null; }
    // If the editor was already closed (fast typist), do not reopen it.
    if (editing === mine) startEdit(st.new_id, true, true);
    return st.new_id;
  });
  return mine.ready;
}

// The editor takes the size of its content; here it is only centred.
function sizeEditor(sx, sy) {
  editor.style.left = '0px';
  const w = editor.offsetWidth, h = editor.offsetHeight;
  const { beside, below } = editor.dataset;
  const edge = innerWidth - 10 - editor.dataset.after - noteRoom(); // signs go after it
  const over = beside ? +beside + w - edge : 0;
  if (over > 0) {
    // At the edge of the window the map moves, not the editor over the icon.
    view.x -= over; applyView();
    editor.dataset.beside = +beside - over; editor.dataset.sx = sx - over;
  }
  editor.style.left = Math.max(10, beside ? +beside - Math.max(0, over) : Math.min(edge - w, sx - w / 2)) + 'px';
  editor.style.top = (below ? +below : sy - h / 2) + 'px';
  // The signs of the node stay in sight, after the editor.
  const signs = editing && nodeById(editing.id)?.signs;
  if (signs?.length) {
    const left = signs[0].rect.cx - signs[0].rect.w / 2;
    const right = toWorld(parseFloat(editor.style.left) + w + 6, 0).x;
    world.querySelector(`g[data-id="${editing.id}"] .signs`)?.setAttribute('transform', `translate(${Math.max(0, right - left)} 0)`);
  }
}
function editorChanged() {
  settleSizes();
  // Deleting everything can take the last line away: there is always one.
  if (!editor.querySelector(':scope > div')) {
    writeEditor(readEditor());
    focusEditor(false);
  }
  sizeEditor(+editor.dataset.sx, +editor.dataset.sy);
  placeMathBar();
  updateMarkButtons();
  updatePreview();
}
editor.addEventListener('input', editorChanged);
// Text comes in without the formatting it had elsewhere.
editor.addEventListener('paste', (e) => {
  e.preventDefault();
  const rows = (e.clipboardData?.getData('text/plain') || '').replace(/\r/g, '').replace(/\n+$/, '').split('\n');
  rows.forEach((row, i) => {
    if (i) document.execCommand('insertParagraph');
    if (row) document.execCommand('insertText', false, row);
  });
});
editor.addEventListener('dragstart', (e) => e.preventDefault());
editor.addEventListener('drop', (e) => e.preventDefault());

// Closes the editor synchronously and returns what it held. Everything that
// needs Rust happens afterwards in finishEdit, so typing can carry on at once.
function closeEditor() {
  const cur = editing, lines = readEditor();
  editing = null; editor.hidden = true; editor.replaceChildren();
  $('mathbar').hidden = true; $('preview').hidden = true;
  closeMenu(); nextSize = null;
  return { cur, lines };
}

async function finishEdit({ cur, lines }) {
  if (!cur) return null;
  const id = cur.ready ? await cur.ready : cur.id;
  if (id == null) return null;
  const text = textOf(lines);
  if (cur.fresh && text.trim() === '') { await act('undo'); sel = null; render(); return null; }
  if (nodeById(id) && JSON.stringify(lines) !== cur.before) {
    await act('set_text', async () => ({ id, lines, formulas: await formulasOf(text) }));
  } else render();
  return id;
}
// The end of the last edit, for what must wait until the text is in the map.
let finishing = Promise.resolve();
function commitEdit() {
  const done = finishEdit(closeEditor());
  finishing = done.catch(() => {});
  return done;
}

function cancelEdit() {
  const done = dropEdit();
  finishing = done.catch(() => {});
  return done;
}
async function dropEdit() {
  const { cur } = closeEditor();
  if (!cur) return;
  const id = cur.ready ? await cur.ready : cur.id;
  if (cur.fresh && id != null) await act('undo'); else render();
}

// In a list Enter makes the next item, and on an empty item it ends the list.
// Returns false where Enter has its usual meaning.
function enterInList() {
  const row = pickedRows()[0];
  if (!row || row.dataset.list === 'None' || !row.dataset.list) return false;
  if (row.textContent) document.execCommand('insertParagraph');
  else { row.dataset.list = 'None'; editorChanged(); }
  return true;
}

const MARK_KEYS = { b: 'bold', i: 'italic', u: 'underline' };
editor.addEventListener('keydown', (e) => {
  e.stopPropagation();
  if (e.isComposing) return; // the key belongs to the input method
  const mark = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && MARK_KEYS[e.key.toLowerCase()];
  if (mark) { e.preventDefault(); toggleMark(mark); }
  else if (fileKey(e)) return;
  else if (isFindKey(e)) { e.preventDefault(); openSearch(); }
  else if (e.key === 'Escape') { e.preventDefault(); if (menuOpen) { closeMenu(); placeMathBar(); } else cancelEdit(); }
  else if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); document.execCommand('insertParagraph'); }
  else if (e.key === 'Enter') {
    e.preventDefault();
    if (enterInList()) return;
    const done = commitEdit();
    startPendingEdit(async () => {
      const id = await done;
      if (id == null) return null;
      return isCentral(id) ? act('add_child', { parent: id, text: '' }) : act('add_sibling', { id, text: '' });
    });
  } else if (e.key === 'Tab') {
    e.preventDefault();
    const done = commitEdit();
    startPendingEdit(async () => {
      const id = await done;
      return id == null ? null : act('add_child', { parent: id, text: '' });
    });
  }
});
editor.addEventListener('blur', () => { if (editing && !editing.pending) commitEdit(); });

function addChild(parent) {
  return startPendingEdit(() => act('add_child', { parent, text: '' }));
}
const isCentral = (id) => !!nodeById(id)?.central;

// Starts another central idea: a new tree on the same map, with its own colour.
// Pending, like a new branch: Esc or an empty name removes it again.
async function addCentralIdea() {
  const st = await act('add_central_idea', { text: 'Central idea' });
  if (!st) return;
  const r = nodeById(st.new_id).rect;
  view.x = innerWidth / 2 - r.cx * view.k;
  view.y = innerHeight / 2 - r.cy * view.k;
  applyView();
  startEdit(st.new_id, true);
}

function addSibling(id) {
  if (isCentral(id)) return addChild(id);
  return startPendingEdit(() => act('add_sibling', { id, text: '' }));
}

// ---------- Files ----------
function download(name, data, type) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([data], { type }));
  a.download = name; a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
const safeName = () => (S.title || 'mindmap').replace(/[^\w ]+/g, '').trim().replace(/\s+/g, '_') || 'mindmap';

// Resolves to false if the user chose no file.
async function saveFile(name, data, filters, mime) {
  if (tauri) {
    const path = await tauri.dialog.save({ defaultPath: name, filters });
    if (!path) return false;
    await tauri.core.invoke('write_file', { path, contents: data });
  } else {
    download(name, data, mime);
  }
  return true;
}
async function pickFile(filters, accept) {
  if (tauri) {
    const path = await tauri.dialog.open({ multiple: false, filters });
    return path ? tauri.core.invoke('read_file', { path }) : null;
  }
  return new Promise((resolve) => {
    const inp = $('file-input');
    inp.accept = accept; inp.value = '';
    inp.onchange = () => (inp.files[0] ? inp.files[0].text().then(resolve) : resolve(null));
    inp.click();
  });
}

// Puts the text being typed in the map and waits for every command under way.
async function settle() {
  if (editing) commitEdit();
  keepLabel(); keepNote();
  let seen;
  do {
    seen = queue;
    await finishing;
    await seen;
  } while (seen !== queue);
}

// Asks something and resolves to the id of the button pressed. The first
// button is the one Enter presses; Esc gives 'cancel'.
let asking = false;
function ask(title, hint, buttons) {
  const box = $('ask');
  $('ask-title').textContent = title;
  $('ask-hint').textContent = hint;
  asking = true;
  return new Promise((resolve) => {
    const done = (what) => { asking = false; resolve(what); };
    $('ask-row').replaceChildren(...buttons.map(([id, label, tip]) => {
      const b = document.createElement('button');
      b.textContent = label; b.title = tip; b.dataset.answer = id;
      // The buttons answer by themselves: the close event waits for the next
      // frame, which a window in the background may not draw.
      b.onclick = () => { done(id); box.onclose = null; box.close(); };
      return b;
    }));
    box.oncancel = () => { box.onclose = null; done('cancel'); }; // Esc
    box.onclose = () => done('cancel'); // closed in any other way
    box.showModal();
    $('ask-row').firstChild.focus();
  });
}
const askUnsaved = () => ask('Save the changes to this map?', 'Without saving, the latest changes are lost.', [
  ['save', 'Save', 'Save, then go on (Enter)'],
  ['discard', "Don't save", 'Lose the changes and go on'],
  ['cancel', 'Cancel', 'Go back to the map (Esc)'],
]);
const askConflict = () => ask(`${S.file.name} was changed by something else`, 'Overwriting loses those other changes.', [
  ['as', 'Save as...', 'Keep both, in another file (Enter)'],
  ['overwrite', 'Overwrite', 'Replace the file with this map'],
  ['cancel', 'Cancel', 'Go back to the map (Esc)'],
]);

const MAP_FILTER = [{ name: 'Mindloom map', extensions: ['mindloom'] }];

// Resolves to true only if the map was really written. With `as` it always
// asks for the file.
let saving = false;
async function doSave(as = false) {
  if (saving) return false;
  saving = true;
  try {
    await settle();
    if (!await (S.has_files ? saveHere(as) : saveDownload())) return false;
    toast('Map saved', true);
    return true;
  } catch (e) {
    toast(String(e.message || e));
    return false;
  } finally {
    saving = false;
  }
}
async function saveHere(as) {
  if (as || !S.file) {
    const path = await tauri.dialog.save({ defaultPath: S.file?.path || safeName() + '.mindloom', filters: MAP_FILTER });
    return !!path && afterFile(await act('save_file', { path }));
  }
  const st = await act('save_file');
  if (!st?.conflict) return afterFile(st);
  const answer = await askConflict();
  if (answer === 'as') return saveHere(true);
  return answer === 'overwrite' && afterFile(await act('save_file', { overwrite: true }));
}
async function saveDownload() {
  const r = await call('save_json');
  await saveFile(safeName() + '.mindloom', r.data, MAP_FILTER, 'application/json');
  return !!await act('mark_saved', { revision: r.revision });
}
function afterFile(st) {
  refreshRecent();
  return !!st;
}

// To be called before the map is replaced. Resolves to true if that may go on:
// nothing to lose, saved, or given up by choice.
let leaving = false;
async function mayLeave() {
  if (leaving) return false; // already asking
  leaving = true;
  try {
    await settle();
    if (!S.modified) return true;
    if (asking) return false; // another question is on screen
    const answer = await askUnsaved();
    return answer === 'discard' || (answer === 'save' && await doSave());
  } finally {
    leaving = false;
  }
}

async function replaceMap(cmd, args) {
  const st = await act(cmd, args);
  if (!st) return false; // unreadable file: the current map stays
  sel = null; selLink = null; selFree = null;
  words.value = ''; search.id = null; // nothing is kept between maps
  if (search.open) closeSearch();
  render(); fit();
  return true;
}
async function doNew() {
  if (await mayLeave() && await replaceMap('new', { title: 'Central idea' })) startEdit(S.root, false);
}
async function doOpen() {
  if (!await mayLeave()) return;
  if (S.has_files) {
    const path = await tauri.dialog.open({ multiple: false, filters: MAP_FILTER });
    if (path) afterFile(await replaceMap('open_file', { path }));
    return;
  }
  const json = await pickFile(MAP_FILTER, '.mindloom,.json');
  if (json !== null) await replaceMap('load_json', { json });
}
async function doImport() {
  if (!await mayLeave()) return;
  const xml = await pickFile([{ name: 'OPML', extensions: ['opml', 'xml'] }], '.opml,.xml');
  if (xml !== null) await replaceMap('import_opml', { xml });
}
const reported = (p) => p.catch((e) => toast(String(e.message || e)));

// The file keys, which work while editing too. Returns true if it was one.
function fileKey(e) {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return false;
  const k = e.key.toLowerCase();
  const run = e.shiftKey ? { s: () => doSave(true) }[k] : { s: () => doSave(), o: doOpen, n: doNew }[k];
  if (!run) return false;
  e.preventDefault();
  if (!e.repeat) reported(run());
  return true;
}

// In a browser, leaving the page loses the map: let it ask.
if (!tauri) addEventListener('beforeunload', (e) => {
  const typed = noteTyped() || labelTyped() || (editing && JSON.stringify(readEditor()) !== editing.before);
  if (S?.modified || typed) { e.preventDefault(); e.returnValue = true; }
});

// Recent files, at the end of the File menu. The list is kept by Rust.
async function refreshRecent() {
  if (!S.has_files) return;
  try {
    const { files } = await call('recent_files');
    const item = (text, run, folder = '', title = '') => {
      const b = Object.assign(document.createElement('button'), { title, textContent: text, onclick: run });
      b.setAttribute('role', 'menuitem');
      if (folder) b.appendChild(document.createElement('small')).textContent = folder;
      return b;
    };
    const head = Object.assign(document.createElement('h3'), { textContent: 'Recent' });
    $('recent').hidden = !files.length;
    $('recent').replaceChildren(head, ...files.map((f) => item(f.name, () => reported(openRecent(f.path)), f.folder, f.path)),
      item('Clear this list', () => reported(call('clear_recent').then(refreshRecent))));
  } catch (e) { /* only a convenience */ }
}
async function openRecent(path) {
  if (await mayLeave()) afterFile(await replaceMap('open_file', { path }));
}

// ---------- Recovery ----------
// Rust writes the copy only if something changed since the last one.
let closing = false, copyFailed = false;
async function updateRecovery() {
  if (closing || !S?.has_files) return;
  try {
    let typed = {};
    if (editing && editing.id != null) {
      const lines = readEditor();
      if (JSON.stringify(lines) !== editing.before) typed = { id: editing.id, lines };
    }
    if (noteTyped()) typed.note = { id: pad.id, text: $('np-text').value };
    if (labelTyped()) typed.label = { id: labelling.id, text: labelBox.value };
    await call('update_recovery', typed);
    copyFailed = false;
  } catch (e) {
    if (!copyFailed) toast(String(e.message || e));
    copyFailed = true; // said once, not every few seconds
  }
}

// Offers what earlier runs left after a crash, one copy at a time.
async function offerRecovery() {
  const { copies } = await call('list_recovery');
  for (const c of copies) {
    const answer = await ask(`Recover "${c.name || 'Untitled'}"?`,
      `Mindloom closed with unsaved changes. This copy is from ${new Date(c.time * 1000).toLocaleString()}.`, [
        ['recover', 'Recover', 'Open the copy (Enter)'],
        ['discard', 'Discard', 'Remove the copy for good'],
        ['cancel', 'Later', 'Keep the copy and ask at the next start (Esc)'],
      ]);
    if (answer === 'discard') await call('discard_recovery', { copy: c.id });
    else {
      if (answer === 'recover') await replaceMap('recover', { copy: c.id });
      return;
    }
  }
}

// ---------- Desktop window ----------
async function startFiles() {
  const win = tauri.window.getCurrentWindow();
  await win.onCloseRequested(async (e) => {
    e.preventDefault();
    if (closing || !await mayLeave()) return;
    closing = true;
    try {
      await call('drop_recovery');
      await win.destroy();
    } catch (x) {
      closing = false;
      toast(String(x.message || x));
    }
  });
  refreshRecent();
  $('b-save-as').hidden = false;
  addEventListener('focus', refreshRecent); // another window may have changed it
  setInterval(updateRecovery, 2000);
  addEventListener('visibilitychange', updateRecovery);
  await offerRecovery();
}
let shownTitle = '';
function showWindowTitle() {
  const mark = S.modified ? '\u25cf ' : '';
  const title = S.has_files ? `${mark}${S.file?.name || 'Untitled'} - Mindloom` : mark + 'Mindloom';
  if (title === shownTitle) return;
  document.title = shownTitle = title;
  if (S.has_files) reported(tauri.window.getCurrentWindow().setTitle(title));
}

async function doExport(format) {
  keepLabel(); keepNote(); await queue;
  const r = await call('export', { format });
  const info = {
    svg: ['svg', 'image/svg+xml', 'SVG image'],
    markdown: ['md', 'text/markdown', 'Markdown'],
    opml: ['opml', 'text/xml', 'OPML'],
  }[format];
  await saveFile(`${safeName()}.${info[0]}`, r.data, [{ name: info[2], extensions: [info[0]] }], info[1]);
}

// ---------- Toolbar and keys ----------
$('b-new').onclick = () => reported(doNew());
$('b-open').onclick = () => reported(doOpen());
$('b-save').onclick = () => doSave();
$('b-save-as').onclick = () => doSave(true);
$('b-import').onclick = () => reported(doImport());
$('b-undo').onclick = () => act('undo');
$('b-redo').onclick = () => act('redo');
$('b-child').onclick = () => addChild(sel ?? S.root);
$('b-sibling').onclick = () => sel !== null && addSibling(sel);
$('b-central').onclick = addCentralIdea;
$('b-delete').onclick = () => sel !== null && act('delete', { id: sel });
$('b-fold').onclick = () => sel !== null && act('toggle_collapse', { id: sel });
$('b-link').onclick = startLink;
$('b-clean').onclick = () => act('clean_up');
$('b-fit').onclick = fit;
$('b-auto-fit').onclick = () => {
  autoFit = !autoFit;
  $('b-auto-fit').setAttribute('aria-pressed', String(autoFit));
  if (autoFit) autoFitView();
};
for (const b of document.querySelectorAll('[data-layout]')) {
  b.onclick = () => S.layout !== b.dataset.layout && act('set_layout', { layout: b.dataset.layout });
}
// The size is read when the command runs, so quick clicks add up.
$('t-smaller').onclick = () => act('set_text_size', () => ({ size: S.text_size.size - 2 }));
$('t-bigger').onclick = () => act('set_text_size', () => ({ size: S.text_size.size + 2 }));
$('t-thick').oninput = (e) => {
  thick ??= {};
  thick.percent = +e.target.value;
  showThickness(thick.percent);
  previewThickness(thick);
};
$('t-thick').onchange = (e) => chooseThickness(+e.target.value);
$('t-thick').ondblclick = () => chooseThickness(100);
$('t-thick').addEventListener('pointerup', () => setTimeout(() => {
  if (thick) { thick = null; act('state'); } // back where it started: nothing to choose
  $('t-thick').blur(); // the keys go back to the map
}));
for (const b of document.querySelectorAll('[data-dark]')) {
  const on = b.dataset.dark === 'true';
  b.onclick = () => S.scene.dark_mode !== on && act('set_dark', { on });
}
for (const b of document.querySelectorAll('[data-shadows]')) b.onclick = () => act('set_shadows', { shadows: b.dataset.shadows });
for (const b of document.querySelectorAll('[data-export]')) {
  b.onclick = () => doExport(b.dataset.export).catch((x) => toast(String(x)));
}

// The themes come from Rust, and so do the colours offered for branches and links.
async function loadThemes() {
  for (const t of await call('themes')) {
    const b = document.createElement('button'), ground = document.createElement('span');
    b.dataset.theme = t.name;
    ground.style.background = t.canvas || '';
    for (const c of t.colors.slice(0, 5)) ground.appendChild(document.createElement('i')).style.background = c;
    b.append(ground, t.name);
    b.onclick = () => act('set_theme', { name: t.name });
    $('themes').appendChild(b);
  }
  drawTheme();
}
let shownColors = '';
function drawTheme() {
  const { name, colors } = S.theme;
  for (const b of $('themes').children) b.classList.toggle('on', b.dataset.theme === name);
  if (shownColors === colors.join()) return;
  shownColors = colors.join();
  $('swatches').replaceChildren();
  $('link-swatches').replaceChildren();
  for (const c of colors) addSwatch('swatches', c, (color) => sel !== null && act('set_color', { id: sel, color }));
  for (const c of ['#8a93a3', ...colors]) addLinkSwatch(c);
}

// Soft grounds, light ones and dark ones.
const GROUNDS = ['#fbf4e6', '#fbeeee', '#eef6ec', '#e8f4f5', '#ebf1fb', '#f2eefa', '#eeeff2', '#1b2740', '#1d2f2a', '#2c2336'];
const setCanvas = (color) => act('set_canvas', { color });
for (const c of GROUNDS) addSwatch('cv-swatches', c, setCanvas);
$('cv-auto').onclick = () => setCanvas(null);
// While the colour is being chosen it is only shown; the choice is one step.
$('cv-color').oninput = (e) => { svg.style.background = e.target.value; };
$('cv-color').onchange = (e) => setCanvas(e.target.value);
for (const b of document.querySelectorAll('[data-pattern]')) b.onclick = () => act('set_canvas', { pattern: b.dataset.pattern });

function onKey(e) {
  if (leaving || asking) return; // the question on screen has the keys
  if (pendingPaste) {
    const k = e.key.toLowerCase();
    if (k === 'n') closePaste('node');
    else if (k === 'f') closePaste('free');
    else if (k === 'escape') closePaste(null);
    else if (k !== 'enter' && k !== 'tab') return; // Enter and Tab act on the focused button
    if (k !== 'tab' && k !== 'enter') e.preventDefault();
    return;
  }
  if (isFindKey(e)) { e.preventDefault(); if (!e.repeat) openSearch(); return; }
  if (editing) return;
  const mod = e.ctrlKey || e.metaKey;
  if (fileKey(e)) return;
  if (mod && e.key.toLowerCase() === 'v') return; // the paste event does it
  if (selecting) {
    e.preventDefault();
    selecting.then(() => onKey(e));
    return;
  }
  if (mod && e.key.toLowerCase() === 'z') { e.preventDefault(); act(e.shiftKey ? 'redo' : 'undo'); }
  else if (mod && e.key.toLowerCase() === 'y') { e.preventDefault(); act('redo'); }
  else if (mod && !e.altKey && !e.shiftKey && sel !== null && 'biu'.includes(e.key.toLowerCase())) {
    e.preventDefault();
    $({ b: 'f-bold', i: 'f-italic', u: 'f-underline' }[e.key.toLowerCase()]).click();
  }
  else if (mod && !e.altKey && !e.shiftKey && sel !== null && 'cxd'.includes(e.key.toLowerCase())) {
    e.preventDefault();
    if (e.repeat) return;
    const k = e.key.toLowerCase();
    if (k === 'c') copyBranch(sel);
    else if (k === 'x') cutBranch(sel);
    else addBranch('duplicate', { id: sel });
  }
  else if (ARROWS[e.key] && !mod && !e.shiftKey && !e.target.closest?.('input, select')) {
    e.preventDefault();
    arrowKey(ARROWS[e.key], e.altKey);
  }
  else if (mod && e.key === '0') { e.preventDefault(); fit(); }
  else if (e.key === 'F10' && !mod && !e.altKey && !e.shiftKey) { e.preventDefault(); focusBars(); }
  else if (e.key === 'Escape') {
    if (linkMode) setLinkMode(false);
    else if (popups.formatbar) setPopup('formatbar', null);
    else if (popups.toolbar) setPopup('toolbar', null);
    else { sel = null; selLink = null; selFree = null; render(); }
  }
  else if (selFree !== null && (e.key === 'Delete' || e.key === 'Backspace')) { e.preventDefault(); act('delete_free_image', { id: selFree }); }
  else if (!mod && !e.altKey && e.key.toLowerCase() === 'i') { e.preventDefault(); $(e.shiftKey ? 'b-img-free' : 'b-img-node').click(); }
  else if (selLink !== null && (e.key === 'Delete' || e.key === 'Backspace')) { e.preventDefault(); act('delete_link', { id: selLink }); }
  else if (!mod && !e.altKey && e.key.toLowerCase() === 'c') { e.preventDefault(); addCentralIdea(); }
  else if (!mod && !e.altKey && e.key.toLowerCase() === 'n') { e.preventDefault(); openNote(); }
  else if (sel === null) return;
  else if (!mod && !e.altKey && e.key.toLowerCase() === 'k') { e.preventDefault(); if (webOpen === null) toggleWeb(); }
  else if (!mod && !e.altKey && e.key.toLowerCase() === 'b') { e.preventDefault(); openLabel(sel); }
  else if (e.key === 'l' || e.key === 'L') { e.preventDefault(); startLink(); }
  else if (e.key === 'Tab') { e.preventDefault(); addChild(sel); }
  else if (e.key === 'Enter') { e.preventDefault(); addSibling(sel); }
  else if (e.key === 'F2') { e.preventDefault(); startEdit(sel, false); }
  else if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); act('delete', { id: sel }); }
  else if (e.key === ' ') { e.preventDefault(); act('toggle_collapse', { id: sel }); }
}
addEventListener('keydown', onKey);
addEventListener('resize', centreCentralIdea);

(async () => {
  await act('state'); fit();
  await loadThemes().catch((e) => toast(String(e.message || e)));
  await loadIcons().catch((e) => toast(String(e.message || e)));
  if (S.has_files) await reported(startFiles());
})();
