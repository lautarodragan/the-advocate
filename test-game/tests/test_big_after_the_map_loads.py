"""A big picture when something loads the map's VRAM again under it: the
case `big-picture-through-a-battle`.

* On the shuttle's grass, map 540, `Chart` as picture 19, toned red and
  a hundred lines higher than its middle, so that a third of the screen under
  it is past the end of its layer —`big_picture_rows.s`—; the page fights the Avispón, then
  opens the slot screen, and only then erases it. RPG Maker 2000's pictures
  are the map scene's, and nothing happens to them: coming back from each,
  the screen is the one there was before, to the pixel.
* Then the page jumps to the throng, map 73, whose sprite bank is 508 tiles,
  and shows there `Parchment`, a layer that takes the sprites' VRAM, and the
  chart in its place, which keeps it: the map's bank is decompressed again,
  over where the page's own commands are, brought from the shuttle. The page
  goes on to its end, and turns a switch on.

Seen red before the change, on both cores, each half as a case of its own on
the meadow: the first came back to the map, scrolled as the picture was and
with nobody on it; and the second ran the sprites as commands. See
`tasks/a-big-picture-is-gone-after-a-battle-and-the-map-comes-back-broken.md`
and
`tasks/a-big-picture-that-brings-the-sprites-back-overwrites-the-carried-page.md`
in the tasks repository.
"""

from battle import in_battle
from carried import from_wram
from play import playing

SHUTTLE = 540
THRONG = 73
DONE = 2797


def up(sess):
    return sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")


def screen(sess):
    return sess.image().convert("RGB").tobytes()


def test_what_loads_the_map_again_leaves_it_up(core):
    from_wram(SHUTTLE)
    sess = playing(core, "big-picture-through-a-battle", seen=True)
    sess.until("the chart", lambda: up(sess), 300, seen=True)
    for _ in range(10):
        sess.advance()
    chart = screen(sess)
    assert not any(chart[-80 * 256 * 3:]), "under the chart there is nothing"
    fought = False
    for frame in range(6000):
        sess.console.hold(*(("a",) if frame % 9 == 0 else ()))
        sess.console.run(1)
        if in_battle(sess):
            fought = True
        elif fought:
            break
    else:
        raise AssertionError("the battle did not end: fought %s" % fought)
    sess.console.hold()
    # The battle's fade to the map, which ends well before the page's wait.
    sess.until("the chart back from the battle", lambda: screen(sess) == chart,
               60, seen=True)
    for _ in range(1200):
        sess.console.run(1)
        if sess.byte("menu_open"):
            break
    else:
        raise AssertionError("the slot screen did not open")
    sess.screen_up()
    assert screen(sess) != chart
    for _ in range(20):
        sess.console.hold("b")
        sess.console.run(4)
        sess.console.hold()
        sess.console.run(8)
        if not sess.byte("menu_open"):
            break
    sess.until("the chart back from the slot screen",
               lambda: screen(sess) == chart, 60, seen=True)
    # And then the jump.
    sess.until("the parchment, which takes the sprites' tiles",
               lambda: sess.map_() == THRONG and up(sess)
               and sess.word("BIG_TILES") == 0, 900, seen=True)
    sess.until("the chart in its place, past the first 256",
               lambda: sess.word("BIG_TILES") != 0, 120, seen=True)
    sess.until("the page's last command", lambda: sess.switch(DONE), 300)
    sess.until("the case over", lambda: sess.has_control() and not up(sess),
               300)
