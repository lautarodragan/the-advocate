"""More characters on one screen than the map's cache of sprite slots: the
nearest to the hero are the ones drawn, and the furthest wait.

The throng, map 73, from the guide: the fair's grass with a doorkeeper by
the top hedge, whom the hero lands right below, facing him, and forty
onlookers further down, every one a still pose of its own. The forty-one
ask for more slots than the sprite bank has —the build says how many—, so
some wait for one, whole, until someone leaves the screen.

Who waits was, until 2026-12-08, whoever `build_oam` reaches last: it walks
the rows from the front of the screen to the back, so the bottom of the
screen took every slot and the doorkeeper, in front of the hero, was never
drawn —Vampires Dawn's Shannar, map 15, lost a door that way, and its
execution on map 57 the townsfolk by the guillotine—. Now the nearest to
the hero get them —"who waits", in the runtime's `cache_slots.s`—: one row
that waits takes the slot of one drawn `CACHE_MARGIN` cells or more further
away, and none closer than that ever swap, so nobody flickers.

Looked at by the OAM the ROM built and its rows, on both cores, and a
golden of the screen.
"""

from rm2k_snes_harness import golden

from arrival import at, guided

THRONG = 73
DOORKEEPER = 0          # the first event, by the map's order
# Frames for the screen to settle after the fade, and then frames watched.
SETTLE = 60
WATCH = 120


def _oam(sess):
    """(x, y) on screen of every object the ROM put up."""
    raw = sess.console.ram(sess.symbol("oam") & 0x1FFFF, 544)
    out = set()
    for i in range(128):
        x, y = raw[4 * i], raw[4 * i + 1]
        high = (raw[512 + i // 4] >> (2 * (i % 4))) & 3
        x |= (high & 1) << 8
        size = 32 if high & 2 else 8
        top = y if y < 256 - size else y - 256
        if x >= 256 and x + size <= 512:
            continue
        if top >= 224 or top + size <= 0:
            continue
        out.add((x if x < 256 else x - 512, top))
    return out


def rows(sess):
    """{event: (distance from the hero in cells along both axes, drawn)} for
    every row whose page draws something on screen. A row is drawn if an
    object stands where the ROM places it."""
    sym = sess.cartridge.symbols
    stride = sym["NPC_STRIDE"]
    raw = sess.console.ram(sym["npc_buf"] & 0x1FFFF, sess.word("npc_total"))
    left, top = sess.word("screen_x"), sess.word("camera_y")
    hx, hy = sess.word("hero_x"), sess.word("hero_y")
    objects = _oam(sess)
    out = {}
    for k in range(0, len(raw), stride):
        r = raw[k:k + stride]
        if r[14] == 0:
            continue
        px, py = r[0] | r[1] << 8, r[2] | r[3] << 8
        sx = px - sym["SPRITE_OFF_X"] - left
        sy = py - sym["SPRITE_OFF_Y"] - top
        if not (-24 < sx < 248 and -24 < sy < 216):
            continue
        out[r[8]] = ((abs(px - hx) + abs(py - hy)) // 16, (sx, sy) in objects)
    return out


def test_the_nearest_to_the_hero_are_drawn_and_nobody_flickers(core):
    sess = guided(core, "Throng", THRONG)
    at(sess, SETTLE)
    seen = rows(sess)
    waiting = {e: d for e, (d, drawn) in seen.items() if not drawn}
    drawn = {e: d for e, (d, shown) in seen.items() if shown}
    assert waiting, "nobody waits: the throng no longer has more on screen than slots"
    assert DOORKEEPER in drawn, (
        "the doorkeeper, a cell from the hero, waits for a slot; drawn: %s"
        % sorted(drawn.items(), key=lambda e: e[1]))
    margin = sess.symbol("CACHE_MARGIN")
    nearest_waiting = min(waiting.values())
    furthest_drawn = max(drawn.values())
    assert furthest_drawn < nearest_waiting + margin, (
        "one drawn %d cells away while one waits %d away: waiting %s"
        % (furthest_drawn, nearest_waiting, sorted(waiting.items(), key=lambda e: e[1])))
    golden("throng", sess.image(), core)
    # Standing still, nobody changes hands: the same rows on every frame.
    for _ in range(WATCH):
        sess.advance()
        now = {e for e, (_, shown) in rows(sess).items() if shown}
        assert now == set(drawn), (
            "frame %d: %s drawn, %s gone" % (sess.tick, sorted(now - set(drawn)),
                                             sorted(set(drawn) - now)))
