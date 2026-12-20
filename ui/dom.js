// Small helpers for building the page. Text is always set as text, never as HTML.
export const $ = s => document.querySelector(s);

export function h(tag, props = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'style') el.style.cssText = v; // a style attribute would be blocked by the content policy
    else if (k in el && typeof v !== 'string') el[k] = v;
    else if (k === 'value') el.value = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...kids.flat().filter(k => k !== null && k !== undefined && k !== false));
  return el;
}

// Outlines from Lucide (ISC licence).
const ICONS = {
  plus: 'M5 12h14M12 5v14', x: 'M18 6 6 18M6 6l12 12', left: 'm15 18-6-6 6-6', right: 'm9 18 6-6-6-6', check: 'M20 6 9 17l-5-5',
  search: 'M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0ZM21 21l-4.3-4.3',
  eye: 'M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  eyeoff: 'M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12ZM3 3l18 18',
  pencil: 'M21.2 6.8a1 1 0 0 0-4-4L3.8 16.2a2 2 0 0 0-.5.8L2 21.4a.5.5 0 0 0 .6.6L7 20.7a2 2 0 0 0 .8-.5zM15 5l4 4',
  sliders: 'M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4',
  trash: 'M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2',
  undo: 'M9 14 4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11',
  grip: 'M9 5h.01M9 12h.01M9 19h.01M15 5h.01M15 12h.01M15 19h.01',
  alert: 'm21.7 18-8-14a2 2 0 0 0-3.5 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.7-3ZM12 9v4M12 17h.01',
};
export function icon(name) {
  const ns = 'http://www.w3.org/2000/svg', svg = document.createElementNS(ns, 'svg'), p = document.createElementNS(ns, 'path');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  p.setAttribute('d', ICONS[name]);
  svg.append(p);
  return svg;
}
export const iconButton = (name, label, onclick, cls = '') => h('button', { class: 'icon ' + cls, title: label, 'aria-label': label, onclick }, icon(name));

export function toast(text, { error = false, undo } = {}) {
  const el = h('div', { class: 'toast' + (error ? ' error' : ''), role: error ? 'alert' : 'status' }, text,
    undo && h('button', { onclick: () => { undo(); el.remove(); } }, 'Undo'));
  $('#toasts').append(el);
  setTimeout(() => el.remove(), error ? 12000 : 6000);
}

/** Runs something that may fail and shows the reason. */
export async function attempt(fn) {
  try { return await fn(); } catch (e) { toast(String(e?.message ?? e), { error: true }); }
}

export function openDialog(cls, ...kids) {
  const d = h('dialog', { class: cls, onclose: () => d.remove() }, ...kids);
  document.body.append(d);
  d.showModal();
  return d;
}

/** Resolves to the value of the pressed button, or null. The safe choice has the focus. */
export function ask(title, body, buttons) {
  return new Promise(done => {
    let answer = null;
    const d = openDialog('ask', h('h2', {}, title), h('p', {}, body), h('footer', {},
      h('button', { onclick: () => d.close(), autofocus: true }, 'Cancel'),
      buttons.map(([label, value, cls]) => h('button', { class: cls, onclick: () => { answer = value; d.close(); } }, label))));
    d.addEventListener('close', () => done(answer));
  });
}

/** Shortcut hints say ⌘ on a Mac and Ctrl+ elsewhere. */
export const MAC = /Mac/.test(navigator.platform);
export const keys = text => MAC ? text : text.replace(/⌘/g, 'Ctrl+');
