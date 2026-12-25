import { makeScreen } from './screen.js';
import { makeSound } from './sound.js';
import { makeInput } from './input.js';
import { hostRoom, joinRoom, cleanCode, CODE_LEN } from './net.js';

const $ = (id) => document.getElementById(id);
const CUP = 100, MEGA = 101, LUCKY = 102;
const TEAM = ['--pink', '--green', '--blue', '--orange'];
const BOT_NAMES = ['GPTEASE', 'LARDBOT', 'CLIPPIG', 'SNOUT9K', 'HAMLLM', 'OINKNET', 'BACONAI', 'PORKBOT'];
const FIRST = ['GREASY', 'SOGGY', 'RANCID', 'CRUSTY', 'MUDDY', 'LUMPY', 'GASSY', 'SLOPPY'];
const OINK = 15;
const WAITING = 1, FINISHED = 2, DESYNC = 4;
const DT = 1000 / 60;

// ---------------------------------------------------------------- boot
const bytes = await (await fetch('slop.wasm', { cache: 'no-cache' })).arrayBuffer();
const { instance, module } = await WebAssembly.instantiate(bytes);
const core = instance.exports;
// Peers must run the exact same simulation, so rooms compare a hash of the binary.
let build = 0x811c9dc5;
for (const b of new Uint8Array(bytes)) build = Math.imul(build ^ b, 0x01000193) >>> 0;

const mem = (ptr, len) => new Uint8Array(core.memory.buffer, ptr, len);
const screen = makeScreen($('screen'));
const sound = makeSound(core, module);
const input = makeInput($('pad'), $('stick'), $('fire'));
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;

function blit(canvas, ptr, w, h) {
  const data = new ImageData(new Uint8ClampedArray(core.memory.buffer, ptr, w * h * 4).slice(), w, h);
  canvas.getContext('2d').putImageData(data, 0, 0);
}
/** The cabinet list lives in core/src/sim.rs. The page only asks for it. */
const GAMES = Array.from({ length: core.game_count() }, (_, id) => {
  const n = core.game_name(id);
  const raw = new TextDecoder().decode(mem(core.pkt_ptr(), n)).toLowerCase();
  return raw.replace(/(^|[ -])[a-z]/g, (c) => c.toUpperCase());
});
$('tag').textContent = `${GAMES.length} terrible games. One to four pigs. Nothing to install.`;
function setName(slot, name) {
  const b = new TextEncoder().encode(name).slice(0, 8);
  mem(core.io_ptr(), 8).set(b);
  core.set_name(slot, b.length);
}

// ---------------------------------------------------------------- state
/** role: null | 'sofa' | 'host' | 'guest'. Seat number, slot and peer index are one and the same. */
const S = {
  role: null,
  me: 0,
  seats: [null, null, null, null],
  sofa: 1,
  pick: CUP,
  fill: true,
  wins: [0, 0, 0, 0],
  playing: false,
  matchId: 0,
  links: [null, null, null, null],
  room: null,
  stuck: 0,
};
let bots = [];
const shuffleBots = () => (bots = [...BOT_NAMES].sort(() => Math.random() - 0.5));
shuffleBots();

const view = (v) => {
  document.body.dataset.view = v;
  input.active = v === 'play';
};
const say = (id, text, bad) => {
  $(id).textContent = text;
  $(id).classList.toggle('bad', !!bad);
};
let toastTimer;
function toast(text, ms = 2600) {
  $('toast').textContent = text;
  $('toast').classList.add('on');
  clearTimeout(toastTimer);
  if (ms) toastTimer = setTimeout(() => $('toast').classList.remove('on'), ms);
}

// ---------------------------------------------------------------- menu
const nameBox = $('name');
nameBox.value = localStorage.getItem('slop-name') || FIRST[Math.floor(Math.random() * FIRST.length)];
const myName = () => nameBox.value.toUpperCase().replace(/[^ -~]/g, '').trim().slice(0, 8) || 'PIG';
nameBox.addEventListener('change', () => localStorage.setItem('slop-name', myName()));

const codeBox = $('code');
codeBox.addEventListener('input', () => (codeBox.value = cleanCode(codeBox.value)));
// Pasting a whole invite link should work too.
codeBox.addEventListener('paste', (e) => {
  const t = e.clipboardData.getData('text');
  if (!t.includes('#')) return;
  e.preventDefault();
  codeBox.value = cleanCode(t.split('#').pop());
});
const invited = () => {
  const c = cleanCode(location.hash.slice(1));
  if (c.length !== CODE_LEN || S.role) return;
  codeBox.value = c;
  say('status', `You're invited to room ${c}. Hit Join.`);
};
addEventListener('hashchange', invited);

