"""A page that fixes the facing turns who it comes to, if it draws the same too.

RM2k's `SetupFromPage` sets the page's direction on an event whose facing the
new page locks, animation types 2 to 4. Until 2026-12-19 the console did it only
for an event whose pages draw different things: one with the same character and
the same pose on both stayed facing wherever it had been turned.

The barracks, map 610. Everybody faces up on both pages, but who says otherwise:

* The Bugle, on the hero's right, turns four people to the right, says so with
  a switch and a moment later brings everybody's second page. *Recruit*'s
  fixes the direction and *Cadet*'s the graphic: they face up again.
  *Veteran*'s fixes nothing, and *Released*'s neither, though the one before
  did: they go on facing right.
* *Spinner* turns round until its second page, which fixes the direction, and
  faces up.
* *Corporal*, on the hero's left, turns to him when talked to; half a second
  into his page a switch brings the one that fixes the direction, and he faces
  up with the page still running. *Private*, below, who faces down, gets
  one that does not, and faces the hero until the end.

Seen in RPG_RT, under Wine, as it is here.
"""

from arrival import guided
from play import INSIST
from test_stepping_by_the_page import pose

BARRACKS = 610
RECRUIT, CADET, VETERAN, RELEASED, SPINNER, CORPORAL, PRIVATE = range(7)
UP, RIGHT, DOWN, LEFT = range(4)
SOUNDED, TURNED = 2880, 2881
TOLD, DONE = {CORPORAL: 2882, PRIVATE: 2884}, {CORPORAL: 2883, PRIVATE: 2885}
# What a page change takes to be seen: the refresh and the pose's upload.
SETTLE = 4


def facing(sess, event):
    return pose(sess, event)[0]


def press_at(sess, side):
    """A on what is at `side`, until its page starts."""
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            return
    raise AssertionError("nothing at the %s answers" % side)


def test_the_page_that_fixes_the_facing_faces_its_way(core):
    sess = guided(core, "Barracks", BARRACKS)
    sess.until_control()
    press_at(sess, "right")
    four = RECRUIT, CADET, VETERAN, RELEASED
    sess.until("everybody turned", lambda: sess.switch(TURNED), 120)
    assert [facing(sess, k) for k in four] == [RIGHT] * 4
    sess.until("the Bugle", lambda: sess.switch(SOUNDED), 120)
    sess.run(SETTLE)
    assert {k: facing(sess, k) for k in (*four, SPINNER)} == {
        RECRUIT: UP, CADET: UP, VETERAN: RIGHT, RELEASED: RIGHT, SPINNER: UP}
    sess.run(90)
    assert facing(sess, SPINNER) == UP


def test_who_talks_to_the_hero_faces_its_new_page(core):
    sess = guided(core, "Barracks", BARRACKS)
    sess.until_control()
    for who, side, to_him, after in ((CORPORAL, "left", RIGHT, UP),
                                     (PRIVATE, "down", UP, UP)):
        press_at(sess, side)
        sess.run(SETTLE)
        assert facing(sess, who) == to_him
        sess.until("the new page", lambda: sess.switch(TOLD[who]), 60)
        sess.run(SETTLE)
        while not sess.switch(DONE[who]):
            assert facing(sess, who) == after
            sess.run(1)
        sess.until_control()
        sess.run(SETTLE)
    assert (facing(sess, CORPORAL), facing(sess, PRIVATE)) == (UP, DOWN)
