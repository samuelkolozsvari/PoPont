import { call, listen, getStatus, quit, pickFile, saveFile } from './bridge.js';
import { $, h, icon, iconButton, toast, attempt, ask, MAC, keys } from './dom.js';
import { Stage } from './stage.js';
import { editSong } from './song.js';
import { openSettings } from './settings.js';
import * as workspace from './workspace.js';

/** Everything the page knows. `live` and `lists` always come complete from Rust. */
export const S = { mode: 'lyrics', live: { rev: 0 }, lists: null, status: null, hits: null, view: null };

// ---------------------------------------------------------------- receiving

function onLive(s) {
  if (s.rev <= S.live.rev) return;
  S.live = s;
  drawSlides();
  drawVerseMarks();
  drawDesk();
  drawSchedule();
  markSongs();
  workspace.update();
}
export async function loadLists() {
  S.lists = await call('state');
  document.documentElement.dataset.theme = S.lists.settings.light ? 'light' : 'dark';
  drawSchedule();
  await searchSongs();
  const sel = $('#search-bible');
  // Only the translations added in the settings, and the one searched now.
  const st = S.lists.settings, used = [st.primary_bible || S.lists.bibles[0], st.secondary_bible, ...st.more_bibles, S.lists.searchBible];
  sel.replaceChildren(...S.lists.bibles.filter(b => used.includes(b)).map(b => h('option', { value: b }, b)));
  sel.value = S.lists.searchBible ?? '';
  sel.hidden = !S.lists.bibles.length;
  if (!S.view) drawVerses();
  drawDesk();
}
function onStatus(s) {
  S.status = s;
  $('#problems').replaceChildren(...s.problems.map(p => h('span', {}, icon('alert'), p)));
  $('#api').textContent = s.api;
  $('#api').classList.toggle('bad', !/port \d+$/.test(s.api));
  drawDesk();
  workspace.update();
}

// ---------------------------------------------------------------- schedule

const items = () => S.lists.schedule.map(s => ({ title: s.title, note: s.note }));
const titles = () => items().map(s => s.title);
const setSchedule = (list, row = null) => attempt(() => call('set_schedule', { titles: list.map(s => s.title), notes: list.map(s => s.note), row }));
/** The open row moves with its song when the list changes. */
function rowAfter(old, next) {
  const r = S.live.row;
  if (r === null || r === undefined) return null;
  const nth = old.slice(0, r).filter(t => t === old[r]).length;
  return next.map((t, i) => [t, i]).filter(([t]) => t === old[r])[nth]?.[1] ?? null;
}
function changeSchedule(next) { return setSchedule(next, rowAfter(titles(), next.map(s => s.title))); }
function addToSchedule(title) { return changeSchedule([...items(), { title, note: '' }]).then(() => toast(`“${title}” added to the schedule`)); }
function removeFromSchedule(i) {
  const old = items(), row = S.live.row;
  const next = old.filter((_, n) => n !== i);
  setSchedule(next, row === i ? null : row > i ? row - 1 : row);
  toast(`“${old[i].title}” removed from the schedule`, { undo: () => setSchedule(old, row) });
}