const WHY = {
  'no-room': 'No room with that code. Check it, or ask the host to re-share.',
  'no-route': "Found the room, but your networks won't connect to each other. Try another Wi-Fi or a phone hotspot.",
  'broker-unreachable': "Can't reach the matchmaking server. Check your connection and try again.",
  'broker-timeout': 'The matchmaking server is not answering. Try again in a minute.',
};
const why = (e) => WHY[e.message] ?? 'That did not work. Try again.';

function busy(on) {
  for (const id of ['host', 'local']) $(id).disabled = on;
  $('joinForm').querySelector('button').disabled = on;
}

$('local').onclick = () => {
  S.role = 'sofa';
  openLobby();
};

$('host').onclick = async () => {
  busy(true);
  say('status', 'Building a room...');
  try {
    S.room = await hostRoom({
      join: () => {},
      leave: (link) => dropGuest(link),
      message: hostHears,
      packet: (link, b) => link.seat && receive(link.seat, b),
    });
    S.role = 'host';
    say('status', '');
    openLobby();
  } catch (e) {
    say('status', why(e), true);
  }
  busy(false);
};

$('joinForm').onsubmit = async (e) => {
  e.preventDefault();
  const code = cleanCode(codeBox.value);
  if (code.length !== CODE_LEN) return say('status', `Codes are ${CODE_LEN} letters.`, true);
  document.activeElement?.blur();
  busy(true);
  say('status', `Knocking on ${code}...`);
  try {
    const link = await joinRoom(code, {
      message: guestHears,
      packet: (_, b) => receive(0, b),
      close: () => !leaving && goHome('The host has left. Room closed.'),
    });
    S.links[0] = link;
    link.send({ t: 'hello', build, name: myName() });
    S.code = code;
  } catch (err) {
    say('status', why(err), true);
  }
  busy(false);
};

let leaving = false;
function goHome(msg, bad = true) {
  const link = S.links[0];
  const room = S.room;
  Object.assign(S, { role: null, me: 0, seats: [null, null, null, null], links: [null, null, null, null], room: null, playing: false, wins: [0, 0, 0, 0] });
  leaving = true;
  room?.close();
  link?.close();
  leaving = false;
  shuffleBots();
  core.stop();
  core.demo_pick(CUP);
  history.replaceState(null, '', location.pathname + location.search);
  $('toast').classList.remove('on');
  view('menu');
  sound.song(1);
  say('status', msg ?? '', bad && msg);
}

// ---------------------------------------------------------------- lobby
const icons = [0, 1, 2, 3].map((s) => {
  const c = Object.assign(document.createElement('canvas'), { width: 16, height: 16 });
  core.render_icon(s);
  blit(c, core.icon_ptr(), 16, 16);
  return c;
});
const seatEls = [0, 1, 2, 3].map((s) => {
  const li = document.createElement('li');
  li.style.setProperty('--team', `var(${TEAM[s]})`);
  li.append(icons[s], document.createElement('b'), document.createElement('small'));
  $('seats').append(li);
  return li;
});

const MODES = {
  [CUP]: ['Slop Cup', 'Six random games'],
  [LUCKY]: ['Pot Luck', 'One random game'],
  [MEGA]: ['Whole Hog', `All ${GAMES.length}, bring snacks`],
};
const tiles = [CUP, LUCKY, MEGA, ...GAMES.keys()].map((mode) => {
  const b = document.createElement('button');
  const special = MODES[mode];
  b.className = special ? 'game cup' : 'game';
  b.setAttribute('role', 'radio');
  const label = document.createElement('span');
  label.textContent = special ? special[0] : GAMES[mode];
  if (special) {
    const s = document.createElement('small');
    s.textContent = special[1];
    b.append(label, s);
  } else {
    b.append(Object.assign(document.createElement('canvas'), { width: 320, height: 180 }), label);
  }
  b.onclick = () => {
    if (S.role === 'guest') return;
    S.pick = mode;
    core.demo_pick(mode);
    sync();
  };
  b.dataset.mode = mode;
  $(special ? 'modes' : 'games').append(b);
  return b;
});
/** Tile pictures are real matches played out by bots, so draw them one at a time between frames. */
(function snap(mode) {
  if (mode === GAMES.length) return;
  core.thumb(mode);
  blit($('games').children[mode].firstChild, core.screen_ptr(), 320, 180);
  setTimeout(snap, 0, mode + 1);
})(0);

