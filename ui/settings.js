import { call } from './bridge.js';
import { h, openDialog, attempt, ask, toast, iconButton, keys } from './dom.js';
import { S, saveSettings, importFile, exportFile, act, loadLists } from './main.js';

const KEYS = (k => k.map(([a, b]) => [keys(a), b]))([
  ['Space / ↓ / →', 'Next slide or verse'], ['↑ / ←', 'Previous'], ['1 – 9', 'Slide by number'],
  ['Esc', 'Clear the outputs, or show again'], ['F5 / Shift F5', 'Next / previous song in the schedule'], ['⌘↩ or ⌘F', 'Search'], ['⌘← / ⌘→', 'Previous / next chapter'], ['⌘T', 'Scripture: search in text'],
  ['⌘1 ⌘2 ⌘3', 'Lyrics, Scripture, Outputs'], ['⌘N', 'New song'], ['⌘E', 'Edit the open song'], ['Delete', 'Remove the selected song from the schedule'],
]);
const PAGES = {
  general: ['General', () => [
    line('Appearance', seg([['Dark', false], ['Light', true]], S.lists.settings.light, light => saveSettings({ light }))),
    line('Clear fade (s)', h('input', { type: 'number', min: 0, max: 10, step: 0.1, value: Math.round(S.lists.settings.clear_fade * 100) / 100, onchange: e => { if (e.target.value !== '' && e.target.checkValidity()) saveSettings({ clear_fade: Number(e.target.value) }); } })),
    h('h3', {}, 'Output layout'),
    h('p', {}, 'Positions, fonts and colors of all outputs. Old .ini presets also open.'),
    h('div', { class: 'actions' }, h('button', { onclick: () => act('load_layout') }, 'Open layout…'), h('button', { onclick: () => act('save_layout') }, 'Save layout…')),
  ]],
  bible: ['Bible', biblePage],
  data: ['Library', dataPage],
  deck: ['Web control', () => [
    h('p', {}, S.status?.api ?? ''),
    line('Port', h('input', { type: 'number', min: 1024, max: 65535, value: S.lists.settings.api_port, onchange: e => { if (e.target.checkValidity()) saveSettings({ api_port: Number(e.target.value) }); } })),
    h('label', { class: 'check' }, h('input', { type: 'checkbox', checked: S.lists.settings.api_lan, onchange: e => saveSettings({ api_lan: e.target.checked }) }), 'Allow control from other computers'),
    h('p', {}, 'No password. Turn this off if guests use your network.'),
    h('h3', {}, 'Companion'),
    h('p', {}, `Add “Generic HTTP Requests” and send GET http://127.0.0.1:${S.lists.settings.api_port} plus an address below. From another computer, use this computer’s IP.`),
    h('p', {}, 'Replace N with a number, TITLE with a song title and REFERENCE with a Bible reference.'),
    S.lists.addresses.map(([group, list]) => [h('h3', {}, group), h('dl', {}, list.flatMap(([a, b]) => [h('dt', {}, a), h('dd', {}, b)]))]),
  ].flat(2)],
  keys: ['Keyboard', () => [h('dl', {}, KEYS.flatMap(([k, t]) => [h('dt', {}, h('kbd', {}, k)), h('dd', {}, t)]))]],
};

const songCount = n => `${n} song${n === 1 ? '' : 's'}`;
const line = (label, control) => h('div', { class: 'line' }, h('span', { style: 'width:120px' }, label), control);
function seg(options, value, pick) {
  const el = h('div', { class: 'seg' }, options.map(([label, v]) => h('button', { 'aria-pressed': String(v === value), onclick: e => {
    [...el.children].forEach(b => b.setAttribute('aria-pressed', String(b === e.currentTarget)));
    pick(v);
  } }, label)));
  return el;
}

