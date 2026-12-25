// bun tools/dev.js [port]  Serves web/ plus a tiny PeerJS-compatible broker,
// so local and LAN play need no third party at all.
import { join, normalize } from 'node:path';

const root = join(import.meta.dir, '..', 'web');
const peers = new Map();
const port = Number(process.argv[2] ?? 8123);

Bun.serve({
  port,
  async fetch(req, server) {
    const url = new URL(req.url);
    if (url.pathname === '/peerjs') {
      return server.upgrade(req, { data: { id: url.searchParams.get('id') } }) ? undefined : new Response('ws only', { status: 400 });
    }
    const path = normalize(decodeURIComponent(url.pathname)).replace(/^(\.\.[/\\])+/, '');
    const file = Bun.file(join(root, path.endsWith('/') ? `${path}index.html` : path));
    return (await file.exists()) ? new Response(file, { headers: { 'cache-control': 'no-store' } }) : new Response('404', { status: 404 });
  },
  websocket: {
    open(ws) {
      if (peers.has(ws.data.id)) return ws.send('{"type":"ID-TAKEN"}'), ws.close();
      peers.set(ws.data.id, ws);
      ws.send('{"type":"OPEN"}');
    },
    message(ws, raw) {
      const m = JSON.parse(raw);
      if (m.type === 'HEARTBEAT') return;
      // As picky as the real one, so protocol slips show up locally.
      const need = { OFFER: ['sdp', 'type', 'connectionId', 'label', 'reliable', 'serialization', 'browser'], ANSWER: ['sdp', 'type', 'connectionId', 'browser'], CANDIDATE: ['candidate', 'type', 'connectionId'] }[m.type];
      if (!need?.every((k) => k in (m.payload ?? {}))) return console.warn('bad', m.type, 'from', ws.data.id), ws.close();
      const to = peers.get(m.dst);
      if (to) to.send(JSON.stringify({ ...m, src: ws.data.id }));
      else ws.send(JSON.stringify({ type: 'EXPIRE', src: m.dst, dst: ws.data.id }));
    },
    close(ws) {
      if (peers.get(ws.data.id) === ws) peers.delete(ws.data.id);
    },
  },
});
console.log(`SLOP ARCADE on http://localhost:${port}`);
