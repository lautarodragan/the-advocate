"""A jump whose step is drawn, or looks at the hero, goes where it says then.

RM2k's `BeginMoveRouteJump` adds up what lies between `begin_jump` and
`end_jump`, and a `move_random`, a `move_towards_hero` or a
`move_away_from_hero` there adds a step to the side that `TurnRandom` or the
hero's cell gives, asked each time the jump is built. Until 2026-12-25 the
compiler refused the three there: The Longing Ribbon's chair, map 33, which
hops one cell at random over and over, stood still, and a page whose
`MoveEvent` had one was left out.

The hopscotch, map 862, in the order of its events:

* the *hopper*, in a pen three cells wide, with the chair's route: a jump of
  one random step with a sound in it, which RM2k does not play there. Its route
  is not skippable, so a jump into the hedge is drawn again.
* the *follower* jumps three times toward the hero and stops, and the *shy*
  one twice away, the second with a step down added.
* the *sent* one and the hero jump at random by a `MoveEvent`, from the mat
  the hero stands on.
"""

from arrival import guided

HOPSCOTCH = 862
HOPPER, FOLLOWER, SHY, SENT = range(4)
HERO_AT, SENT_AT = (10, 9), (5, 10)


def test_each_jump_of_the_hopper_goes_to_a_side_drawn_then(core):
    sess = guided(core, "Hopscotch", HOPSCOTCH)
    went, before = [], sess.event(HOPPER)
    for _ in range(900):
        sess.run(1)
        now = sess.event(HOPPER)
        if now != before:
            went.append((now[0] - before[0], now[1] - before[1]))
            before = now
        assert 3 <= now[0] <= 5 and 3 <= now[1] <= 5, \
            "the hopper is out of its pen, at %s" % (now,)
    assert len(went) > 20, "the hopper jumped %d times" % len(went)
    assert set(went) == {(0, -1), (1, 0), (0, 1), (-1, 0)}, sorted(set(went))


def test_toward_and_away_ask_where_the_hero_is_at_each_jump(core):
    """The follower starts six columns and five rows from the hero: left while
    the columns are more, and down on the tie, which the rows win."""
    sess = guided(core, "Hopscotch", HOPSCOTCH)
    sess.run(120)
    assert sess.cell() == HERO_AT
    assert sess.event(FOLLOWER) == (14, 5), sess.event(FOLLOWER)
    assert sess.event(SHY) == (15, 10), sess.event(SHY)


def test_a_moveevent_s_jump_at_random_moves_who_it_names_one_cell(core):
    sess = guided(core, "Hopscotch", HOPSCOTCH)
    sess.run(60)
    assert sess.event(SENT) == SENT_AT
    sess.press("a")
    sess.run(60)
    for who, at, start in (("the sent one", sess.event(SENT), SENT_AT),
                           ("the hero", sess.cell(), HERO_AT)):
        far = abs(at[0] - start[0]) + abs(at[1] - start[1])
        assert far == 1, "%s went from %s to %s" % (who, start, at)
    assert sess.has_control()