let editing = null; // the row whose note is being typed; the list stays as it is until then
function drawSchedule() {
  if (!S.lists || editing !== null) return;
  const { schedule } = S.lists, box = $('#schedule-list'), focus = [...box.children].indexOf(document.activeElement);
  box.replaceChildren(...(schedule.length ? schedule.map((s, i) => h('div', {
    class: `row${i === S.live.row ? ' open' : ''}${S.live.onAirSong && s.title === S.live.onAir && (S.live.row === i || S.live.song.title !== s.title) ? ' live' : ''}${s.slides == null ? ' missing' : ''}`,
    tabindex: 0, draggable: true, 'data-i': i, title: s.slides == null ? 'This song is not in the library' : s.title,
    onclick: () => openSong(s.title, i),
    onkeydown: e => {
      if (e.key === 'F2') { e.stopPropagation(); editNote(i); }
      if (e.key === 'Enter') { e.stopPropagation(); openSong(s.title, i); }
      if (e.key === 'Delete' || e.key === 'Backspace') { e.stopPropagation(); removeFromSchedule(i); }
    },
    ondragstart: e => { e.dataTransfer.setData('text/plain', s.title); e.dataTransfer.effectAllowed = 'move'; dragged = { title: s.title, from: i }; },
    ondragend: endDrag,
  }, h('span', { class: 'name' }, s.title, s.note && h('span', { class: 'note' }, s.note)), h('small', {}, s.slides ?? 'missing'),
    h('span', { class: 'tools' }, iconButton('x', 'Remove from schedule', e => { e.stopPropagation(); removeFromSchedule(i); }))))
    : [h('div', { class: 'empty' }, h('b', {}, 'Empty schedule'), 'Drag songs here, or press + on a song.')]));
  if (focus >= 0) box.children[focus]?.focus();
}

/** Double-click a song in the schedule to write a short note under its title. */
function editNote(i) {
  const row = $('#schedule-list').children[i];
  if (!row?.dataset.i || editing !== null) return;
  editing = i;
  let cancelled = false;
  const input = h('input', {
    class: 'note-edit', value: items()[i].note, placeholder: 'Note', maxlength: 200, 'aria-label': 'Note',
    onclick: e => e.stopPropagation(),
    onkeydown: e => {
      e.stopPropagation(); // Backspace and Enter here are not the schedule's
      if (e.key === 'Enter') input.blur();
      if (e.key === 'Escape') { cancelled = true; input.blur(); }
    },
    onblur: () => {
      editing = null;
      const next = items();
      if (cancelled || input.value.trim() === next[i].note) return drawSchedule();
      next[i].note = input.value.trim();
      setSchedule(next, S.live.row);
    },
  });
  row.draggable = false;
  row.querySelector('.note')?.remove();
  row.querySelector('.name').append(input);
  input.focus();
  input.select();
}
$('#schedule-list').addEventListener('dblclick', e => {
  if (!e.target.closest('button, input')) editNote(Number(e.target.closest('.row')?.dataset.i));
});

let dragged = null;
const endDrag = () => { dragged = null; document.querySelectorAll('.before, .after, .drop').forEach(e => e.classList.remove('before', 'after', 'drop')); };
function dropIndex(e) {
  const rows = [...$('#schedule-list').querySelectorAll('.row')];
  const i = rows.findIndex(r => { const b = r.getBoundingClientRect(); return e.clientY < b.top + b.height / 2; });
  return [i < 0 ? rows.length : i, rows];
}
$('#schedule-list').addEventListener('dragover', e => {
  if (!dragged) return;
  e.preventDefault();
  const [i, rows] = dropIndex(e);
  rows.forEach((r, n) => { r.classList.toggle('before', n === i); r.classList.toggle('after', i === rows.length && n === i - 1); });
  e.currentTarget.classList.toggle('drop', !rows.length);
});
$('#schedule-list').addEventListener('drop', e => {
  if (!dragged) return;
  e.preventDefault();
  let [i] = dropIndex(e);
  const { title, from } = dragged, next = items(), row = S.live.row;
  let item = { title, note: '' };
  endDrag();
  let at = row;
  if (from !== undefined) {
    if (i > from) i--;
    [item] = next.splice(from, 1);
    if (row === from) at = i; else if (row !== null) at = row - (from < row) + (i <= row - (from < row));
  } else if (row !== null && i <= row) at = row + 1;
  next.splice(i, 0, item);
  setSchedule(next, at);
});

// ---------------------------------------------------------------- library

