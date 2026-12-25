import { call } from './bridge.js';
import { h, openDialog, attempt, ask, toast } from './dom.js';

const PARTS = ['Verse', 'Chorus', 'Bridge', 'Pre-Chorus', 'Ending', 'Instrumental'];

/** Opens the editor. An empty title starts a new song. */
export async function editSong(title) {
  const song = title ? await attempt(() => call('get_song', { title })) : { title: '', order: '', text: '' };
  if (!song) return;
  const name = h('input', { name: 'title', value: song.title, autocomplete: 'off', required: true });
  const order = h('input', { name: 'order', value: song.order, placeholder: 'v1 c1 v2 c1', autocomplete: 'off', spellcheck: 'false' });
  const text = h('textarea', { value: song.text, spellcheck: 'false', 'aria-label': 'Lyrics', placeholder: 'Verse 1\nFirst line\nSecond line\n\nChorus\nFirst line…\n\nAn empty line starts a new slide.' });
  const slides = h('div', { class: 'list cue' });
  const state = () => JSON.stringify([name.value, order.value, text.value]);
  const before = state();

  async function preview() {
    const blocks = await call('split_song', { text: text.value });
    slides.replaceChildren(...blocks.map((b, i) => h('div', { class: 'row' }, h('span', { class: 'num' }, i + 1),
      h('span', { class: 'tag', 'data-t': /^[vcbp]\d/.test(b.tag) && b.tag[0] }, b.label), h('span', { class: 'words' + (b.comment ? ' comment' : '') }, b.text))));
  }
  function insert(part) {
    const { selectionStart: at, value } = text, head = value.slice(0, at);
    const n = part === 'Verse' || part === 'Instrumental' ? (value.match(new RegExp(`^${part}\\b`, 'gim'))?.length ?? 0) + 1 : '';
    text.setRangeText(`${!head || /\n\s*\n$/.test(head) ? '' : head.endsWith('\n') ? '\n' : '\n\n'}${part}${n && ' ' + n}\n`, at, text.selectionEnd, 'end');
    // An empty line after it: the lyrics that follow must not become its comment.
    const end = text.selectionStart, tail = text.value.slice(end);
    if (part === 'Instrumental' && tail.trim()) text.setRangeText('\n'.repeat(Math.max(0, 2 - /^\n*/.exec(tail)[0].length)), end, end, 'start');
    text.focus();
    preview();
  }
  async function save(replace = false) {
    try {
      await call('save_song', { old: song.title, title: name.value, order: order.value, text: text.value, replace });
      d.close();
      toast('Song saved');
    } catch (e) {
      if (e !== 'exists') return toast(String(e), { error: true });
      if (await ask('Replace the existing song?', `“${name.value.trim()}” is already in the library. Its lyrics will be lost.`, [['Replace song', true, 'danger']])) save(true);
    }
  }
  async function close() {
    if (state() === before || await ask('Discard your changes?', 'Your changes to this song have not been saved.', [['Discard changes', true, 'danger']])) d.close();
  }
  async function remove() {
    if (!await ask(`Delete “${song.title}”?`, 'The song will be removed from the library. The library is backed up first.', [['Delete song', true, 'danger']])) return;
    await attempt(() => call('delete_song', { title: song.title }));
    d.close();
    toast('Song deleted');
  }
  const form = h('form', { onsubmit: e => { e.preventDefault(); save(); } },
    h('header', {}, h('label', {}, 'Title', name), h('label', {}, 'Play order (optional)', order)),
    h('div', { class: 'tags' }, 'Insert', PARTS.map(p => h('button', { type: 'button', onclick: () => insert(p) }, p))),
    text, slides,
    h('footer', {}, song.title && h('button', { type: 'button', class: 'danger', onclick: remove }, 'Delete song'),
      h('button', { type: 'button', onclick: close }, 'Cancel'), h('button', { class: 'primary' }, 'Save song')));
  const d = openDialog('song', form);
  d.addEventListener('cancel', e => { e.preventDefault(); close(); });
  d.addEventListener('keydown', e => { if ((e.metaKey || e.ctrlKey) && e.key === 's') { e.preventDefault(); form.requestSubmit(); } });
  text.addEventListener('input', preview);
  preview();
  (song.title ? text : name).focus();
  text.setSelectionRange(0, 0);
}
