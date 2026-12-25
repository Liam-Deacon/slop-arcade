// Rooms over WebRTC. A PeerJS-compatible broker introduces the browsers to each
// other by code; after that everything flows peer to peer, host in the middle.

const ALPHABET = 'BCDFGHJKLMNPSTVWXZ'; // no vowels, no accidental words, nothing that reads as another letter
export const CODE_LEN = 5;
const PREFIX = 'slop-arcade-1-';
const MAX_PLAYERS = 4;

// STUN only: enough when both routers keep one outside port per socket. One player behind a
// symmetric NAT, or with UDP blocked, is enough to need a TURN relay, which someone has to
// run or pay for. Add one here if you have it.
const ICE = {
  iceServers: [{ urls: ['stun:stun.l.google.com:19302', 'stun:stun.cloudflare.com:3478'] }],
};

const rand = (n) => crypto.getRandomValues(new Uint32Array(1))[0] % n;
export const makeCode = () => Array.from({ length: CODE_LEN }, () => ALPHABET[rand(ALPHABET.length)]).join('');
export const cleanCode = (s) => [...s.toUpperCase()].filter((c) => ALPHABET.includes(c)).join('').slice(0, CODE_LEN);

function brokerUrl(id, token) {
  const local = /^(localhost|127\.0\.0\.1|\[::1\])$/.test(location.hostname) || /^(10|192\.168)\./.test(location.hostname);
  const useLocal = local && new URLSearchParams(location.search).get('broker') !== 'public';
  const base = useLocal ? `ws://${location.host}` : 'wss://0.peerjs.com';
  return `${base}/peerjs?key=peerjs&id=${id}&token=${token}&version=1.5.4`;
}

class Broker {
  constructor(id, onMessage) {
    this.id = id;
    this.onMessage = onMessage;
    this.closed = false;
    this.token = rand(2 ** 32).toString(36); // same token lets us reclaim our id after a drop
  }
  open() {
    return new Promise((resolve, reject) => {
      const ws = (this.ws = new WebSocket(brokerUrl(this.id, this.token)));
      const fail = (why) => reject(new Error(why));
      const timer = setTimeout(() => (fail('broker-timeout'), ws.close()), 10000);
      ws.onmessage = (e) => {
        const m = JSON.parse(e.data);
        if (m.type === 'OPEN') {
          clearTimeout(timer);
          this.beat = setInterval(() => this.send({ type: 'HEARTBEAT' }), 5000);
          resolve();
        } else if (m.type === 'ID-TAKEN') fail('id-taken');
        else if (m.type === 'ERROR') fail('broker-error');
        else this.onMessage(m);
      };
      ws.onerror = () => fail('broker-unreachable');
      ws.onclose = () => {
        clearInterval(this.beat);
        fail('broker-unreachable');
        // A host must stay findable for latecomers, so quietly re-register.
        if (!this.closed) setTimeout(() => !this.closed && this.open().catch(() => {}), 3000);
      };
    });
  }
  send(m) {
    if (this.ws?.readyState === 1) this.ws.send(JSON.stringify(m));
  }
  close() {
    this.closed = true;
    clearInterval(this.beat);
    this.ws?.close();
  }
}