let searchRun = 0;
async function searchSongs() {
  const q = $('#song-search').value.trim(), run = ++searchRun;
  const hits = q ? await call('search_songs', { q }) : null;
  if (run !== searchRun) return; // an answer to an older search
  S.hits = hits ? hits.map(x => ({ ...S.lists.songs[x.i], lyrics: x.lyrics })) : S.lists.songs;
  const n = S.lists.songs.length;
  $('#song-list').replaceChildren(...(S.hits.length ? S.hits.map(songRow) : [n
    ? h('div', { class: 'empty' }, h('b', {}, 'No match'), 'Try fewer letters.')
    : h('div', { class: 'empty' }, h('b', {}, 'No songs yet'), 'Import your songs or write a new one.', h('br'),
      h('button', { class: 'primary', onclick: () => openSettings('data') }, 'Import songs'), h('button', { onclick: () => editSong('') }, 'New song'))]));
  markSongs();
}
function songRow(s) {
  return h('div', {
    class: 'row' + (s.lyrics ? ' lyrics' : ''), tabindex: 0, draggable: true, 'data-title': s.title, title: s.lyrics ? 'Found in the lyrics' : s.first,
    onclick: () => openSong(s.title, null),
    onkeydown: e => { if (e.key === 'Enter') { e.stopPropagation(); openSong(s.title, null); } if (e.key === '+') addToSchedule(s.title); },
    ondragstart: e => { e.dataTransfer.setData('text/plain', s.title); e.dataTransfer.effectAllowed = 'copy'; dragged = { title: s.title }; },
    ondragend: endDrag,
  }, h('span', { class: 'name' }, s.title), s.lyrics && h('small', { class: 'keep' }, 'in lyrics'), h('small', {}, s.slides),
    h('span', { class: 'tools' }, iconButton('pencil', 'Edit song', e => { e.stopPropagation(); editSong(s.title); }),
      iconButton('plus', 'Add to schedule', e => { e.stopPropagation(); addToSchedule(s.title); })));
}
function markSongs() {
  for (const r of $('#song-list').children) {
    r.classList.toggle('open', r.dataset.title === S.live.song?.title && S.live.row === null);
    r.classList.toggle('live', S.live.onAirSong === true && r.dataset.title === S.live.onAir);
  }
}
async function openSong(title, row) {
  setMode('lyrics');
  await attempt(() => call('load_song', { title, row }));
}

// ---------------------------------------------------------------- slides

let drawnSong = '';
function drawSlides() {
  const { song } = S.live, list = $('#slide-list'), key = JSON.stringify([song.title, song.slides]);
  if (key !== drawnSong) {
    drawnSong = key;
    $('#song-title').textContent = song.title || 'Slides';
    $('#slide-tools').replaceChildren(...(song.title ? [iconButton('pencil', keys('Edit song (⌘E)'), () => editSong(S.live.song.title))] : []));
    list.replaceChildren(...(song.slides.length ? song.slides.map((s, i) => h('div', { class: 'row', onclick: () => attempt(() => call('pick', { i })) },
      h('span', { class: 'num' }, i + 1), h('span', { class: 'tag', 'data-t': /^[vcbp]\d/.test(s.tag) && s.tag[0] }, s.label), h('span', { class: 'words' + (s.comment ? ' comment' : '') }, s.text)))
      : [h('div', { class: 'empty' }, h('b', {}, 'No song open'), 'Pick a song, then click a slide to show it.')]));
    list.scrollTop = 0;
  }
  mark(list, song.live);
}
/** Keeps the marked row in sight, and one more after it so the operator can read ahead. */
function mark(list, live) {
  const rows = list.children;
  for (let i = 0; i < rows.length; i++) {
    rows[i].classList.toggle('live', i === live);
  }
  const at = live ?? -1;
  if (list.dataset.at !== String(at)) {
    list.dataset.at = at;
    rows[at + 1]?.scrollIntoView({ block: 'nearest' });
    rows[at]?.scrollIntoView({ block: 'nearest' });
  }
}

// ---------------------------------------------------------------- scripture

