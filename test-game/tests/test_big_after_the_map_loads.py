"""A big picture when something loads the map's VRAM again under it: the
case `big-picture-through-a-battle`.

On the meadow, `Chart` as picture 19, toned red and sixteen lines higher
than its middle; the page fights the Avispón, then opens the slot screen,
and only then erases it. RPG Maker 2000's pictures are the map scene's, and
nothing happens to them: coming back from each, the screen is the one there
was before, to the pixel.

Seen red before the change, on both cores: it came back to the map, scrolled
as the picture was and with nobody on it. See
`tasks/a-big-picture-is-gone-after-a-battle-and-the-map-comes-back-broken.md`
in the tasks repository.
"""

from battle import in_battle
from play import playing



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