/** One WebRTC link with a reliable control channel and a lossy input channel. */
class Link {
  constructor(broker, remote, events) {
    this.remote = remote;
    this.broker = broker;
    this.events = events;
    this.pending = [];
    this.open = false;
    this.dead = false;
    this.rtt = 0;
    this.cid = `dc_${makeCode()}${makeCode()}`;
    const pc = (this.pc = new RTCPeerConnection(ICE));
    pc.onicecandidate = (e) => e.candidate && this.signal('CANDIDATE', { candidate: e.candidate.toJSON() });
    pc.onconnectionstatechange = () => {
      // Browsers often give up before our own timer does. Never having opened means no way through.
      if (pc.connectionState === 'failed') this.close(this.open ? 'closed' : 'no-route');
      if (pc.connectionState === 'closed') this.close();
      clearTimeout(this.grace);
      if (pc.connectionState === 'disconnected') this.grace = setTimeout(() => this.close(), 4000);
    };
    this.ctl = pc.createDataChannel('ctl', { negotiated: true, id: 0 });
    this.fast = pc.createDataChannel('in', { negotiated: true, id: 1, ordered: false, maxRetransmits: 0 });
    this.fast.binaryType = 'arraybuffer';
    this.ctl.onopen = () => {
      this.open = true;
      this.pinger = setInterval(() => this.send({ t: 'ping', at: performance.now() }), 1500);
      events.open(this);
    };
    this.ctl.onclose = () => this.close();
    this.ctl.onmessage = (e) => {
      let m;
      try {
        m = JSON.parse(e.data);
      } catch {
        return;
      }
      if (m.t === 'ping') this.send({ t: 'pong', at: m.at });
      else if (m.t === 'bye') this.close();
      else if (m.t === 'pong') this.rtt = Math.round(performance.now() - m.at);
      else events.message(this, m);
    };
    this.fast.onmessage = (e) => events.packet(this, new Uint8Array(e.data));
    // A closing tab may never say so at the network level, so say it ourselves.
    this.bye = () => this.send({ t: 'bye' });
    addEventListener('pagehide', this.bye);
    this.timer = setTimeout(() => !this.open && this.close('no-route'), 20000);
  }
  signal(type, payload) {
    // The public broker hangs up on anything that lacks the full PeerJS envelope.
    const envelope = { type: 'data', connectionId: this.cid };
    if (type !== 'CANDIDATE') envelope.browser = 'chrome';
    if (type === 'OFFER') Object.assign(envelope, { label: this.cid, reliable: true, serialization: 'json' });
    this.broker.send({ type, dst: this.remote, payload: { ...payload, ...envelope } });
  }
  async call() {
    await this.pc.setLocalDescription(await this.pc.createOffer());
    this.signal('OFFER', { sdp: this.pc.localDescription.toJSON() });
  }
  async hear(type, payload) {
    this.cid = payload.connectionId ?? this.cid;
    if (type === 'CANDIDATE') {
      if (this.pc.remoteDescription) await this.pc.addIceCandidate(payload.candidate);
      else this.pending.push(payload.candidate);
      return;
    }
    await this.pc.setRemoteDescription(payload.sdp);
    for (const c of this.pending.splice(0)) await this.pc.addIceCandidate(c);
    if (type === 'OFFER') {
      await this.pc.setLocalDescription(await this.pc.createAnswer());
      this.signal('ANSWER', { sdp: this.pc.localDescription.toJSON() });
    }
  }
  send(m) {
    if (this.ctl.readyState === 'open') this.ctl.send(JSON.stringify(m));
  }
  sendFast(bytes) {
    // If the pipe is backed up, skip: the next packet carries everything anyway.
    if (this.fast.readyState === 'open' && this.fast.bufferedAmount < 4096) this.fast.send(bytes);
  }
  close(why = 'closed') {
    if (this.dead) return;
    this.dead = true;
    clearTimeout(this.timer);
    clearTimeout(this.grace);
    clearInterval(this.pinger);
    removeEventListener('pagehide', this.bye);
    this.pc.close();
    this.events.close(this, why);
  }
}

/** Host side: `events` gets join(link), leave(link), message, packet. */
export async function hostRoom(events) {
  const links = new Map();
  let broker;
  const onMessage = (m) => {
    if (!m.src || !m.payload) return;
    let l = links.get(m.src);
    if (m.type === 'OFFER' && !l) {
      if (links.size >= MAX_PLAYERS + 2) return;
      l = new Link(broker, m.src, {
        ...events,
        open: events.join,
        close: (x) => (links.delete(m.src), events.leave(x)),
      });
      links.set(m.src, l);
    }
    l?.hear(m.type, m.payload).catch(() => l.close());
  };
  for (let tries = 0; ; tries++) {
    const code = makeCode();
    broker = new Broker(PREFIX + code, onMessage);
    try {
      await broker.open();
      return {
        code,
        close() {
          broker.close();
          for (const l of [...links.values()]) l.close();
        },
      };
    } catch (e) {
      broker.close();
      if (e.message !== 'id-taken' || tries > 4) throw e;
    }
  }
}

/** Joiner side: resolves with a live link, or rejects with a reason. */
export function joinRoom(code, events) {
  return new Promise((resolve, reject) => {
    let link;
    let done = false;
    const me = `${PREFIX}p-${makeCode()}${makeCode()}`;
    const broker = new Broker(me, (m) => {
      if (m.type === 'EXPIRE') link?.close('no-room');
      else if (m.src === PREFIX + code && m.payload) link?.hear(m.type, m.payload).catch(() => link.close());
    });
    broker.open().then(() => {
      link = new Link(broker, PREFIX + code, {
        ...events,
        open(l) {
          done = true;
          broker.close(); // introductions are over
          resolve(l);
        },
        close(l, why) {
          broker.close();
          if (done) events.close(l, why);
          else reject(new Error(why));
        },
      });
      return link.call();
    }).catch((e) => (broker.close(), reject(e)));
  });
}
