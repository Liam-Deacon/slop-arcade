"""End-to-end multiplayer check with real browsers and real WebRTC.

    bun tools/dev.js 8123 &
    python tools/e2e.py [url] [scenario ...]

Needs `pip install playwright` and Google Chrome (or set PW_CHANNEL, e.g. msedge).
A signed browser matters on macOS: its firewall can drop WebRTC traffic to the
Chromium builds Playwright downloads. Profiles are temporary.
Scenarios run at the same time; each opens its own room.
"""
import asyncio, os, random, sys, time
from playwright.async_api import async_playwright

URL = sys.argv[1] if len(sys.argv) > 1 else "http://localhost:8123/"
KEYS = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Space"]


class Pig:
    def __init__(self, page, name):
        self.p, self.name, self.errors = page, name, []
        page.on("pageerror", lambda e: self.errors.append(str(e)))
        page.on("console", lambda m: m.type == "error" and self.errors.append(m.text))

    async def view(self, v, t=30):
        await self.p.wait_for_selector(f"body[data-view={v}]", timeout=t * 1000)

    async def text(self, sel):
        return (await self.p.text_content(sel)) or ""

    async def stat(self, k):
        return await self.p.evaluate("k => slop.core.stat(k)", k)

    async def host(self):
        await self.p.fill("#name", self.name)
        await self.p.click("#host")
        await self.view("lobby")
        return await self.text("#roomCode")

    async def join(self, code, by_link):
        if by_link:
            await self.p.goto(URL.split("#")[0] + "#" + code)
            await self.p.reload()
            await self.view("menu")
        else:
            await self.p.fill("#code", code.lower())
        await self.p.fill("#name", self.name)
        await self.p.click("#joinForm button")

    async def mash(self, stop):
        rng = random.Random(self.name)
        while not stop.is_set():
            k = rng.choice(KEYS)
            await self.p.keyboard.down(k)
            await asyncio.sleep(rng.uniform(0.05, 0.4))
            await self.p.keyboard.up(k)


async def pigs(browser, n, tag):
    out = []
    for i in range(n):
        page = await (await browser.new_context(viewport={"width": 480, "height": 400})).new_page()
        out.append(Pig(page, f"{tag}{i}"))
        await page.goto(URL)
    await asyncio.gather(*(x.view("menu") for x in out))
    return out


async def full_match(b):
    """Four players, a complete game of Sumo, identical results for everyone, then a rematch."""
    ps = await pigs(b, 4, "FULL")
    code = await ps[0].host()
    for i, g in enumerate(ps[1:]):
        await g.join(code, by_link=i % 2 == 0)
        await g.view("lobby")
    await ps[0].p.click("[data-mode='2']")
    await ps[0].p.click("#start")
    await asyncio.gather(*(x.view("play") for x in ps))
    stop = asyncio.Event()
    mash = [asyncio.create_task(x.mash(stop)) for x in ps]
    seen = {}
    t0 = time.time()
    while await ps[0].p.get_attribute("body", "data-view") == "play" and time.time() - t0 < 150:
        for x in ps:
            c = await x.stat(20)
            if c >= 0:
                seen[x.name] = (c, await x.stat(10), await x.stat(11))
        await asyncio.sleep(1)
    stop.set()
    await asyncio.gather(*mash)
    await asyncio.gather(*(x.view("lobby") for x in ps))
    await asyncio.sleep(0.5)
    tables = [await x.p.eval_on_selector_all("#seats li", "e => e.map(x => x.children[1].textContent + (x.children[2].textContent.match(/\\d+ won/) || ''))") for x in ps]
    assert all(t == tables[0] for t in tables), tables
    assert any("won" in r for r in tables[0]), tables[0]
    assert not any([await x.p.evaluate("!!slop.S.desync") for x in ps]), "desync"
    assert all(v[0] >= 10 for v in seen.values()), f"checksums barely compared: {seen}"
    await ps[0].p.click("[data-mode='0']")
    await ps[0].p.click("#start")
    await asyncio.gather(*(x.view("play") for x in ps))
    await asyncio.sleep(3)
    assert all([await x.stat(8) > 60 for x in ps]), "rematch did not run"
    return ps, f"{time.time() - t0:.0f}s, (checksums, rollbacks, deepest) {seen}"