function biblePage() {
  if (!S.lists.bibles.length) return [h('p', {}, 'No Bible has been imported yet.'), h('div', { class: 'actions' }, importBible())];
  const names = h('div', { class: 'names' });
  const pick = h('select', { 'aria-label': 'Translation', onchange: () => attempt(show) }, S.lists.bibles.map(b => h('option', { value: b }, b)));
  pick.value = S.lists.searchBible;
  const save = () => attempt(() => call('set_book_names', { id: pick.value, names: [...names.querySelectorAll('input')].map(x => x.value.trim()) }));
  async function show() {
    const id = pick.value, b = await call('book_names', { id });
    names.replaceChildren(...b.standard.map((s, i) => h('label', {}, s, h('input', { value: b.custom[i] ?? '', placeholder: b.names[i] || s,
      onchange: save }))));
  }
  attempt(show);
  const more = () => {
    const box = h('div');
    const save = async next => { await saveSettings({ more_bibles: next }); draw(); };
    function draw() {
      const list = S.lists.settings.more_bibles;
      const rows = list.map((id, n) => {
        const s = h('select', { 'aria-label': ['Third', 'Fourth'][n], onchange: e => save(list.map((b, m) => m === n ? e.target.value : b)) }, S.lists.bibles.map(b => h('option', { value: b }, b)));
        s.value = id;
        return line(['Third', 'Fourth'][n], h('span', { class: 'actions' }, s, n === list.length - 1 && iconButton('x', 'Remove', () => save(list.slice(0, -1)))));
      });
      box.replaceChildren(...rows, list.length < 2 && h('div', { class: 'actions' }, iconButton('plus', 'Add a translation', () => save([...list, S.lists.bibles[0]]))));
    }
    draw();
    return box;
  };
  const role = (label, key, none) => { const s = h('select', { 'aria-label': label, onchange: e => saveSettings({ [key]: e.target.value }) }, [['', none], ...S.lists.bibles.map(b => [b, b])].map(([v, t]) => h('option', { value: v }, t))); s.value = S.lists.settings[key]; return line(label, s); };
  return [h('h3', {}, 'On the outputs'), role('Primary', 'primary_bible', 'First translation'), role('Secondary', 'secondary_bible', 'None'), more(),
    h('p', {}, 'Primary fills Primary text and Reference 1, Secondary fills Secondary text and Reference 2. Press + to add a third and a fourth translation, they get their own layers on the Outputs page. An output can pick its own there.'),
    h('h3', {}, 'Book names'), line('Translation', pick), h('p', {}, 'Book names on the outputs. Empty uses the name in the file.'), names];
}

const importBible = () => h('button', { onclick: () => importFile('bible', { multiple: true, filters: [{ name: 'Bible', extensions: ['xml'] }] }) }, 'Import Bible (.xml)…');
function dataPage() {
  const replace = h('input', { type: 'checkbox', checked: true });
  const ppdb = [{ name: 'PoPont library', extensions: ['ppdb'] }];
  return [
    h('p', {}, 'Backed up before every import.'),
    h('div', { class: 'actions' },
      h('button', { onclick: () => importFile('easyworship', { filters: [{ name: 'EasyWorship 7', extensions: ['db'] }] }, replace.checked) }, 'Import EasyWorship 7 (Songs.db)…'),
      h('button', { onclick: () => importFile('library', { filters: ppdb }, replace.checked) }, 'Import PoPont library (.ppdb)…'), importBible()),
    h('label', { class: 'check' }, replace, 'Replace songs with the same title'),
    h('h3', {}, 'Backup'),
    h('p', {}, 'All songs and Bibles in one file.'),
    h('div', { class: 'actions' }, h('button', { onclick: () => exportFile('library', 'PoPont_Library_Backup.ppdb', ppdb) }, 'Export library…')),
    h('h3', {}, 'Delete all songs'),
    h('p', {}, `${songCount(S.lists.songs.length)}. Bibles, outputs and the schedule are kept.`),
    h('div', { class: 'actions' }, h('button', { class: 'danger', onclick: async () => {
      const n = S.lists.songs.length;
      if (await ask('Delete all songs?', 'Every song will be removed from the library. A backup is made first.', [[`Delete ${songCount(n)}`, true, 'danger']])) { toast(await call('wipe_songs')); await loadLists(); show('data'); }
    } }, 'Delete all songs…')),
  ];
}

let show;
export function openSettings(page) {
  document.querySelector('dialog.settings')?.close();
  const body = h('div', { class: 'page scroll' });
  const nav = h('nav', {}, Object.entries(PAGES).map(([id, [label]]) => h('button', { 'data-page': id, onclick: () => show(id) }, label)), h('button', { class: 'close', onclick: () => d.close() }, 'Done'));
  show = id => {
    nav.querySelectorAll('[data-page]').forEach(b => b.toggleAttribute('aria-current', b.dataset.page === id));
    body.replaceChildren(h('h2', {}, PAGES[id][0]), ...PAGES[id][1]());
    body.scrollTop = 0;
  };
  const d = openDialog('settings', nav, body);
  show(page);
  nav.querySelector('[aria-current]').focus();
}
