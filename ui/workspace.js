// The Outputs page: which screens exist, and where every text sits on them.
import { call, getFonts } from './bridge.js';
import { $, h, iconButton, icon, attempt, ask, keys } from './dom.js';
import { Stage, LAYERS } from './stage.js';
import { S } from './main.js';

const SAMPLE = {
  lyrics: ['', '', '', '', 'Őrizz, Uram, szüntelen\nÚtmutatóm te légy', 'Égi fény ragyog reám', '', '2/3', '', ''],
  scripture: ['Mert úgy szerette Isten a világot, hogy egyszülött Fiát adta, hogy aki hisz őbenne, el ne vesszen, hanem örök élete legyen.',
    'For God so loved the world, that he gave his only Son, that whoever believes in him should not perish but have eternal life.', 'János 3:16', 'John 3:16', '', '', '', '',
    'Fiindcă atât de mult a iubit Dumnezeu lumea, că a dat pe singurul Lui Fiu, ca oricine crede în El să nu piară, ci să aibă viaţa veşnică.', 'Ioan 3:16', 'And what was said to Nicodemus still stands: God so loved the world.', 'John 3:16'],
};
const SHOWN = { lyrics: [4, 5, 6, 7], scripture: [0, 1, 2, 3, 8, 9, 10, 11, 6] };
// Where a layer sits in the list: translations added in the settings come right after Primary and Secondary.
const ORDER = [0, 1, 8, 10, 2, 3, 9, 11, 4, 5, 6, 7];
const added = i => i < 8 || Math.floor((i - 8) / 2) < S.lists.settings.more_bibles.length;
const WEIGHTS = [[100, 'Thin'], [200, 'Extra light'], [300, 'Light'], [400, 'Regular'], [500, 'Medium'], [600, 'Semibold'], [700, 'Bold'], [800, 'Extra bold'], [900, 'Black']];

let outs = null, out = 1, layer = 4, sample = 'lyrics', history = [], busy = false, dirty = false, fonts = [], drag = null;
getFonts().then(f => { fonts = f; render(); });

const current = () => outs.find(o => o.id === out) ?? outs[0];
const copy = x => JSON.parse(JSON.stringify(x));

/** New data from Rust. While the user is changing something, the page keeps its own version. */
export function update() {
  followAir();
  if (S.mode !== 'outputs' || busy || dirty || drag || !S.live.outputs) return;
  const next = S.live.outputs.map(o => o.config);
  if (outs && JSON.stringify(next) === JSON.stringify(outs) && $('#workspace').childElementCount && seen === S.status) return;
  seen = S.status;
  outs = copy(next);
  render();
}
let seen = null, sent = null, airKind = null;
/** What this output shows right now: its texts, and whether they are lyrics or Scripture. */
function onAir() {
  const p = S.live.outputs?.find(x => x.id === out)?.program;
  if (!p?.some(Boolean)) return null;
  return { texts: p, kind: p[4] || p[5] ? 'lyrics' : 'scripture' };
}
/** The editor shows what is on air. It switches to the kind of text that comes on air, and redraws when that changes. */
function followAir() {
  if (S.mode !== 'outputs' || !outs || !stage || drag) return;
  const air = onAir();
  if (air && air.kind !== airKind && air.kind !== sample) { sample = air.kind; if (!SHOWN[sample].includes(layer)) layer = SHOWN[sample][0]; airKind = air.kind; render(); return; }
  airKind = air?.kind ?? null;
  draw();
}
/** Tells the real screen of the output being edited to draw the layer boxes, only while this page is open. */
export function editing(on) {
  const id = on && outs ? out : null;
  if (sent !== id) { sent = id; call('editing', { id }).catch(() => {}); }
}
/** The settings decide which layers exist, so the list is drawn again when they change. */
export const refresh = () => { if (outs && S.mode === 'outputs') render(); };

