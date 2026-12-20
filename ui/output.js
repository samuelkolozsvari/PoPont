import { Stage } from './stage.js';
import { call, listen, toggleFull, drag } from './bridge.js';

const stage = new Stage(document.getElementById('stage'));
let rev = 0;
function show(s) {
  if (s.rev <= rev) return;
  rev = s.rev;
  const out = s.outputs.find(o => o.id === window.OUTPUT);
  if (out) stage.set(out.config, out.program, out.cleared, s.fade, out.editing);
}
await listen('live', show);
show(await call('snapshot'));

if (window.FULL) document.body.style.cursor = 'none';
else addEventListener('mousedown', e => { if (e.button === 0) e.detail === 2 ? toggleFull() : drag(); });
addEventListener('contextmenu', e => e.preventDefault());
