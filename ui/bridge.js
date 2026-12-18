// The only file that talks to the Rust side.
const T = window.__TAURI__;
const handlers = {};

async function dev(path, body) {
  const r = await (await fetch('/dev/' + path, body && { method: 'POST', body: JSON.stringify(body) })).json();
  if (body && 'err' in r) throw r.err;
  return body ? r.ok : r;
}

export async function call(cmd, args = {}) {
  if (T) return T.core.invoke('call', { cmd: { cmd, ...args } });
  const r = await dev('call', { cmd, ...args });
  if (cmd !== 'snapshot' && cmd !== 'state') {
    handlers.live?.(await dev('call', { cmd: 'snapshot' }));
    if (/save|delete|set|import|wipe/.test(cmd)) handlers.lists?.();
  }
  return r;
}
export const listen = (event, fn) => T ? T.event.listen(event, e => fn(e.payload)) : (handlers[event] = fn);
export const getStatus = () => T ? T.core.invoke('get_status') : dev('status');
export const getFonts = () => T ? T.core.invoke('fonts') : dev('fonts');
export const toggleFull = () => T?.core.invoke('toggle_full');
export const drag = () => T?.window.getCurrentWindow().startDragging();
export const quit = () => T ? T.core.invoke('quit') : fetch('/dev/quit', { method: 'POST' });
export const pickFile = opts => T ? T.dialog.open(opts) : Promise.resolve(prompt('Path'));
export const saveFile = opts => T ? T.dialog.save(opts) : Promise.resolve(prompt('Path'));
