"""The workshop, map 24, where the tester's "Commands" cases happen: a case
chosen, and the session stopped on the tick the hero is there with the
fade over, which is where each test counts its ticks from.

The map is 40x30 of the meadow's grass with a few trees and flowers; its
events, by the ROM's index —from zero, in the order of their ids—, are the
Mover (0), the Still (1), the chest (2), the Director (3), whose
autostart pages, chosen by variable 2210, are what a case asks the map to
do once it is there, the Twin (4), with the Mover's graphic, and the
Called (5) and the Uncalled (6), who show on switches 1202 and 1203.
"""

from play import playing

WORKSHOP = 24
MOVER, STILL, TWIN = 0, 1, 4


def arrived(core, case):
    """The case chosen, and the session on the tick it is on the workshop
    with the fade over."""
    sess = playing(core, case)
    sess.until("on the workshop", lambda: sess.map_() == WORKSHOP
               and not sess.byte("fade"), 600, seen=True)
    sess.tick = 0
    return sess


def ticks(sess, count):
    """`count` ticks, one at a time: the screen after each."""
    shots = []
    for _ in range(count):
        sess.advance()
        shots.append(sess.image())
    return shots


def until_tick(sess, tick):
    """Advances to tick `tick` counted from the arrival."""
    while sess.tick < tick:
        sess.advance()


def event_box(sess, index):
    """Where event `index` is drawn on the screen: the 16x32 of a
    character standing on its cell, in the screen's pixels."""
    x, y = sess.event(index)
    left = x * 16 - sess.word("camera_x")
    top = y * 16 - 16 - sess.word("camera_y")
    return (left, top, left + 16, top + 32)


def same(a, b, box=None):
    a, b = a.convert("RGB"), b.convert("RGB")
    if box is not None:
        a, b = a.crop(box), b.crop(box)
    return a.tobytes() == b.tobytes()
