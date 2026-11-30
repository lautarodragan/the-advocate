"""Talking to someone who walks: the turn in their own slot, and back to
their route.

A still character that turns to the hero moves to the map's turning slot
—`test_talk.py`'s twins—. One that walks already has a slot of its own,
with its whole column of poses, so it turns there; and when the box closes
it goes back to its route, facing where the route had it.

* **The square**, map 48, from the guide: the sweeper and the pacer
  stand, but a route walks each a step and back when the square loads
  —the sweeper left and right, the pacer up and down—, as A Blurred
  Line's scenes walk its people, so their rows walk. Each is talked to
  from below: it turns to face the hero, down, in its own figure, and once
  the box is closed it faces where its route left it again.
* **The fair**, map 49, from the guide: a crowd of thirty-six, thirty-five
  pacing, more than the sprite bank has slots one each, so the map gets a
  **cache of slots** —`cache_slots.s`—: nobody owns one, and one that
  walks turns in the cache slot it has while in view. The one talked to,
  the first, stands, and a route walks it a step and back on arriving. Until 2026-11-17 `cache_want`
  drew whoever turned from its row's tile, which in a walker's row is
  nobody's —tile 0, the hero's—: taro saw A Blurred Line's Arden as Talan
  in her colours for as long as Talan's line lasted.

What is drawn is checked by its silhouette —`sheet.py`—, not its colours:
the fair's crowd lends palettes. bsnes does not expose the VRAM, so there
only `TURN_EV` and the goldens are asked. `TURN_EV` is who turned, $FF while nobody
does. These were A Blurred Line's `mechanic`, `bum` and `bum-returns` of
`test_talk_golden.py`, two walkers of its map 8, and its
`test_one_that_walks_turns_in_its_own_slot_in_a_cache_map`, over Arden in
its map 38, until 2026-11-30.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, core_name, golden

from parlour import hold
from play import boot, go_to
from sheet import shows

UP, RIGHT, DOWN, LEFT = range(4)
NOBODY = 0xFF
SQUARE, FAIR = 48, 49
# Who, where the hero stands below them, and their graphic.
WALKERS = {
    "sweeper": (0, (6, 7), ("People2", 1)),
    "pacer": (1, (14, 7), ("People2", 2)),
}


def vram(core):
    """Whether the silhouettes can be read: bsnes does not expose the VRAM,
    so there the goldens and `TURN_EV` are what is asked."""
    return core_name(core) != "bsnes"


def facing(sess, graphic):
    """Which way some object on screen shows `graphic` standing, or None."""
    for direction in range(4):
        if shows(sess, graphic, direction):
            return direction
    return None


def arrive(core, label, where):
    sess = boot(core)
    go_to(sess, label)
    sess.until("control on map %d" % where,
               lambda: sess.map_() == where and sess.has_control(), 600)
    return sess


def talk_when_in_front(sess, limit=200):
    """A until the page starts, and its box is up."""
    for _ in range(limit):
        sess.press("a")
        if sess.running_a_page():
            break
    else:
        raise AssertionError("A at %s started nothing" % (sess.cell(),))
    sess.until("its box", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(10)


@pytest.mark.parametrize("name", list(WALKERS))
def test_one_that_walks_turns_in_its_own_slot(core, name):
    index, stand, graphic = WALKERS[name]
    sess = arrive(core, "Square", SQUARE)
    hold(sess, "left" if stand[0] < 10 else "right", (stand[0], 12))
    hold(sess, "up", stand)
    before = facing(sess, graphic) if vram(core) else RIGHT
    assert before is not None and before != DOWN, (
        "the %s, after its route, should not face the hero already: %s"
        % (name, before))
    talk_when_in_front(sess)
    turned = sess.byte("TURN_EV"), sess.byte("TURN_DIR")
    assert turned == (index, DOWN), "TURN_EV and TURN_DIR are %s" % (turned,)
    assert not vram(core) or shows(sess, graphic, DOWN), (
        "nobody is drawn as the %s facing down" % name)
    golden("walker-%s-turned" % name, sess.image(), core)
    sess.press("a")
    sess.until("the box closed", sess.has_control, 300)
    sess.run(10)
    assert sess.byte("TURN_EV") == NOBODY, "it is still turned"
    assert not vram(core) or facing(sess, graphic) == before, (
        "the %s did not go back to facing %d" % (name, before))
    golden("walker-%s-back" % name, sess.image(), core)


def test_one_that_walks_turns_in_its_own_slot_in_a_cache_map(core):
    """She faces the hero, below her, in her own figure: some object on
    screen shows People1's first facing down. With the bug, an object shows
    the hero's figure instead."""
    sess = arrive(core, "Fair", FAIR)
    hold(sess, "up", (3, 4))
    talk_when_in_front(sess)
    turned = sess.byte("TURN_EV"), sess.byte("TURN_DIR")
    assert turned == (0, DOWN), "TURN_EV and TURN_DIR are %s" % (turned,)
    assert not vram(core) or shows(sess, ("People1", 0), DOWN), (
        "nobody is drawn as the crowd's first facing down")
    golden("walker-in-a-cache", sess.image(), core)