for (const n of [1, 2, 3, 4]) {
  const b = document.createElement('button');
  b.textContent = n;
  b.setAttribute('role', 'radio');
  b.onclick = () => ((S.sofa = n), sync());
  $('sofa').append(b);
}
const SOFA_HINT = [
  'Arrows or WASD, plus space or enter.',
  'First pig: WASD and space. Second: arrows and enter.',
  'WASD and space, arrows and enter, and one gamepad.',
  'WASD and space, arrows and enter, and two gamepads.',
];

function seatPlan() {
  const names = [];
  let human = 0;
  for (let s = 0; s < 4; s++) {
    if (S.role === 'sofa' ? s < S.sofa : S.seats[s]) {
      human |= 1 << s;
      names[s] = S.role === 'sofa' ? (s ? `PIG ${s + 1}` : myName()) : S.seats[s].name;
    }
  }
  let active = human;
  for (let s = 0; s < 4; s++) {
    const enough = active & (active - 1); // at least two pigs
    if (!(active >> s & 1) && (S.fill || !enough)) {
      active |= 1 << s;
      names[s] = bots[s];
    }
  }
  return { active, bots: active & ~human, names: names.length ? [0, 1, 2, 3].map((s) => names[s] ?? '') : [] };
}

/** Host: work out the lobby, show it, and tell everyone. */
function sync() {
  const plan = seatPlan();
  const state = { t: 'lobby', ...plan, pick: S.pick, wins: S.wins, playing: S.playing, rtt: S.links.map((l) => l?.rtt ?? 0) };
  drawLobby(state);
  if (S.role === 'host') tellAll(state);
}

let shownPick;
function drawLobby(L) {
  document.body.classList.toggle('sofa', S.role === 'sofa');
  document.body.classList.toggle('guest', S.role === 'guest');
  seatEls.forEach((li, s) => {
    const on = L.active >> s & 1;
    const bot = L.bots >> s & 1;
    li.classList.toggle('open', !on);
    li.children[1].textContent = on ? L.names[s] : S.role === 'sofa' ? 'Empty' : 'Waiting...';
    const bits = [];
    if (L.wins[s]) bits.push(`${L.wins[s]} won`);
    if (bot) bits.push('bot');
    else if (on && S.role !== 'sofa') bits.push(s === S.me ? 'you' : s === 0 ? 'host' : L.rtt[s] ? `${L.rtt[s]} ms` : '');
    li.children[2].textContent = bits.filter(Boolean).join(', ');
  });
  for (const t of tiles) t.setAttribute('aria-checked', Number(t.dataset.mode) === L.pick);
  if (L.pick !== shownPick) {
    // Keep the host's choice in view on everyone else's screen.
    shownPick = L.pick;
    if (S.role === 'guest') $('games').children[L.pick]?.scrollIntoView({ block: 'nearest' });
  }
  [...$('sofa').children].forEach((b, i) => b.setAttribute('aria-checked', i + 1 === S.sofa));
  $('sofaHint').textContent = SOFA_HINT[S.sofa - 1];
  $('pickTitle').textContent = S.role === 'guest' ? 'The host picks the cabinet' : `Pick one of ${GAMES.length} cabinets`;
  if (S.role === 'guest') say('lobbyStatus', L.playing ? "Match in progress. You're in the next one." : 'Waiting for the host to start...');
}

function openLobby() {
  if (S.role === 'host') {
    S.code = S.room.code;
    S.seats[0] = { name: myName() };
    history.replaceState(null, '', `#${S.code}`);
  }
  $('roomCode').textContent = S.code ?? '';
  say('lobbyStatus', '');
  core.demo_pick(S.pick);
  view('lobby');
  if (S.role !== 'guest') sync();
}

if (matchMedia('(pointer: coarse)').matches && navigator.share) $('share').textContent = 'Send invite';
$('fill').onchange = (e) => ((S.fill = e.target.checked), sync());
$('share').onclick = async () => {
  const url = `${location.origin}${location.pathname}#${S.code}`;
  if (matchMedia('(pointer: coarse)').matches && navigator.share) {
    return navigator.share({ title: 'SLOP ARCADE', text: `Join my room: ${S.code}`, url }).catch(() => {});
  }
  try {
    await navigator.clipboard.writeText(url);
    toast('Invite link copied');
  } catch {
    toast(url, 8000);
  }
};
$('oink').onclick = () => {
  if (S.role === 'host') oink(0), tellAll({ t: 'oink', seat: 0 });
  else S.links[0]?.send({ t: 'oink' });
};
function oink(seat) {
  const li = seatEls[seat & 3];
  li.classList.remove('oinking');
  void li.offsetWidth;
  li.classList.add('oinking');
  sound.play(OINK, [1, 0.8, 1.25, 0.65][seat & 3]);
}

