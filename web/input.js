// Keyboard, gamepad and touch, all reduced to one byte per pig.
export const UP = 1, DOWN = 2, LEFT = 4, RIGHT = 8, FIRE = 16;

const ARROWS = { ArrowUp: UP, ArrowDown: DOWN, ArrowLeft: LEFT, ArrowRight: RIGHT, Enter: FIRE, ShiftRight: FIRE, Slash: FIRE, Numpad0: FIRE };
const WASD = { KeyW: UP, KeyS: DOWN, KeyA: LEFT, KeyD: RIGHT, Space: FIRE, KeyF: FIRE, KeyJ: FIRE };

export function makeInput(pad, stick, fire) {
  const keys = new Set();
  const taps = { a: 0, w: 0, t: 0 };
  let touch = 0;
  let active = false;

  addEventListener('keydown', (e) => {
    if (e.target.closest?.('input')) return;
    if (!active) return;
    if (e.code in ARROWS || e.code in WASD) {
      e.preventDefault();
      keys.add(e.code);
      // Remember presses shorter than a frame.
      if (!e.repeat) (e.code in ARROWS) ? (taps.a |= ARROWS[e.code]) : (taps.w |= WASD[e.code]);
    }
  });
  addEventListener('keyup', (e) => keys.delete(e.code));
  addEventListener('blur', () => keys.clear());

  // Floating thumb stick: the pad half of the screen is the whole target.
  const knob = stick.firstElementChild;
  let sid = null;
  const move = (e) => {
    const r = stick.getBoundingClientRect();
    const x = e.clientX - r.left - r.width / 2;
    const y = e.clientY - r.top - r.height / 2;
    const d = Math.hypot(x, y);
    const k = Math.min(1, r.width / 2.6 / (d || 1));
    knob.style.transform = `translate(${x * k}px, ${y * k}px)`;
    touch &= FIRE;
    if (d > 12) {
      if (Math.abs(x) > Math.abs(y) * 0.45) touch |= x > 0 ? RIGHT : LEFT;
      if (Math.abs(y) > Math.abs(x) * 0.45) touch |= y > 0 ? DOWN : UP;
    }
  };
  pad.addEventListener('pointerdown', (e) => {
    if (sid !== null || e.target.closest('#fire')) return;
    sid = e.pointerId;
    pad.setPointerCapture(sid);
    const p = pad.getBoundingClientRect();
    const half = stick.offsetWidth / 2;
    stick.style.left = `${Math.max(half, e.clientX - p.left) - half}px`;
    stick.style.top = `${Math.min(p.height - half, Math.max(half, e.clientY - p.top)) - half}px`;
    move(e);
  });
  pad.addEventListener('pointermove', (e) => e.pointerId === sid && move(e));
  for (const ev of ['pointerup', 'pointercancel']) {
    pad.addEventListener(ev, (e) => {
      if (e.pointerId !== sid) return;
      sid = null;
      touch &= FIRE;
      knob.style.transform = '';
    });
    fire.addEventListener(ev, () => {
      touch &= ~FIRE;
      fire.classList.remove('down');
    });
  }
  fire.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    touch |= FIRE;
    taps.t |= FIRE;
    fire.classList.add('down');
  });
  addEventListener('contextmenu', (e) => e.target.closest?.('#pad') && e.preventDefault());

  const side = (map) => {
    let b = 0;
    for (const k of keys) b |= map[k] ?? 0;
    return b;
  };
  const gamepads = () =>
    [...(navigator.getGamepads?.() ?? [])].filter((g) => g?.connected).map((g) => {
      const [x = 0, y = 0] = g.axes;
      const on = (i) => g.buttons[i]?.pressed;
      return (
        (y < -0.4 || on(12) ? UP : 0) | (y > 0.4 || on(13) ? DOWN : 0) |
        (x < -0.4 || on(14) ? LEFT : 0) | (x > 0.4 || on(15) ? RIGHT : 0) |
        (on(0) || on(1) || on(2) || on(3) || on(5) || on(7) ? FIRE : 0)
      );
    });
  return {
    set active(v) {
      active = v;
      keys.clear();
      touch = 0;
    },
    /** Bytes for `n` local pigs. One player gets every device; two or more split them. */
    read(n) {
      const a = side(ARROWS) | taps.a;
      const w = side(WASD) | taps.w;
      const t = touch | taps.t;
      taps.a = taps.w = taps.t = 0;
      const g = gamepads();
      if (n <= 1) return [a | w | t | g.reduce((x, y) => x | y, 0)];
      // Couch: pads fill from the last pig backwards, keyboard halves take the first two.
      const out = [w | t, a, 0, 0].slice(0, n);
      g.slice(0, n).forEach((b, i) => (out[n - 1 - i] |= b));
      return out;
    },
  };
}
