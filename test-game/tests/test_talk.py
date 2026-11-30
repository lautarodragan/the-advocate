"""Talking to someone: RM2k's rule for starting a page with A
—`Game_Player::CheckActionEvent`—, its conditions, the turn toward the hero
and the queue of interactions.

The parlour, map 46, from the guide —see `parlour.py`—:

* **the chatter** says one box, as many times as asked: the ninth time
  goes past the eighth interaction, which is where the queue of eight
  pointers the events had before their two bits broke;
* **the doorman** talks only with switch 2041 on —his second page's
  condition—: the guide's "Parlour" turns it off and "Parlour, let in"
  turns it on, so A does nothing on one visit and opens his box on the
  other;
* **the twins**: four with the same graphic and pose, facing left. The
  first is talked to from each of its four sides, and turns to face the
  hero and shows that facing's pose: a still one moves to the map's
  turning slot and leaves its twin, the second, as it was —their pages
  face left in the middle column, and the cartridge carries of what only
  turns the four facings of its column, not the twelve poses: `map_poses`
  in Wally, `requested` in rm2k-snes-mapdata—. The third was sent to face
  right by a route when the parlour loaded —the stagehand's parallel
  page—, and the route slot stays: it turns all the same. The fourth's
  route also locked its facing, command 26, as `RunDirectorScene` does in
  A Blurred Line: `Game_Event::ScheduleForegroundExecution` only turns an
  event if `!(IsFacingLocked() || IsSpinning())`, so it does not turn.

`TURN_EV` is the only state of the turn that does not depend on a row of
`npc_buf`: it is $FF while nobody turns. It is looked at and not only the
golden because a golden cannot go red before a fix, and this can.

These were A Blurred Line's `test_talk_golden.py`'s `talk`,
`talk-repeated`, `talk-without-switch`, `twin`, `twin-route`, `twin-fixed`
and the turn from each side, over Talan's pad and test pages that jumped
there, until 2026-11-30. Its scenes —the tram, the fire, the cars of its
map 9— are its own and stay there, and so do the ones that walk —the
mechanic and the bum, a walker turning in its own slot— and Arden in a
map with a cache of slots, which the parlour is not.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from parlour import arrive, face, hold, talk, walk_to

UP, RIGHT, DOWN, LEFT = range(4)
NOBODY = 0xFF
TWIN, OTHER_TWIN, TURNED_TWIN, FIXED_TWIN = 5, 6, 7, 8
CHATTER, DOORMAN = (12, 4), (15, 4)


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)


def test_the_ninth_talk_opens_its_box_too(core):
    """Nine times in a row, each box closed before the next talk."""
    sess = arrive(core)
    walk_to(sess, *CHATTER)
    for time in range(1, 10):
        talk(sess)
        shown(sess)
        if time == 9:
            sess.run(30)
            golden("talk-ninth", sess.image(), core)
        sess.press("a")
        sess.until("the chatter done, time %d" % time, sess.has_control, 300)


def test_a_page_whose_switch_is_off_does_not_start(core):
    sess = arrive(core)
    walk_to(sess, *DOORMAN)
    for _ in range(10):
        sess.press("a")
        assert not sess.running_a_page(), (
            "the doorman's page started with 2041 off")
    sess.run(30)
    assert not sess.byte("msg_open")


def test_with_its_switch_on_it_does(core):
    sess = arrive(core, "Parlour, let in")
    walk_to(sess, *DOORMAN)
    talk(sess)
    shown(sess)


def turned(sess):
    return sess.byte("TURN_EV"), sess.byte("TURN_DIR")


# The first twin, at (4, 8), from each side: the path from the landing
# row, the button that faces it, and the facing it has to take.
SIDES = {
    "above": ([(5, 7), (4, 7)], "down", UP),
    "right": ([(5, 8)], "left", RIGHT),
    "below": ([(4, 9)], "up", DOWN),
    "left": ([(3, 8)], "right", LEFT),
}


@pytest.mark.parametrize("side", list(SIDES))
def test_a_still_one_turns_toward_the_hero_from_each_side(core, side):
    """It turns, faces the hero, and shows that facing's pose; its twin
    beside it keeps facing left."""
    path, button, facing = SIDES[side]
    sess = arrive(core)
    walk_to(sess, *path[0])
    for cell in path[1:]:
        hold(sess, "left" if cell[0] < sess.cell()[0] else "up", cell)
    face(sess, button)
    talk(sess)
    shown(sess)
    sess.run(30)
    assert turned(sess) == (TWIN, facing), (
        "TURN_EV and TURN_DIR are %s" % (turned(sess),))
    golden("turn-%s" % side, sess.image(), core)


def test_a_finished_route_does_not_prevent_turning(core):
    """The turned twin faces right from its route, and turns to the hero,
    below it, all the same."""
    sess = arrive(core)
    walk_to(sess, 11, 9)
    talk(sess)
    shown(sess)
    assert turned(sess) == (TURNED_TWIN, DOWN), (
        "TURN_EV and TURN_DIR are %s" % (turned(sess),))


def test_the_fixed_gaze_does_not_turn(core):
    """`IsFacingLocked`: command 26 of a route beats the turn."""
    sess = arrive(core)
    walk_to(sess, 13, 9)
    talk(sess)
    shown(sess)
    assert turned(sess)[0] == NOBODY, (
        "the fixed twin turned: TURN_EV is $%02X" % turned(sess)[0])
