"""A big picture when something loads the map's VRAM again under it: the
cases `big-picture-through-a-battle` and `big-pictures-after-a-jump`.

* On the meadow, `Chart` as picture 19, toned red and sixteen lines higher
  than its middle; the page fights the Avispón, then opens the slot screen,
  and only then erases it. RPG Maker 2000's pictures are the map scene's, and
  nothing happens to them: coming back from each, the screen is the one there
  was before, to the pixel.
* The page jumps to the throng, map 73, whose sprite bank is 508 tiles, and
  shows there `Parchment`, a layer that takes the sprites' VRAM, and the chart
  in its place, which keeps it: the map's bank is decompressed again, over
  where the page's own commands are, brought from the meadow. The page goes
  on to its end, and turns a switch on.

Seen red before the change, on both cores: the first came back to the map,
scrolled as the picture was and with nobody on it; and the second ran the
sprites as commands. See
`tasks/a-big-picture-is-gone-after-a-battle-and-the-map-comes-back-broken.md`
and
`tasks/a-big-picture-that-brings-the-sprites-back-overwrites-the-carried-page.md`
in the tasks repository.
"""

from battle import in_battle
from play import playing

THRONG = 73
DONE = 2797


def up(sess):
    return sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")


def screen(sess):
    return sess.image().convert("RGB").tobytes()


def test_a_battle_and_the_slot_screen_come_back_to_it(core):
    sess = playing(core, "big-picture-through-a-battle", seen=True)
    sess.until("the chart", lambda: up(sess), 300, seen=True)
    for _ in range(10):
        sess.advance()
    chart = screen(sess)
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
    sess.until("the case over", sess.has_control, 600)
    assert not up(sess)


def test_the_page_that_shows_them_goes_on(core):
    sess = playing(core, "big-pictures-after-a-jump", seen=True)
    sess.until("the parchment, which takes the sprites' tiles",
               lambda: sess.map_() == THRONG and up(sess)
               and sess.word("BIG_TILES") == 0, 900, seen=True)
    sess.until("the chart in its place, past the first 256",
               lambda: sess.word("BIG_TILES") != 0, 120, seen=True)
    sess.until("the page's last command", lambda: sess.switch(DONE), 300)
    sess.until("the case over", lambda: sess.has_control() and not up(sess),
               300)