const same = (a, b) => a && b && a.every((x, i) => x === b[i]);
function drawVerses() {
  const v = S.view, deep = $('#deep').checked;
  $('#chapter-bar').replaceChildren(...(v?.nav ? [
    iconButton('left', keys('Previous chapter (⌘←)'), () => turn(false)), h('b', {}, v.label), iconButton('right', keys('Next chapter (⌘→)'), () => turn(true))]
    : v ? [h('span', {}, v.rows.length === 100 ? 'First 100 verses' : `${v.rows.length} verse${v.rows.length === 1 ? '' : 's'}`)] : []));
  const list = $('#verse-list');
  delete list.dataset.at;
  if (!v?.rows.length) {
    const q = $('#bible-search').value.trim();
    list.replaceChildren(!S.lists?.bibles.length
      ? h('div', { class: 'empty' }, h('b', {}, 'No Bible yet'), 'Import an XML Bible file.', h('br'), h('button', { class: 'primary', onclick: () => openSettings('data') }, 'Import Bible'))
      : h('div', { class: 'empty' }, h('b', {}, q.length < 2 ? 'Type a reference' : deep ? 'No verse found' : v?.nav ? 'Chapter not in this translation' : 'No match'),
        deep ? 'Try another word.' : 'Like John 3:16. Press Enter to show it.'));
    return;
  }
  list.replaceChildren(...v.rows.map((r, i) => h('div', { class: 'row' + (i === v.hit ? ' hit' : ''), onclick: () => pickVerse(i) },
    v.nav ? h('span', { class: 'num' }, r.key[2]) : h('span', { class: 'ref' }, r.ref), h('span', { class: 'words' }, r.text),
    !v.nav && h('span', { class: 'tools' }, h('button', { onclick: e => { e.stopPropagation(); openChapter(r.key); } }, 'Open chapter')))));
  drawVerseMarks();
  if (v.hit !== null) list.children[v.hit].scrollIntoView({ block: 'center' });
}
function drawVerseMarks() {
  if (!S.view) return;
  const find = k => { const i = S.view.rows.findIndex(r => same(r.key, k)); return i < 0 ? null : i; };
  if (S.view.rows.length) mark($('#verse-list'), find(S.live.verse?.live));
}
const pickVerse = i => attempt(() => call('pick_verse', { i }));
async function openChapter([book, chapter, verse]) {
  $('#deep').checked = false;
  $('#bible-search').value = '';
  const v = await call('chapter', { book, chapter });
  v.hit = v.rows.findIndex(r => r.key[2] === verse);
  if (v.hit < 0) v.hit = null;
  S.view = v;
  drawVerses();
}
async function turn(forward) {
  if (!S.view?.nav) return;
  const [book, chapter] = S.view.nav, v = await call('turn_chapter', { book, chapter, forward });
  if (v) { S.view = v; drawVerses(); $('#verse-list').scrollTop = 0; }
}