function remember() {
  const now = JSON.stringify(outs);
  if (history.at(-1) !== now) history.push(now);
  if (history.length > 50) history.shift();
}
/** Sends the newest version; changes made while one is under way are sent together afterwards. */
async function send() {
  dirty = true;
  if (busy) return;
  busy = true;
  while (dirty) { dirty = false; await attempt(() => call('set_outputs', { outputs: copy(outs) })); }
  busy = false;
  update(); // Rust may have resized the canvas to the chosen monitor
}
function change(fn, full = false) { remember(); fn(); full ? render() : draw(); send(); }
function undo() { if (history.length) { outs = JSON.parse(history.pop()); render(); send(); } }

// ---------------------------------------------------------------- left: outputs and layers

const TARGET = t => JSON.stringify(t);
function targetSelect(o) {
  const screens = S.status?.screens ?? [];
  const known = screens.map((s, i) => [TARGET(s), `${s.name || 'Monitor'} – ${(S.status.pixels?.[i] ?? [s.w, s.h]).join(' × ')}`]);
  const options = [[TARGET({ kind: 'off' }), 'Off'], [TARGET({ kind: 'window' }), 'Window'], ...known];
  // A monitor that moved or changed its resolution is still the same monitor.
  const moved = screens.find(s => s.name === o.target.name), value = known.some(([v]) => v === TARGET(o.target)) || !moved ? TARGET(o.target) : TARGET(moved);
  if (!options.some(([v]) => v === value)) options.push([value, `${o.target.name || 'Monitor'} (not connected)`]);
  const sel = h('select', { onchange: e => change(() => { o.target = JSON.parse(e.target.value); }, true) }, options.map(([v, t]) => h('option', { value: v }, t)));
  sel.value = value;
  return sel;
}
function add() {
  change(() => {
    const id = Math.max(...outs.map(o => o.id)) + 1, from = current().stage ? outs.find(o => !o.stage) : current();
    outs.push({ ...copy(from), id, name: `Output ${id}`, target: { kind: 'off' } });
    out = id;
  }, true);
}
async function addStage() {
  remember();
  const id = await attempt(() => call('add_stage'));
  if (id) { out = id; render(); }
}
async function remove(o) {
  if (!await ask(`Remove “${o.name}”?`, 'Its window will close and its layout will be deleted.', [[o.stage ? 'Remove Stage Display' : 'Remove output', true, 'danger']])) return;
  change(() => { outs = outs.filter(x => x.id !== o.id); if (out === o.id) out = outs[0].id; }, true);
}
function left(o) {
  const rows = stage => outs.filter(x => !!x.stage === stage).map(x => h('div', { class: 'row' + (x.id === o.id ? ' open' : ''), tabindex: 0, onclick: () => { out = x.id; render(); }, onkeydown: e => { if (e.key === 'Enter' && e.target === e.currentTarget) { out = x.id; render(); } } },
    h('i', { class: 'dot' + (stage ? ' ring' : '') + (x.target.kind === 'off' ? ' off' : '') }), h('span', { class: 'name' }, x.name),
    h('small', { class: 'keep' }, { off: 'Off', window: 'Window', monitor: 'Monitor' }[x.target.kind]),
    (stage || outs.filter(y => !y.stage).length > 1) && iconButton('trash', `Remove ${x.name}`, e => { e.stopPropagation(); remove(x); }, 'bin')));
  return h('div', { class: 'scroll' },
    h('h2', {}, 'Outputs', iconButton('plus', 'Add output', add)),
    rows(false),
    h('h2', {}, 'Stage Displays', iconButton('plus', 'Add Stage Display', addStage)),
    rows(true),
    h('div', { class: 'stack', style: 'padding-top:12px' },
      h('label', {}, 'Name', h('input', { value: o.name, onchange: e => change(() => { o.name = e.target.value.trim() || o.name; }, true) })),
      h('label', {}, 'Screen', targetSelect(o))),
    h('h2', {}, 'Layers'),
    ORDER.filter(added).map(i => [LAYERS[i], i]).map(([name, i]) => h('div', { class: 'row' + (i === layer ? ' open' : ''), tabindex: 0, onclick: () => select(i), onkeydown: e => { if (e.key === 'Enter') select(i); } },
      h('span', { class: 'name', style: o.layers[i].visible ? '' : 'color:var(--dim)' }, name),
      iconButton(o.layers[i].visible ? 'eye' : 'eyeoff', o.layers[i].visible ? 'Hide layer' : 'Show layer', e => { e.stopPropagation(); change(() => { o.layers[i].visible = !o.layers[i].visible; }, true); }))));
}
function select(i) {
  layer = i;
  if (!SHOWN[sample].includes(i)) sample = [4, 5, 7].includes(i) ? 'lyrics' : 'scripture';
  render();
}

