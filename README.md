# SLOP ARCADE

26 terrible party games for one to four pigs, in the browser. Host a room, share
the five-letter code or the link, and play. No sign-up, no install, no game server.

**Play: https://liam-deacon.github.io/slop-arcade/**

| Cabinet | What you do | Button |
|---|---|---|
| Hog Wash | Paint the floor. Most mess wins | Throw slop |
| Pigtails | Don't hit a tail. Last pig wins | Hop over |
| Sumo Swine | Shove them off the plate | Belly charge |
| Ham Grenade | Blow up crates. And friends | Drop a ham |
| Prompt Invaders | Shoot the slop. Top score wins | Shoot, or hold it down |
| Pork Pong | Guard your wall. 4 lives each | Smash hit |
| Crumble | The floor is leaving. Don't stop | Hop a gap |
| Spit Roast | Jump the spinning spit | Jump |
| Disco Swineferno | Stand on the called colour | Hip bump |
| Spam Filter | Dodge the junk mail | Barrel roll |
| Pigs Might Fly | Mind the gaps. Last pig wins | Flap |
| Hot Trotters | Jump the crates. Duck the pipes | Jump, down to duck |
| Slop Grand Prix | Three laps. No manners | Boost, three per race |
| Tanks For Nothing | Shells bounce. Last pig wins | Shoot |
| Hamsteroids | Shoot hams. Shoot each other | Shoot |
| Hog Joust | Land on heads from above | Flap |
| Hog Ball | Two teams. One ball. No rules | Kick |
| Swine Flung | Grab a ball. Hit a pig | Throw |
| Hog The Spot | Nearest the middle scores | Belly charge |
| Sausage Links | Eat. Grow. Don't crash | Hold for turbo |
| Why Did The Pig | Cross the road. Then do it again | Sprint |
| Trough Luck | Catch lunch. Not anvils | Dash |
| Whack-A-Bot | Bonk the bots. Not the bombs | Bonk |
| Farmer's Looking | Run. Freeze when he turns | Hold to sprint |
| Quick Draw | Wait for 'oink'. Then fire first | Draw |
| Hot Keys | Type the arrows. Don't fumble | Arrows only |

The Slop Cup plays six at random and crowns a champion. Pot Luck picks one for you.
Whole Hog plays all of them, which takes about half an hour.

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
- There is no relay server, so a player on a strict network (some offices and mobile
  carriers) may not be able to join, even when the host's network is an ordinary one. They
  are told so after about 15 seconds. The usual cause is a "symmetric" NAT or blocked UDP.
  Another Wi-Fi often fixes it. A TURN server can be added at the top of `web/net.js`.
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
`draw`, `at` and `clock`, plus one line in the `cabinets!` table in `core/src/sim.rs`. The
picker, the cup and the tests all read that table. Keep `step` deterministic: use `c.rng`,
never the clock.

Pushes to `main` are tested, built and published to GitHub Pages.

## Licence

MIT. The Jersey 10 font is under the [SIL Open Font License](web/jersey10-LICENSE.txt).
Built with Claude Code, hence the name.