let bibleRun = 0, suggestion = 0;
async function searchBible() {
  const q = $('#bible-search').value, deep = $('#deep').checked, run = ++bibleRun;
  const wantNames = !deep && q.trim() && !/[\s\p{L}]\d|\s$/u.test(q.trimStart().replace(/^\d\s*\.?\s*/, 'x'));
  const [names, view] = await Promise.all([wantNames ? call('suggest', { q }) : [], call('scripture', { q, deep })]);
  if (run !== bibleRun) return;
  drawSuggestions(names);
  S.view = view;
  drawVerses();
}
function drawSuggestions(names) {
  suggestion = 0;
  $('#suggest').replaceChildren(...names.map((n, i) => h('div', { class: i ? '' : 'on', onmousedown: e => { e.preventDefault(); accept(n); } }, n)));
}
function accept(name) {
  $('#bible-search').value = name + ' ';
  $('#bible-search').focus();
  searchBible();
}
$('#bible-search').addEventListener('input', () => attempt(searchBible));
$('#bible-search').addEventListener('blur', () => drawSuggestions([]));
$('#bible-search').addEventListener('keydown', async e => {
  const opts = [...$('#suggest').children];
  if (e.metaKey || e.ctrlKey) return;
  if (opts.length && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
    e.preventDefault();
    suggestion = (suggestion + (e.key === 'ArrowDown' ? 1 : opts.length - 1)) % opts.length;
    opts.forEach((o, i) => o.classList.toggle('on', i === suggestion));
  } else if (opts.length && (e.key === 'Tab' || e.key === 'Enter')) {
    e.preventDefault();
    accept(opts[suggestion].textContent);
  } else if (e.key === 'Tab') {
    e.preventDefault();
    e.target.blur();
  } else if (e.key === 'Enter') {
    await attempt(searchBible); // Enter may come before the last letter was answered
    if (S.view?.rows.length) { e.target.blur(); if (S.view.hit !== null) pickVerse(S.view.hit); }
  } else if (e.key === 'ArrowDown') { e.preventDefault(); e.target.blur(); }
});
$('#deep').addEventListener('change', () => attempt(searchBible));
$('#search-bible').addEventListener('change', async e => {
  await saveSettings({ search_bible: e.target.value });
  if (S.view?.nav) openChapter([...S.view.nav, 0]); else attempt(searchBible);
});

// ---------------------------------------------------------------- desk

/** Up to three previews to watch, one at first; each shows any output, Stage Displays included, and remembers the choice. */
let shown = Math.min(3, Math.max(1, Number(localStorage.getItem('monitors')) || 1));
const monitors = [0, 1, 2].map(n => {
  const key = `monitor${n}`, m = { id: Number(localStorage.getItem(key)), dot: h('i', { class: 'air', role: 'img' }), label: h('span'), host: h('div') };
  m.pick = h('select', { 'aria-label': `Output shown on screen ${n + 1}`, onchange: e => { m.id = Number(e.target.value); localStorage.setItem(key, m.id); drawDesk(); } });
  m.remove = iconButton('x', 'Remove this preview', () => removePreview(n));
  m.el = h('div', { class: 'monitor' }, h('header', {}, m.dot, m.pick, m.label, m.remove), m.host);
  m.stage = new Stage(m.host);
  $('#monitors').append(m.el);
  return m;
});
const addPreview = iconButton('plus', 'Add a preview', () => setShown(shown + 1));
addPreview.classList.add('add-preview');
$('#monitors').append(addPreview);
/** The previews after the removed one move up, with what they show. */
function removePreview(n) {
  for (let i = n; i < shown - 1; i++) { monitors[i].id = monitors[i + 1].shows; localStorage.setItem(`monitor${i}`, monitors[i].id); }
  monitors[shown - 1].id = 0;
  localStorage.removeItem(`monitor${shown - 1}`);
  setShown(shown - 1);
}
function setShown(n) {
  shown = n;
  localStorage.setItem('monitors', n);
  monitors.forEach((m, i) => { m.el.hidden = i >= shown; m.remove.hidden = !i; });
  addPreview.hidden = shown >= 3;
  $('#monitors').style.setProperty('--n', shown);
  if (S.live.rev) drawDesk();
}
setShown(shown);
const run = cmd => () => attempt(() => call(cmd));
const T = {
  prev: h('button', { title: 'Previous', 'aria-label': 'Previous', onclick: run('prev') }, icon('left')),
  next: h('button', { class: 'primary', onclick: run('next') }, 'Next', icon('right')),
  clear: h('button', { class: 'wide', onclick: () => attempt(() => call('clear', {})) }),
};
$('#transport').append(T.prev, T.next);
$('#topbar').append(T.clear);

