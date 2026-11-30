"""A map with more events than the console's RAM holds: the twins share a
row, and the exits left out say so.

Each event of the loaded map is a row in bank 0 —`ev_pos_buf`, `ev_flags`,
`pick_by_ev`—, and there are `EV_MAX` of them, 120. A map with more keeps
the ones that matter and the cartridge is built anyway, with a WARNING
that names the ones left out: `trim.rs` in `rm2k-snes/convert/`, and the
book's divergence "Events that do not fit in the RAM". Two things are
asked of it here:

* **the twins**: events with the same pages, invisible and still, keep one
  row, the lowest id's; each of the others is a cell in the table behind
  the map's positions, and a step on it runs the first one's page, as
  RM2k runs its own;
* **an exit left out is not silent**: exits go last, after every other
  page that runs, and when one goes anyway the lowest of those left out
  keeps a row with a box that says so —"An exit left out here"—, which
  the others share as twins, so the player who steps on one is told why
  nothing happens.

The bridge, map 18, is both, written by a script. Its east edge is a road
home: twenty touch events, one per row, each a `Teleport` to the meadow,
the same page twenty times, so nineteen are twins of event 1. Its bridge
has three rows of planks over two ponds: the middle row sound, and the
two outer ones rotten, 126 touch events, each a fall into the pond and a
swim to the shore straight across —a `Teleport` to this map, to the
shore cell north or south of it—, so no two are twins. That is 127 rows
for 120, and every one an exit: the eight highest ids, the four
easternmost columns of rotten planks, are left out, 139 keeps its row for
the box and the other seven are its twins.

What this asks used to be asked in A Blurred Line, on cartridges that made
the converter believe the RAM held fewer events: its `test_twins.py`, on
map 255's bridge of 61 creaking boards with `--test-events-max 16`, and
Zounds' `test_an_exit_left_out_says_so`, on its maps 47 and 51 with 12.
Here the map is past the real cap, and both cartridges are gone: see
`tasks/the-move-the-small-cartridges.md` in the-advocate-work.
"""

from play import MEADOW, START, boot, go_to

BRIDGE = 18
ARRIVAL = (2, 10)
# The sound row, and the rotten ones north and south of it, with the shore
# each falls to.
MIDDLE, NORTH, SOUTH, NORTH_SHORE = 10, 9, 11, 1
# 127 events that are not twins, and 120 rows: 119 kept, and the box's.
ROWS = 120
# The first rotten plank, kept, and the last column whose planks are; the
# first column left out, whose north plank is event 139, the box's row,
# and whose south one, 140, is a twin of it.
FIRST_PLANK = 4
LAST_KEPT = 62
FIRST_LEFT_OUT = 63
# The road home, a column east of the bridge's end.
ROAD = 71


def on_the_bridge(core):
    sess = boot(core)
    go_to(sess, "Bridge")
    sess.until("control", sess.has_control, 300)
    assert sess.map_() == BRIDGE and sess.cell() == ARRIVAL, (
        "the guide's bridge left the hero on map %d, at %s"
        % (sess.map_(), sess.cell()))
    return sess


def walk(sess, button, target, limit=1500):
    """Holds `button` until the hero stands on `target`."""
    for _ in range(limit):
        if sess.cell() == target and not sess.byte("fade"):
            sess.run(2)
            return
        sess.advance(button)
    raise AssertionError("walking %s the hero did not reach %s: at %s"
                         % (button, target, sess.cell()))


def step_onto(sess, button, limit=60):
    """Holds `button` until a page starts: the one of the cell stepped on."""
    for _ in range(limit):
        if sess.running_a_page() or sess.byte("fade"):
            return
        sess.advance(button)
    raise AssertionError("stepping %s from %s started nothing"
                         % (button, sess.cell()))


def test_the_twins_and_the_left_out_take_no_row(core):
    sess = on_the_bridge(core)
    assert sess.byte("ev_total") == ROWS, (
        "the bridge has 146 events, 19 of them twins and 7 exits left out "
        "that share the box's row: %d rows, and the ROM has %d"
        % (ROWS, sess.byte("ev_total")))


def test_a_kept_plank_drops_the_hero_to_the_shore(core):
    sess = on_the_bridge(core)
    walk(sess, "right", (FIRST_PLANK, MIDDLE))
    step_onto(sess, "up")
    sess.until("on the shore", lambda: sess.cell() == (FIRST_PLANK, NORTH_SHORE)
               and sess.has_control(), 300)
    assert sess.map_() == BRIDGE


def test_the_last_kept_plank_still_drops_the_hero(core):
    """The westmost column before the ones left out: the cut is where the
    WARNING says, not a column early."""
    sess = on_the_bridge(core)
    walk(sess, "right", (LAST_KEPT, MIDDLE))
    step_onto(sess, "up")
    sess.until("on the shore", lambda: sess.cell() == (LAST_KEPT, NORTH_SHORE)
               and sess.has_control(), 300)


def test_a_plank_left_out_says_so(core):
    """Event 139's cell, the box's own row, and 140's, a twin of it: both
    open the box, and the hero stays on the plank."""
    for button, row in (("up", NORTH), ("down", SOUTH)):
        sess = on_the_bridge(core)
        walk(sess, "right", (FIRST_LEFT_OUT, MIDDLE))
        step_onto(sess, button)
        sess.until("the box", sess.box_up, 300)
        assert sess.map_() == BRIDGE and sess.cell() == (FIRST_LEFT_OUT, row), (
            "an exit left out moved the hero: map %d, %s"
            % (sess.map_(), sess.cell()))
        sess.press("a")
        sess.until("control", sess.has_control, 300)
        assert sess.cell() == (FIRST_LEFT_OUT, row)


def test_a_twin_of_the_road_runs_the_firsts_page(core):
    """The road's row 10 is event 11, a twin of event 1 at (71, 0): no row
    of its own, and stepping on it takes the hero home all the same."""
    sess = on_the_bridge(core)
    walk(sess, "right", (ROAD - 1, MIDDLE))
    step_onto(sess, "right")
    sess.until("home", lambda: sess.map_() == MEADOW and sess.has_control(), 300)
    assert sess.cell() == START
