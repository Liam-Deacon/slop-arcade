# SLOP ARCADE

Six terrible party games for one to four pigs, in the browser. Host a room, share
the five-letter code or the link, and play. No sign-up, no install, no game server.

**Play: https://liam-deacon.github.io/slop-arcade/**

| Cabinet | What you do | Fire button |
|---|---|---|
| Hog Wash | Paint the floor, most mess wins | Throw slop |
| Pigtails | Don't hit a tail, last pig wins | Hop over |
| Sumo Swine | Shove everyone off a shrinking plate | Belly charge |
| Ham Grenade | Blow up crates and friends | Drop a ham |
| Prompt Invaders | Shoot the extra fingers off things | Shoot |
| Pork Pong | Guard your wall, four lives | Smash |

The Slop Cup plays all six in a random order and crowns a champion.

Move with arrows or WASD, fire with space or enter. Gamepads and touch work too. Up to
four can share one screen, and bots fill any empty spots. If someone drops out in the
middle of a match, a bot takes over their pig and everyone else carries on.

## How it works

Everything that matters is one Rust to WebAssembly module of about 200 KB with no
dependencies: the simulation, the bots, the 320x180 software renderer, the netcode and
the chip synth. The music is composed from the match seed, so no two matches sound the
same, and none of them sound good. JavaScript moves pixels, samples and packets around.

Online play is peer to peer over WebRTC with rollback netcode:

- Every browser runs the same deterministic simulation and only inputs are sent.
- Each one guesses what the others are pressing, then rewinds and replays if it was wrong.
- The host relays inputs. Packets repeat anything not yet acknowledged, so loss is cheap.
- Peers swap checksums of confirmed frames, and rooms refuse mismatched builds.

## Good to know

- Room codes go through the free public [PeerJS](https://peerjs.com) broker, which introduces
  the browsers and then steps out of the way. If it is down, hosting and joining are too.
- There is no relay server. If two players are both behind strict networks (some offices
  and mobile carriers) they may not be able to connect. A TURN server can be added at the
  top of `web/net.js`.
- Peer to peer means players in a room can see each other's IP address. Play with friends.
- If the host leaves, the room closes.

## Build and test

Needs Rust with the `wasm32-unknown-unknown` target, and [Bun](https://bun.sh) for the dev server.

```bash
./build.sh                 # core/ to web/slop.wasm
bun tools/dev.js           # http://localhost:8123, with its own matchmaking broker
cd core && cargo test --release
python tools/e2e.py        # real browsers playing each other (see the file for setup)
```

Anyone on the same network can join through your machine's address, with no outside service.

`core/src/games/` has one file per game. A game is a struct with `new`, `step`, `bot`,
`draw`, `at` and `clock`. Keep `step` deterministic: use `c.rng`, never the clock.

Pushes to `main` are tested, built and published to GitHub Pages.

## Licence

MIT. The Jersey 10 font is under the [SIL Open Font License](web/jersey10-LICENSE.txt).
Built with Claude Code, hence the name.
