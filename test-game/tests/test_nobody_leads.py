"""An autostart page that takes out a leader with nothing to draw while two
others join: the hero goes from not being seen to being the new first one.

In RM2k the hero's graphic is the first of the party's. Nobody, actor 14,
has a CharSet with not one opaque pixel, `Nobody.png`: led by him the hero
is not seen, and walks. Nobody's friend, on the chapel, puts him in and
takes the Hero out; the cloister's Changing of the guard, an autostart page
on the condition that Nobody is in the party, takes him out and brings
Alda and Ivo in, and then its condition no longer holds.

It was A Blurred Line's `test_page[party-121]`, in the ports'
`tests/rpgmaker/test_walk_golden.py`, until 2026-11-30: its map 121's
page takes out DummyHero —an empty cell of a CharSet— and brings Talan and
Sern in, on a map no playthrough reaches, from a test page.
"""

from rm2k_snes_harness import core_name, golden

import sheet
from play import boot, close_the_boxes, go_to

CLOISTER, CHAPEL = 56, 57
NOBODY, ALDA, IVO, HERO = 14, 2, 5, 1
# Alda's cell of People1, and the row facing right: the chapel's door
# leaves the hero facing right.
ALDA_LOOKS = ("People1", 0)
HERO_LOOKS = ("People1", 2)
RIGHT = 1
# A Blurred Line's test looked 240 ticks after the arrival.
SETTLED = 240


def test_nobody_hands_the_lead_to_alda_and_ivo(core):
    sess = boot(core)
    go_to(sess, "Chapel")
    sess.until("control on the chapel",
               lambda: sess.map_() == CHAPEL and sess.has_control(), 600)
    # Nobody's friend stands right of the landing.
    sess.walk_until_blocked("right")
    for _ in range(6):
        sess.press("a")
        if sess.running_a_page():
            break
    close_the_boxes(sess)
    assert sess.party() == [NOBODY], (
        "Nobody's friend leaves Nobody alone in the party: %s" % sess.party())
    # Who is drawn is read from the VRAM, which bsnes's libretro core does
    # not expose: there the golden alone says it.
    looks = core_name(core) == "snes9x"
    assert not looks or not any(sheet.shows(sess, HERO_LOOKS, direction)
                                for direction in range(4)), (
        "led by Nobody, the Hero is still drawn")
    # Down to the door, and the cloister's autostart on arriving.
    for _ in range(300):
        sess.advance("down")
        if sess.map_() == CLOISTER:
            break
    else:
        raise AssertionError("walking down the hero never left the chapel")
    sess.tick = 0
    sess.run(SETTLED)
    assert sess.party() == [ALDA, IVO], (
        "the Changing of the guard leaves Alda and Ivo, and the party is %s"
        % sess.party())
    assert not looks or sheet.shows(sess, ALDA_LOOKS, RIGHT), (
        "the hero is not drawn as Alda")
    golden("nobody-leads", sess.image(), core)