const isOpen = o => o.config.target.kind !== 'off' && !o.closed;
const bad = n => S.status?.problems.some(p => p.startsWith(n + ':'));
function drawDesk() {
  const L = S.live;
  if (!L.rev) return;
  const normal = L.outputs.filter(o => !o.config.stage), displays = L.outputs.filter(o => o.config.stage);
  const on = !!L.onAir && !L.cleared;
  // Until one is chosen: the first screen shows the audience, the second the stage, and none repeats another.
  const audience = normal.find(o => o.config.target.kind !== 'off') ?? normal[0];
  const order = [audience, displays[0], ...normal, ...displays].filter(Boolean), up = monitors.slice(0, shown);
  const chosen = up.map(m => L.outputs.find(o => o.id === m.id));
  up.forEach((m, n) => {
    const out = chosen[n] ??= order.find(o => !chosen.includes(o)) ?? audience;
    m.shows = out.id;
    const live = !!L.onAir && !out.cleared;
    m.el.classList.toggle('on', live);
    m.dot.title = live ? 'On air' : L.cleared ? 'Cleared' : L.onAir ? 'Instrumental' : 'Off air';
    m.dot.setAttribute('aria-label', m.dot.title);
    m.pick.replaceChildren(...L.outputs.map(o => h('option', { value: o.id, selected: o.id === out.id }, o.config.name)));
    m.host.style.aspectRatio = `${out.config.w} / ${out.config.h}`;
    m.el.style.setProperty('--ratio', out.config.w / out.config.h);
    m.stage.set(out.config, out.program, out.cleared, L.fade);
    const over = m.stage.overflowing();
    m.label.textContent = out.cleared ? (L.cleared ? 'Cleared' : 'Instrumental') : over.length ? 'Text too long' : '';
    m.label.title = over.length ? `${over.join(', ')}: the text does not fit its box` : '';
    m.label.classList.toggle('warn', !out.cleared && over.length > 0);
  });
  T.clear.textContent = L.cleared ? 'Show again' : 'Clear';
  T.clear.classList.toggle('cleared', L.cleared);
  T.clear.setAttribute('aria-pressed', L.cleared);
  $('#onair').classList.toggle('on', on);
  $('#onair span').textContent = L.onAir ? (L.cleared ? `Cleared · ${L.onAir}` : L.onAir) : 'Off air';
  $('#chips').replaceChildren(...normal.filter(isOpen).map(o => h('span', { class: 'chip' + (bad(o.config.name) ? ' bad' : '') }, o.config.name)));
}
$('#onair').addEventListener('click', async () => {
  const L = S.live;
  if (L.onAirSong) { const i = titles().indexOf(L.onAir); await openSong(L.onAir, L.song.title === L.onAir ? L.row : i < 0 ? null : i); delete $('#slide-list').dataset.at; drawSlides(); }
  else if (L.verse?.live) { setMode('scripture'); openChapter(L.verse.live); }
});

// ---------------------------------------------------------------- modes, settings, files

