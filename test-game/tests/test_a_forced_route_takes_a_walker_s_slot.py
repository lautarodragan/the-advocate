"""A page's route is walked though every slot is taken by who walks at random.

The console walks twelve events at once —`ROUTE_EV_MAX`—. The ones that walk by
their page's movement type leave four for the pages' `MoveEvent`s, but a forced
route's slot may be a walker's after it, and a walker never ends: with the
twelve theirs, no page moved anybody else. In The Longing Ribbon's cave, map 31,
the bats took them one by one, each time Sara's steps ended; the chest that
falls from the wall did not, and the story stopped there. Now a walker gives
its slot up, `walk_yields`, and stands until it finds another.

The rookery, map 816: fourteen flyers at random at frequency 8, which never
stand. The Ringer sends twelve of them a route —a turn— and then the Bell three
cells down, through whoever is there.

And what the one that loses its slot keeps: the Abbot tells the Novice to go
through walls, a flyer takes that slot when the route ends, and the hero still
walks through him, as in RM2k, where it lasts until the map is loaded again. In
that same cave the bats of the battle stayed in the only way out, once dead,
because the slot that said so was another's.
"""

from arrival import event_cell, guided
from play import walk_and_talk

ROOKERY = 816
SENT, FALLEN, GIVES_WAY = 3141, 3142, 3143
BELL, NOVICE = 1, 16            # the map's second event, and its 17th
FLYERS = range(2, 16)


def slots(sess):
    n, size = sess.symbol("ROUTE_EV_MAX"), sess.symbol("ROUTE_EV_STRIDE")
    table = sess.console.ram(sess._ram("route_ev"), n * size)
    return [table[k * size] for k in range(n)]


def test_the_bell_falls_with_every_slot_taken_by_a_flyer(core):
    sess = guided(core, "Rookery", ROOKERY)
    sess.until_control()
    walk_and_talk(sess, "right")
    sess.until("the flyers sent", lambda: sess.switch(SENT), 600)
    assert set(slots(sess)) <= set(FLYERS), (
        "not every slot is a flyer's: %s" % slots(sess))
    sess.until("the bell sent", lambda: sess.switch(FALLEN), 600)
    assert event_cell(sess, BELL) == (10, 7), (
        "the bell is on %s" % (event_cell(sess, BELL),))
    # The flyers go on, and no more than one at a time stands for it.
    before = [event_cell(sess, k) for k in FLYERS]
    sess.run(300)
    moved = sum(a != event_cell(sess, k) for a, k in zip(before, FLYERS))
    assert moved >= 8, "only %d of the 14 flyers moved" % moved


def test_who_goes_through_walls_goes_on_without_its_slot(core):
    sess = guided(core, "Rookery", ROOKERY)
    sess.until_control()
    sess.walk_until_blocked("left")
    assert sess.cell() == (9, 9)        # the Novice is in the way until told
    sess.walk_until_blocked("right")
    walk_and_talk(sess, "down")
    sess.until("the Novice told", lambda: sess.switch(GIVES_WAY), 600)
    sess.until_control()
    sess.until("his slot another's", lambda: NOVICE not in slots(sess), 600)
    sess.walk_until_blocked("left")
    assert sess.cell()[0] < 8, "the Novice is in the way"
