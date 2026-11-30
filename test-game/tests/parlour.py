"""The parlour, map 46, from the guide: who talks, who turns and who asks.

The guide lands the hero at (10, 12), facing up, on the bottom row, which
is clear from side to side; every one of them is a walk along it to their
column and up —`walk_to`—. Its events, by the ROM's index —from zero, in
the order of their ids—:

    0 the staff door, (3, 3)           5 the twin, (4, 8), facing left
    1 the barber, (6, 3)               6 the other twin, (7, 8)
    2 the dreamer, (9, 3)              7 the turned twin, (11, 8)
    3 the chatter, (12, 3)             8 the fixed twin, (13, 8)
    4 the doorman, (15, 3)             9 the caller, (16, 6)
                                      10 the porter, (18, 6)

and two without a graphic: the stagehand, a parallel page that turns the
turned twin and the fixed twin to face right when the parlour loads —and
locks the fixed one's facing—, and the clock, which sends whoever the
caller is asking to the back room, map 47. `Map0046.json` says the rest.
"""

from play import boot, go_to

PARLOUR = 46
BACK_ROOM = 47
LANDING = (10, 12)


def arrive(core, label="Parlour"):
    """Booted, and the guide's `label` taken: the parlour, on its landing
    cell, or the back room, on its."""
    sess = boot(core)
    go_to(sess, label)
    where = BACK_ROOM if label == "Back room" else PARLOUR
    sess.until("control on map %d" % where,
               lambda: sess.map_() == where and sess.has_control(), 600)
    assert where == BACK_ROOM or sess.cell() == LANDING
    return sess


def hold(sess, button, target, limit=200):
    """Holds `button` until the hero stands on `target`."""
    for _ in range(limit):
        if sess.cell() == target:
            sess.run(2)
            return
        sess.advance(button)
    raise AssertionError("holding %s the hero never reached %s, and is at %s"
                         % (button, target, sess.cell()))


def walk_to(sess, x, y):
    """From the landing row: along it to column `x`, then up to row `y`."""
    here = sess.cell()
    assert here[1] == LANDING[1], "the walks start on the landing row"
    if x != here[0]:
        hold(sess, "left" if x < here[0] else "right", (x, LANDING[1]))
    if y != LANDING[1]:
        hold(sess, "up", (x, y))


def face(sess, button):
    """Turns the hero toward what stands beside them: holding against
    something that blocks turns without moving."""
    here = sess.cell()
    sess.run(6, holding=(button,))
    sess.run(8)
    assert sess.cell() == here, "facing %s the hero moved" % button


def talk(sess, insist=20):
    """A until a page starts."""
    for _ in range(insist):
        sess.press("a")
        if sess.running_a_page():
            return
    raise AssertionError("pressing A at %s started nothing" % (sess.cell(),))