export function setMode(mode) {
  if (S.mode === 'scripture' && mode === 'lyrics') call('showing_lyrics');
  S.mode = document.body.dataset.mode = mode;
  document.querySelectorAll('#modes button').forEach(b => b.dataset.mode === mode ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'));
  if (mode === 'scripture') $('#bible-search').focus();
  workspace.editing(false);
  if (mode === 'outputs') workspace.update();
}
document.querySelectorAll('#modes button').forEach(b => b.addEventListener('click', () => setMode(b.dataset.mode)));
export const saveSettings = patch => attempt(async () => {
  Object.assign(S.lists.settings, patch);
  await call('set_settings', { settings: S.lists.settings });
  workspace.refresh();
});
const LAYOUT = [{ name: 'PoPont layout', extensions: ['json', 'ini'] }], TEXT = [{ name: 'Schedule', extensions: ['txt'] }];
export async function importFile(kind, opts, replace = true) {
  const picked = await pickFile(opts);
  if (picked) await attempt(async () => toast(await call('import', { kind, paths: [picked].flat(), replace })));
}
export async function exportFile(kind, defaultPath, filters) {
  const path = await saveFile({ defaultPath, filters });
  if (path) await attempt(async () => toast(await call('export', { kind, path })));
}
const ACTIONS = {
  new_song: () => editSong(''), settings: () => openSettings('general'), data: () => openSettings('data'), bible: () => openSettings('bible'), keys: () => openSettings('keys'),
  load_schedule: () => importFile('schedule', { filters: TEXT }), save_schedule: () => exportFile('schedule', 'ServiceSchedule.txt', TEXT),
  load_layout: () => importFile('layout', { filters: LAYOUT }), save_layout: () => exportFile('layout', 'PoPont layout.json', [{ name: 'PoPont layout', extensions: ['json'] }]),
  theme: () => saveSettings({ light: !S.lists.settings.light }),
  lyrics: () => setMode('lyrics'), scripture: () => setMode('scripture'), outputs: () => setMode('outputs'),
  async quit() {
    if (document.querySelector('dialog.ask')) return;
    const n = S.live.outputs.filter(isOpen).length;
    if (await ask('Quit PoPont?', n ? `${n === 1 ? 'The output' : `All ${n} outputs`} will go dark.` : 'No output is open.', [['Quit PoPont', true, 'danger']])) quit();
  },
};
// A menu accelerator and the page's own key handler may both fire: run an action once.
const lately = {};
export const act = name => {
  if (Date.now() - (lately[name] ?? 0) < 300) return;
  lately[name] = Date.now();
  return ACTIONS[name]?.();
};
$('#schedule-tools').append(h('button', { class: 'quiet', onclick: () => act('load_schedule') }, 'Open'), h('button', { class: 'quiet', onclick: () => act('save_schedule') }, 'Save'));
$('#library-tools').append(iconButton('plus', 'New song', () => editSong('')));
$('#gear').append(iconButton('sliders', keys('Settings (⌘,)'), () => act('settings')));
$('#api').addEventListener('click', () => openSettings('deck'));
$('#song-search').addEventListener('input', () => attempt(searchSongs));
$('#song-search').addEventListener('keydown', e => {
  const first = S.hits?.[0];
  if (e.key === 'Enter' && first) openSong(first.title, null);
  if (e.key === 'Tab' || e.key === 'ArrowDown') { e.preventDefault(); $('#song-list .row')?.focus(); }
});

// ---------------------------------------------------------------- resizable panels

/** Drag the edge of the schedule, the song list or the on-air desk; the size is kept. Double-click resets it.
 *  `sized` is the panel whose size changes, when that is not the one with the handle. */
function grip(pane, side, name, min, max, sized = pane) {
  const tall = side === 'top' || side === 'bottom', at = tall ? 'clientY' : 'clientX';
  const main = document.querySelector('main'), key = `${tall ? 'height' : 'width'}-${name}`, prop = `--${tall ? 'h' : 'w'}-${name}`, set = px => main.style.setProperty(prop, `${px}px`);
  const saved = Number(localStorage.getItem(key));
  if (saved) set(saved);
  const g = h('div', { class: `grip ${side}` });
  g.addEventListener('pointerdown', e => {
    e.preventDefault();
    g.setPointerCapture(e.pointerId);
    g.classList.add('drag');
    const from = e[at], was = sized.getBoundingClientRect()[tall ? 'height' : 'width'], limit = max();
    const move = ev => { const px = Math.round(Math.min(limit, Math.max(min, was + (side === 'left' ? from - ev[at] : ev[at] - from)))); set(px); localStorage.setItem(key, px); };
    const end = () => { g.classList.remove('drag'); g.removeEventListener('pointermove', move); g.removeEventListener('pointerup', end); g.removeEventListener('pointercancel', end); };
    g.addEventListener('pointermove', move);
    g.addEventListener('pointerup', end);
    g.addEventListener('pointercancel', end);
  });
  g.addEventListener('dblclick', () => { main.style.removeProperty(prop); localStorage.removeItem(key); });
  pane.append(g);
}
const room = () => document.querySelector('main').clientWidth;
grip($('#schedule'), 'right', 'sched', 180, () => room() / 3);
grip($('#library'), 'right', 'sched', 180, () => room() / 3);
const tallest = () => document.querySelector('main').clientHeight - 140;
grip($('#schedule'), 'bottom', 'sched', 90, tallest);
grip($('#library'), 'top', 'sched', 90, tallest, $('#schedule'));
grip($('#desk'), 'left', 'desk', 292, () => room() * 0.6);

// ---------------------------------------------------------------- keyboard

function toSearch() {
  if (S.mode === 'outputs') setMode('lyrics');
  const i = $(S.mode === 'scripture' ? '#bible-search' : '#song-search');
  i.focus();
  i.select();
}
function toggleDeep() {
  $('#deep').click();
  toSearch();
}
// Caught on the way down: a focused song row would otherwise take the Enter for itself.
addEventListener('keydown', e => {
  if (e.key !== 'Enter' || !(e.metaKey || e.ctrlKey) || document.querySelector('dialog')) return;
  e.preventDefault();
  e.stopPropagation();
  toSearch();
}, true);
addEventListener('keydown', e => {
  if (document.querySelector('dialog')) return;
  const typing = e.target.closest('input:not([type=checkbox]), textarea, select'), cmd = e.metaKey || e.ctrlKey;
  const go = fn => { e.preventDefault(); fn(); };
  if (cmd) {
    // Windows and Linux: the page handles the menu's shortcuts itself, as the menu's accelerators may not reach it.
    const menu = MAC ? null : (e.shiftKey && e.key.toLowerCase() === 's' ? 'save_schedule' : e.shiftKey ? null : { ',': 'settings', n: 'new_song', o: 'load_schedule', i: 'data', q: 'quit', 1: 'lyrics', 2: 'scripture', 3: 'outputs' }[e.key.toLowerCase()]);
    if (menu) return go(() => act(menu));
    if (e.key === 'f') return go(toSearch);
    if (S.mode === 'scripture' && e.key === 't') return go(toggleDeep);
    if (e.key === 'e' && S.live.song.title) return go(() => editSong(S.live.song.title));
    if (S.mode === 'scripture' && e.key === 'ArrowLeft') return go(() => turn(false));
    if (S.mode === 'scripture' && e.key === 'ArrowRight') return go(() => turn(true));
    return;
  }
  if (e.key === 'Escape' && typing) return go(() => e.target.blur());
  if (typing || e.altKey) return;
  if (e.key === 'Escape') return go(() => call('clear', {}));
  if (S.mode === 'outputs') return workspace.key(e);
  const onButton = e.target.closest('button') && (e.key === ' ' || e.key === 'Enter');
  if (onButton) return;
  // A freshly opened chapter has nothing on air yet: the arrows start at its marked or first verse.
  const fresh = S.mode === 'scripture' && S.view?.rows.length && !S.view.rows.some(r => same(r.key, S.live.verse.live));
  switch (e.key) {
    case 'ArrowDown': case 'ArrowRight': return go(() => fresh ? pickVerse(S.view.hit ?? 0) : run('next')());
    case 'PageDown': case ' ': return go(run('next'));
    case 'ArrowUp': case 'ArrowLeft': case 'PageUp': return go(run('prev'));
    case 'F5': return go(run(e.shiftKey ? 'prev_song' : 'next_song'));
    case '?': return go(() => openSettings('keys'));
  }
  if (/^[1-9]$/.test(e.key) && S.mode === 'lyrics') go(() => call('pick', { i: e.key - 1 }));
});
addEventListener('contextmenu', e => { if (!e.target.closest('input, textarea')) e.preventDefault(); });

// ---------------------------------------------------------------- start

await Promise.all([listen('live', onLive), listen('lists', loadLists), listen('status', onStatus), listen('menu', act)]);
setMode('lyrics');
await loadLists();
onLive(await call('snapshot'));
onStatus(await getStatus());
