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
"""

from arrival import event_cell, guided
from play import walk_and_talk

ROOKERY = 816
SENT, FALLEN = 3141, 3142
BELL = 1                        # the map's second event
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
