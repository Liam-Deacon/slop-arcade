// All samples are synthesised in wasm; this only schedules them.
const SFX_COUNT = 20;
const RATE = 22050;

// Composing takes a noticeable moment, so songs come from a second copy of the
// module on another thread and never cost the game a frame.
const COMPOSER = `let c;onmessage=async(e)=>{const{mod,seed}=e.data;
c??=(await WebAssembly.instantiate(mod)).exports;const n=c.render_song(seed);
const pcm=new Float32Array(c.memory.buffer,c.pcm_ptr(),n).slice();postMessage({seed,pcm},[pcm.buffer]);}`;

export function makeSound(core, mod) {
  const composer = new Worker(URL.createObjectURL(new Blob([COMPOSER], { type: 'text/javascript' })));
  let ac, master, music;
  const sfx = [];
  let playing = null;
  let wanted = null;
  let muted = localStorage.getItem('slop-mute') === '1';

  const buffer = (len) => {
    const b = ac.createBuffer(1, len, RATE);
    b.copyToChannel(new Float32Array(core.memory.buffer, core.pcm_ptr(), len), 0);
    return b;
  };
  const apply = () => master && (master.gain.value = muted ? 0 : 0.55);

  // Browsers only allow audio after a gesture, so this runs on the first one.
  const unlock = () => {
    if (!ac) {
      ac = new AudioContext();
      master = ac.createGain();
      master.connect(ac.destination);
      music = ac.createGain();
      music.gain.value = 0.42;
      music.connect(master);
      for (let i = 0; i < SFX_COUNT; i++) sfx.push(buffer(core.render_sfx(i)));
      apply();
      if (wanted !== null) song(wanted);
    }
    if (ac.state === 'suspended') ac.resume();
  };
  for (const ev of ['pointerdown', 'keydown', 'touchend']) addEventListener(ev, unlock);

  function song(seed) {
    wanted = seed;
    if (ac && playing?.seed !== seed) composer.postMessage({ mod, seed });
  }
  composer.onmessage = ({ data: { seed, pcm } }) => {
    if (seed !== wanted || playing?.seed === seed) return;
    playing?.src.stop(ac.currentTime + 0.05);
    const src = ac.createBufferSource();
    src.buffer = ac.createBuffer(1, pcm.length, RATE);
    src.buffer.copyToChannel(pcm, 0);
    src.loop = true;
    src.connect(music);
    src.start(ac.currentTime + 0.06);
    playing = { seed, src };
  };
  function play(id, rate = 1) {
    if (!ac || muted) return;
    const s = ac.createBufferSource();
    s.buffer = sfx[id];
    s.playbackRate.value = rate * (0.96 + Math.random() * 0.08);
    s.connect(master);
    s.start();
  }
  return {
    song,
    play,
    mask(bits) {
      for (let i = 0; bits; i++, bits >>>= 1) if (bits & 1) play(i);
    },
    get muted() {
      return muted;
    },
    toggle() {
      muted = !muted;
      localStorage.setItem('slop-mute', muted ? '1' : '0');
      apply();
      return muted;
    },
  };
}