// ---------------------------------------------------------------- host side
const guests = () => S.links.filter(Boolean);
const tellAll = (m) => guests().forEach((l) => l.send(m));

function hostHears(link, m) {
  if (m.t === 'hello') {
    if (link.seat) return;
    if (m.build !== build) return link.send({ t: 'no', why: 'version' });
    const seat = [1, 2, 3].find((s) => !S.seats[s]);
    if (!seat) return link.send({ t: 'no', why: 'full' });
    link.seat = seat;
    S.links[seat] = link;
    S.seats[seat] = { name: String(m.name).slice(0, 8) || 'PIG' };
    S.wins[seat] = 0;
    link.send({ t: 'hi', seat });
    oink(seat);
    toast(`${S.seats[seat].name} is in the pen`);
    sync();
  } else if (m.t === 'oink' && link.seat) {
    oink(link.seat);
    tellAll({ t: 'oink', seat: link.seat });
  }
}

function dropGuest(link) {
  const s = link.seat;
  if (!s || S.links[s] !== link) return;
  toast(`${S.seats[s].name} left${S.playing ? '. A bot has the wheel.' : ''}`);
  S.links[s] = S.seats[s] = null;
  S.wins[s] = 0;
  if (S.playing) core.adopt(s);
  if (S.role === 'host') sync();
}

$('start').onclick = () => {
  if (S.playing || S.role === 'guest') return;
  const plan = seatPlan();
  const m = {
    t: 'start',
    seed: crypto.getRandomValues(new Uint32Array(1))[0],
    id: (S.matchId = (S.matchId + 1) & 255),
    mode: S.pick,
    ...plan,
  };
  tellAll(m);
  beginMatch(m);
};

// ---------------------------------------------------------------- guest side
function guestHears(link, m) {
  if (m.t === 'no') {
    goHome(m.why === 'full' ? 'That room is full. Four pigs max.' : 'You and the host are on different versions. Both refresh, then try again.');
  } else if (m.t === 'hi') {
    S.role = 'guest';
    S.me = m.seat & 3;
    say('status', '');
    openLobby();
  } else if (S.role !== 'guest') {
    return;
  } else if (m.t === 'lobby') {
    if (m.pick !== S.pick && !S.playing) core.demo_pick((S.pick = m.pick));
    S.lobby = m;
    if (!S.playing) drawLobby(m);
  } else if (m.t === 'oink') oink(m.seat);
  else if (m.t === 'start') beginMatch(m);
  else if (m.t === 'end' && S.playing) endMatch(m.wins);
  else if (m.t === 'bench' && S.playing) {
    endMatch();
    toast('You nodded off, so a bot took over', 5000);
  }
}

// ---------------------------------------------------------------- match
let acc = 0;
let last = performance.now();
let lastSend = 0;
let waitSince = 0;
let songFor = -1;
let seedNow = 0;

function beginMatch(m) {
  m.names.forEach((n, s) => setName(s, n || 'PIG'));
  const online = S.role !== 'sofa';
  // Online each seat drives itself; bots and the sofa belong to peer 0.
  const owners = online ? 0x03020100 : 0;
  core.start(m.seed, m.mode, m.active, m.bots, owners, S.me, m.id, online ? 2 : 0);
  S.playing = true;
  S.active = m.active;
  S.desync = false;
  acc = 0;
  waitSince = 0;
  songFor = -1;
  seedNow = m.seed;
  $('toast').classList.remove('on');
  view('play');
}

function endMatch(wins, quit) {
  if (S.role !== 'guest' && !quit) {
    for (let s = 0; s < 4; s++) if (S.active >> s & 1 && core.stat(4 + s) === 0) S.wins[s]++;
    wins = S.wins;
  }
  S.playing = false;
  core.stop();
  core.demo_pick(S.pick);
  sound.song(1);
  $('toast').classList.remove('on');
  view('lobby');
  if (S.role === 'host') tellAll({ t: 'end', wins });
  if (S.role === 'guest') drawLobby({ ...S.lobby, wins: wins ?? S.lobby.wins, playing: !wins });
  else sync();
}

function receive(from, b) {
  if (!S.playing || b.length > 4096) return;
  mem(core.io_ptr(), b.length).set(b);
  core.receive(from, b.length);
}

function transmit() {
  const to = S.role === 'host' ? [1, 2, 3] : S.role === 'guest' ? [0] : [];
  for (const p of to) {
    if (!S.links[p]) continue;
    const n = core.packet(p);
    if (n) S.links[p].sendFast(mem(core.pkt_ptr(), n).slice());
  }
}