// ---------------------------------------------------------------- right: the selected layer

/** A section that stays folded until it is wanted, and keeps that across redraws. */
const unfolded = new Set();
const section = (title, ...kids) => h('details', { open: unfolded.has(title), ontoggle: e => unfolded[e.target.open ? 'add' : 'delete'](title) }, h('summary', {}, title), ...kids);

function right(o) {
  const l = o.layers[layer], screens = (v, list) => list.some(([x]) => x === v) ? list : [...list, [v, `${v} (not installed)`]];
  const num = (label, key, min, max) => h('label', {}, label, h('input', { type: 'number', min, max, value: l[key], 'data-key': key, oninput: e => { if (e.target.value !== '' && e.target.checkValidity()) change(() => { l[key] = Number(e.target.value); }); } }));
  const check = (label, key) => h('label', { class: 'check' }, h('input', { type: 'checkbox', checked: l[key], onchange: e => change(() => { l[key] = e.target.checked; }, true) }), label);
  const pick = (label, key, list) => { const s = h('select', { onchange: e => change(() => { l[key] = typeof l[key] === 'number' ? Number(e.target.value) : e.target.value; }) }, screens(l[key], list).map(([v, t]) => h('option', { value: String(v) }, t))); s.value = String(l[key]); return h('label', {}, label, s); };
  const seg = (key, list) => h('div', { class: 'seg' }, list.map(([v, t]) => h('button', { 'aria-pressed': String(l[key] === v), onclick: () => change(() => { l[key] = v; }, true) }, t)));
  return h('div', { class: 'scroll' },
    h('h2', {}, LAYERS[layer]),
    h('div', { class: 'stack' },
      layer === 7 && [h('p', { style: 'color:var(--dim);font-size:13px' }, 'Shows which time a slide is sung, when the same words repeat in a row.'), check('Show total (2/3)', 'total')],
      layer === 6 && [
        check('Show on this output', 'visible'),
        h('div', { class: 'pair' }, check('Seconds', 'seconds'), check('12-hour', 'h12')),
        l.h12 && check('AM / PM', 'ampm'),
        h('label', { class: 'check' }, h('input', { type: 'checkbox', checked: !!l.plate, onchange: e => change(() => { l.plate = e.target.checked ? '#000000' : ''; }, true) }), 'Background box'),
        l.plate && h('div', { class: 'colour' }, colour(l.plate, v => { l.plate = v; }, 'Box color')),
        l.plate && num('Rounded corners', 'radius', 0, 1000),
      ],
      pick('Font', 'font', fonts.map(f => [f, f])),
      h('div', { class: 'pair' }, num('Size', 'size', 4, 1000), pick('Weight', 'weight', WEIGHTS)),
      seg('h_align', [['left', 'Left'], ['center', 'Center'], ['right', 'Right'], ['justify', 'Justify']]),
      seg('v_align', [['top', 'Top'], ['middle', 'Middle'], ['bottom', 'Bottom']]),
      h('div', { class: 'colour' }, colour(l.color, v => { l.color = v; }, 'Text color')),
      h('div', { class: 'pair' }, check('Capitals', 'caps'), check('Join lines', 'compact'))),
    section('Outline and shadow', h('div', { class: 'stack' },
      h('div', { class: 'pair' }, num('Outline', 'stroke', 0, 100), num('Darkness', 'opacity', 0, 255)),
      check('Soft shadow', 'shadow'),
      l.shadow && num('Blur', 'blur', 0, 100),
      l.shadow && h('div', { class: 'pair' }, num('Shift right', 'dx', -100, 100), num('Shift down', 'dy', -100, 100)))),
    h('h2', {}, 'Position'),
    h('div', { class: 'stack' },
      h('div', { class: 'pair' }, num('Left', 'x', -10000, 10000), num('Top', 'y', -10000, 10000), num('Width', 'w', 10, 10000), num('Height', 'h', 10, 10000)),
      h('div', { class: 'pair' }, h('button', { onclick: () => change(() => { l.x = Math.round((o.w - l.w) / 2); }, true) }, 'Center ↔'), h('button', { onclick: () => change(() => { l.y = Math.round((o.h - l.h) / 2); }, true) }, 'Center ↕'))),
    h('h2', {}, 'Background'),
    h('div', { class: 'stack' }, h('div', { class: 'colour' }, colour(o.bg, v => { o.bg = v; }, 'Background color'))),
    section('Canvas size', h('div', { class: 'stack' }, o.target.kind === 'monitor' ? h('span', {}, `${o.w} × ${o.h}, the monitor's own size`) : h('div', { class: 'pair' }, ['w', 'h'].map((k, i) => h('label', {}, ['Width', 'Height'][i], h('input', { type: 'number', min: 100, max: 10000, value: o[k], onchange: e => { if (e.target.checkValidity()) change(() => { o[k] = Number(e.target.value); }, true); } })))))));
}
function colour(value, set, label) {
  const box = h('input', { type: 'color', value, 'aria-label': label }), hex = h('input', { value, 'aria-label': label + ' (hex code)', maxlength: 7 });
  box.addEventListener('input', () => { hex.value = box.value; change(() => set(box.value)); });
  hex.addEventListener('change', () => { if (/^#[0-9a-f]{6}$/i.test(hex.value)) { box.value = hex.value; change(() => set(hex.value.toLowerCase())); } else hex.value = box.value; });
  return [box, hex];
}

// ---------------------------------------------------------------- middle: the canvas

let stage, boxes, paper, fit;
function middle() {
  const host = h('div'), back = h('button', { onclick: undo, title: keys('Undo (⌘Z)') }, icon('undo'), 'Undo');
  paper = h('div', { class: 'paper' });
  boxes = h('div', { class: 'boxes' });
  fit = h('div', { class: 'fit' });
  stage = new Stage(host);
  new ResizeObserver(place).observe(host);
  return h('div', { class: 'editor' },
    h('header', {}, h('div', { class: 'seg' }, [['lyrics', 'Lyrics'], ['scripture', 'Scripture']].map(([k, t]) => h('button', { 'aria-pressed': String(sample === k), onclick: () => { sample = k; if (!SHOWN[k].includes(layer)) layer = SHOWN[k][0]; render(); } }, t))),
      h('span', { style: 'color:var(--dim)' }, 'Drag to move'), back),
    h('div', { class: 'board' }, paper, host, boxes), fit);
}
function draw() {
  const o = current(), shown = copy(o);
  shown.layers.forEach((l, i) => { l.visible &&= SHOWN[sample].includes(i) && added(i); });
  const air = onAir(), texts = [...SAMPLE[sample]];
  if (air?.kind === sample) SHOWN[sample].forEach(i => { texts[i] = air.texts[i] ?? ''; });
  if (!shown.layers[7].total) texts[7] = '2';
  stage.set(shown, texts, false);
  paper.style.background = o.bg;
  const over = stage.overflowing();
  fit.textContent = over.length ? `${over.join(', ')}: the text does not fit its box` : '';
  place();
}
function place() {
  const o = current(), host = stage.host;
  if (!host.clientWidth) return;
  stage.fit();
  const k = stage.scale, left = (host.clientWidth - o.w * k) / 2, top = (host.clientHeight - o.h * k) / 2;
  const at = (el, x, y, w, h) => Object.assign(el.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  at(paper, left, top, o.w * k, o.h * k);
  at(boxes, left, top, o.w * k, o.h * k);
  SHOWN[sample].forEach((i, n) => {
    const l = o.layers[i];
    let b = boxes.children[n];
    if (!b) { b = h('div', { class: 'box' }, h('span', {}, LAYERS[i]), ['nw', 'ne', 'sw', 'se'].map(c => h('u', { class: c, 'data-c': c }))); b.addEventListener('pointerdown', e => grab(e, i)); boxes.append(b); }
    at(b, l.x * k, l.y * k, l.w * k, l.h * k);
    b.hidden = !l.visible || !added(i);
    b.classList.toggle('on', i === layer);
  });
}
function grab(e, i) {
  if (e.button) return;
  e.preventDefault();
  if (layer !== i) select(i);
  remember();
  const o = current(), l = o.layers[i], k = stage.scale, from = { ...l }, corner = e.target.dataset.c ?? '';
  const lines = { x: [0, o.w / 2, o.w], y: [0, o.h / 2, o.h] };
  /** Moves an edge or the middle onto the canvas edge or centre when it is within 8 screen pixels. */
  const snap = (points, axis) => { for (const p of points) for (const t of lines[axis]) if (Math.abs(p - t) < 8 / k) return t - p; return 0; };
  const move = ev => {
    const dx = (ev.clientX - e.clientX) / k, dy = (ev.clientY - e.clientY) / k;
    if (!corner) {
      l.x = from.x + dx; l.y = from.y + dy;
      if (!ev.altKey) { l.x += snap([l.x, l.x + l.w / 2, l.x + l.w], 'x'); l.y += snap([l.y, l.y + l.h / 2, l.y + l.h], 'y'); }
    } else {
      if (corner.includes('e')) l.w = from.w + dx; else { l.x = from.x + Math.min(dx, from.w - 10); l.w = from.w + from.x - l.x; }
      if (corner.includes('s')) l.h = from.h + dy; else { l.y = from.y + Math.min(dy, from.h - 10); l.h = from.h + from.y - l.y; }
    }
    for (const key of ['x', 'y', 'w', 'h']) {
      l[key] = Math.max(key === 'w' || key === 'h' ? 10 : -10000, Math.round(l[key]));
      const field = $(`#workspace [data-key=${key}]`);
      if (field) field.value = l[key];
    }
    draw();
    send();
  };
  drag = true;
  const stop = () => { drag = null; removeEventListener('pointermove', move); removeEventListener('pointerup', stop); removeEventListener('pointercancel', stop); };
  addEventListener('pointermove', move);
  addEventListener('pointerup', stop);
  addEventListener('pointercancel', stop);
}

export function key(e) {
  const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
  if (!step) return;
  e.preventDefault();
  const l = current().layers[layer], n = e.shiftKey ? 10 : 1;
  change(() => { l.x += step[0] * n; l.y += step[1] * n; });
  for (const k of ['x', 'y']) $(`#workspace [data-key=${k}]`).value = l[k];
}
addEventListener('keydown', e => {
  if (S.mode === 'outputs' && (e.metaKey || e.ctrlKey) && e.key === 'z' && !e.target.closest('input') && !document.querySelector('dialog')) { e.preventDefault(); undo(); }
});

function render() {
  if (!outs || S.mode !== 'outputs' || !S.lists) return;
  const o = current();
  out = o.id;
  const root = $('#workspace'), scroll = [...root.children].map(c => c.scrollTop);
  editing(S.mode === 'outputs');
  // A redraw while typing a number must not take the cursor away.
  const field = document.activeElement, key = root.contains(field) ? field.dataset?.key : null;
  root.replaceChildren(left(o), middle(), right(o));
  if (key) $(`#workspace [data-key=${key}]`)?.focus();
  [...root.children].forEach((c, i) => { c.scrollTop = scroll[i] ?? 0; });
  draw();
}