async def leavers(b):
    """A guest quits mid-match and a bot takes over; a latecomer waits; then the host quits."""
    ps = await pigs(b, 4, "QUIT")
    code = await ps[0].host()
    for g in ps[1:3]:
        await g.join(code, by_link=False)
        await g.view("lobby")
    await ps[0].p.click("[data-mode='4']")
    await ps[0].p.click("#start")
    await asyncio.gather(*(x.view("play") for x in ps[:3]))
    await asyncio.sleep(6)
    await ps[3].join(code, by_link=True)
    await ps[3].view("lobby")
    await asyncio.sleep(0.5)
    late = await ps[3].text("#lobbyStatus")
    assert "in progress" in late, late
    # A crashed tab says nothing; the host has to notice the silence.
    await ps[1].p.close()
    before = await ps[2].stat(8)
    await asyncio.sleep(9)
    after = await ps[2].stat(8)
    assert after - before > 200, f"match froze after a leaver: {before} -> {after}"
    assert not await ps[2].p.evaluate("!!slop.S.desync"), "desync after leaver"
    cmp = await ps[2].stat(20)
    await ps[0].p.evaluate("document.querySelector('#leave').click()")
    await asyncio.gather(ps[2].view("menu"), ps[3].view("menu"))
    msg = await ps[2].text("#status")
    assert "host has left" in msg, msg
    return [ps[0], ps[2], ps[3]], f"survivor ran {after - before} frames after the leaver, {cmp} checksums"


async def doors(b):
    """Wrong code gives a clear message; a fifth player is told the room is full."""
    ps = await pigs(b, 6, "DOOR")
    await ps[5].join("ZZZZZ", by_link=False)
    code = await ps[0].host()
    for g in ps[1:4]:
        await g.join(code, by_link=False)
        await g.view("lobby")
    await ps[4].join(code, by_link=False)
    await ps[4].p.wait_for_function("document.querySelector('#status').textContent.includes('full')", timeout=20000)
    await ps[5].p.wait_for_function("document.querySelector('#status').textContent.includes('No room')", timeout=20000)
    names = await ps[3].p.eval_on_selector_all("#seats b", "e => e.map(x => x.textContent)")
    assert names == ["DOOR0", "DOOR1", "DOOR2", "DOOR3"], names
    return ps, "full and missing rooms both explained"


async def hidden(b):
    """The host's tab goes to the background; the match must keep moving for the guest."""
    ps = await pigs(b, 2, "HIDE")
    code = await ps[0].host()
    await ps[1].join(code, by_link=False)
    await ps[1].view("lobby")
    await ps[0].p.click("#start")
    await asyncio.gather(*(x.view("play") for x in ps))
    await ps[0].p.evaluate("Object.defineProperty(document, 'hidden', { get: () => true })")
    a = await ps[1].stat(8)
    await asyncio.sleep(5)
    z = await ps[1].stat(8)
    assert z - a > 200, f"guest only advanced {z - a} frames in 5s"
    return ps, f"guest advanced {z - a} frames in 5s with the host hidden"


async def blocked(b):
    """Two networks that cannot reach each other: the joiner is told that, not just "did not work"."""
    ps = await pigs(b, 2, "WALL")
    for x in ps:
        # Point every address at a reserved one that never answers. The browser tries them all and
        # reports failure itself, which is what happened on a real network with UDP blocked.
        await x.p.evaluate("""() => {
            const P = RTCPeerConnection.prototype, add = P.addIceCandidate;
            P.addIceCandidate = function (c) {
                const f = c.candidate.split(' ');
                f[4] = '192.0.2.1';
                return add.call(this, { ...c, candidate: f.join(' ') });
            };
        }""")
    code = await ps[0].host()
    await ps[1].join(code, by_link=False)
    await ps[1].p.wait_for_function("document.querySelector('#status').classList.contains('bad')", timeout=45000)
    msg = await ps[1].text("#status")
    assert "networks won't connect" in msg, msg
    return ps, "a blocked player is told why"


async def main():
    todo = {"full": full_match, "leavers": leavers, "doors": doors, "hidden": hidden, "blocked": blocked}
    pick = sys.argv[2:] or list(todo)
    async with async_playwright() as p:
        bs = [await p.chromium.launch(channel=os.environ.get("PW_CHANNEL", "chrome"), args=["--mute-audio"]) for _ in pick]

        async def run(name, b):
            t = time.time()
            try:
                ps, note = await todo[name](b)
                bad = [(x.name, x.errors) for x in ps if x.errors]
                print(f"{'FAIL' if bad else 'ok  '} {name:8} {time.time() - t:5.0f}s  {bad or note}", flush=True)
                return not bad
            except Exception as e:
                print(f"FAIL {name:8} {time.time() - t:5.0f}s  {type(e).__name__}: {e}", flush=True)
                return False

        ok = await asyncio.gather(*(run(n, b) for n, b in zip(pick, bs)))
        for b in bs:
            await b.close()
    sys.exit(0 if all(ok) else 1)


asyncio.run(main())