/** Someone's inputs have dried up. Name them, and eventually the host benches them. */
function stall(now) {
  waitSince ||= now;
  const frame = core.stat(8);
  const slow = [0, 1, 2, 3].filter((s) => s !== S.me && S.links[S.role === 'host' ? s : 0] && core.stat(16 + s) + 13 < frame + 1);
  if (now - waitSince > 700) toast('Waiting for the others...', 0);
  if (S.role === 'host' && now - waitSince > 4000) {
    for (const s of slow) {
      S.links[s]?.send({ t: 'bench' });
      core.adopt(s);
    }
    waitSince = 0;
  }
}

function matchStep(now, elapsed) {
  acc = Math.min(acc + elapsed * core.pace(), DT * 8);
  let ran = false;
  while (acc >= DT) {
    const pads = input.read(S.role === 'sofa' ? S.sofa : 1);
    let packed = 0;
    if (S.role === 'sofa') pads.forEach((b, s) => (packed |= b << (s * 8)));
    else packed = pads[0] << (S.me * 8);
    const st = core.tick(packed);
    ran = true;
    acc -= DT;
    if (st & DESYNC && !S.desync) {
      S.desync = true;
      console.warn('desync', core.stat(8));
      toast('The pigs disagree about reality. Scores may differ.', 5000);
    }
    if (st & FINISHED && S.role !== 'guest') return endMatch();
    if (st & WAITING) {
      acc = 0;
      stall(now);
      break;
    }
    if (waitSince) {
      waitSince = 0;
      $('toast').classList.remove('on');
    }
  }
  if (ran || now - lastSend > 30) {
    transmit();
    lastSend = now;
  }
  sound.mask(core.take_sfx());
  const g = core.stat(13);
  if (g !== songFor) {
    songFor = g;
    sound.song((seedNow ^ (g * 7919)) >>> 0);
  }
}

let demoAcc = 0;
let logoT = 0;
function step(now, visible) {
  const elapsed = Math.min(now - last, 250);
  last = now;
  if (S.playing) matchStep(now, elapsed);
  else {
    demoAcc = Math.min(demoAcc + (calm ? 0 : elapsed), DT * 3);
    while (demoAcc >= DT) {
      core.tick_demo((now * 7) >>> 0);
      demoAcc -= DT;
      logoT++;
    }
    if (document.body.dataset.view === 'menu' && visible) {
      core.render_logo(calm ? 60 : logoT);
      blit($('logo'), core.logo_ptr(), 182, 92);
    }
  }
  if (visible) {
    core.render();
    screen.draw(mem(core.screen_ptr(), 320 * 180 * 4));
  }
}
const frame = (now) => {
  if (!document.hidden) step(now, true);
  requestAnimationFrame(frame);
};
// Hidden tabs get no animation frames. A worker timer keeps an online match alive.
const beat = new Worker(URL.createObjectURL(new Blob(['setInterval(()=>postMessage(0),16)'], { type: 'text/javascript' })));
beat.onmessage = () => document.hidden && S.playing && step(performance.now(), false);
setInterval(() => S.role === 'host' && !S.playing && sync(), 3000);

// ---------------------------------------------------------------- toolbar
const crtPref = () => localStorage.getItem('slop-crt') !== '0';
const paintTools = () => {
  $('mute').textContent = sound.muted ? 'Sound off' : 'Sound on';
  $('crt').textContent = crtPref() ? 'CRT on' : 'CRT off';
  screen.setCrt(crtPref());
};
$('mute').onclick = () => (sound.toggle(), paintTools());
$('crt').onclick = () => (localStorage.setItem('slop-crt', crtPref() ? '0' : '1'), paintTools());
$('full').onclick = () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.())?.catch(() => {});
$('leave').onclick = () => {
  if (S.playing && S.role === 'sofa') endMatch(null, true);
  else goHome();
};
let idle;
addEventListener('pointermove', (e) => {
  if (e.pointerType !== 'mouse') return;
  document.body.classList.add('mouse');
  clearTimeout(idle);
  idle = setTimeout(() => document.body.classList.remove('mouse'), 1800);
});
for (const b of document.querySelectorAll('#tools button')) b.addEventListener('click', () => b.blur());

paintTools();
core.demo_pick(CUP);
view('menu');
sound.song(1);
invited();
requestAnimationFrame(frame);
// Handy for the end-to-end test, and for poking at rollback stats in the console.
window.slop = { core, S, build };
