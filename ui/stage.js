// Draws one output. The projector windows and the operator's monitors use this same code,
// so what the operator sees is what the congregation sees.
export const LAYERS = ['Primary text', 'Secondary text', 'Reference 1', 'Reference 2', 'Lyrics', 'Next lyrics', 'Clock', 'Repeat counter', 'Third text', 'Reference 3', 'Fourth text', 'Reference 4'];
const CLOCK = 6;
const FLEX = { top: 'flex-start', middle: 'center', bottom: 'flex-end' };

export class Stage {
  constructor(host) {
    this.host = host;
    host.classList.add('stage');
    this.canvas = host.appendChild(document.createElement('div'));
    this.canvas.className = 'stage-canvas';
    this.layers = LAYERS.map(() => {
      const box = this.canvas.appendChild(document.createElement('div'));
      box.className = 'stage-layer';
      box.appendChild(document.createElement('div'));
      return box;
    });
    new ResizeObserver(() => { this.fit(); this.shrink(); }).observe(host); // nothing can be measured while the host is hidden
    const timer = setInterval(() => host.isConnected ? this.tick() : clearInterval(timer), 250);
  }

  fit() {
    if (!this.config) return;
    const { w, h } = this.config, r = { w: this.host.clientWidth, h: this.host.clientHeight };
    this.scale = Math.min(r.w / w, r.h / h) || 1;
    this.canvas.style.transform = `translate(${(r.w - w * this.scale) / 2}px, ${(r.h - h * this.scale) / 2}px) scale(${this.scale})`;
  }

  /** `guides`: draw the box of every visible layer, while the output is being laid out. */
  set(config, texts, cleared, fade, guides = false) {
    this.config = config;
    this.canvas.classList.toggle('guides', !!guides);
    this.host.style.background = config.bg;
    Object.assign(this.canvas.style, { width: config.w + 'px', height: config.h + 'px', opacity: cleared ? 0 : 1, transitionDuration: `${fade ?? .2}s` });
    config.layers.forEach((l, i) => {
      const box = this.layers[i], text = box.firstChild;
      box.dataset.name = LAYERS[i];
      const black = `rgba(0,0,0,${l.opacity / 255})`;
      Object.assign(box.style, {
        display: l.visible ? 'flex' : 'none', left: l.x + 'px', top: l.y + 'px', width: l.w + 'px', height: l.h + 'px',
        justifyContent: FLEX[l.v_align], fontFamily: `"${l.font.replace(/["\\]/g, '')}", Arial, sans-serif`, fontSize: l.size + 'px',
        fontWeight: l.weight, color: l.color, textAlign: l.h_align, lineHeight: l.compact ? .93 : 'normal',
        textTransform: l.caps ? 'uppercase' : 'none',
        webkitTextStroke: l.stroke ? `${l.stroke * 2}px ${black}` : '0',
        textShadow: l.shadow ? `${l.dx}px ${l.dy}px ${l.blur}px ${black}` : 'none',
        background: l.plate || 'none', borderRadius: (l.radius || 0) + 'px', fontVariantNumeric: i === CLOCK ? 'tabular-nums' : 'normal',
      });
      if (i !== CLOCK) {
        const t = l.compact ? texts[i].replace(/\s+/g, ' ') : texts[i];
        if (text.textContent !== t) text.textContent = t;
      }
    });
    this.shrink();
    this.tick();
    this.fit();
  }

  tick() {
    const l = this.config?.layers[CLOCK];
    if (!l?.visible) return;
    const d = new Date(), two = n => String(n).padStart(2, '0');
    const hours = l.h12 ? d.getHours() % 12 || 12 : two(d.getHours()), half = l.h12 && l.ampm ? (d.getHours() < 12 ? ' AM' : ' PM') : '';
    const t = `${hours}:${two(d.getMinutes())}${l.seconds ? ':' + two(d.getSeconds()) : ''}${half}`;
    const el = this.layers[CLOCK].firstChild;
    if (el.textContent !== t) el.textContent = t;
  }

  /** Joined text that does not fit its box gets the largest size that does. Other text keeps its size. */
  shrink() {
    this.config?.layers.forEach((l, i) => {
      if (!l.compact || !l.visible || i === CLOCK) return;
      const set = px => { this.layers[i].style.fontSize = px + 'px'; return this.fits(i); };
      if (set(l.size)) return;
      let low = Math.min(8, l.size), high = l.size;
      while (high - low > 1) {
        const mid = (low + high) >> 1;
        if (set(mid)) low = mid; else high = mid;
      }
      set(low);
    });
  }

  fits(i) {
    const box = this.layers[i], text = box.firstChild;
    return !text.textContent || (text.offsetHeight <= box.offsetHeight + 2 && text.scrollWidth <= box.offsetWidth + 2);
  }

  /** Names of the layers whose text does not fit into their box. */
  overflowing() {
    return LAYERS.filter((_, i) => this.layers[i].style.display !== 'none' && !this.fits(i));
  }
}
