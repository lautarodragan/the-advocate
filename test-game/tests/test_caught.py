"""Who is caught can walk away, on the playground, map 800.

A page whose own route takes a step toward the hero, over and over, bumps
into him once it is beside him, and its trigger is the event's touch: it
fires on each bump. In RPG_RT a bump that fires puts the event's stop
counter back to zero —`Game_Event::CheckCollisonOnMoveFailure`, whose
comment says always—, so it waits its frequency again before the next, and
on those frames nothing is starting and the pad moves the hero. The ROM
bumped on every frame, and with its page about to start on every frame he
was held for as long as the page wanted: Ib's lady in blue, map 31, took all
five petals of whoever let her catch them once. A page that walks by a
movement type already waited.

The catcher starts four cells to his right, at frequency 7, which is four
frames of wait, and its page counts in variable 2650.
"""

from arrival import event_cell, guided

PLAYGROUND, CATCHER = 800, 0
CAUGHT = 2650
# What the stop counter of frequency 7 counts to: `1 << (9 - 7)`.
WAIT = 4
A_WHILE = 60


def test_the_hero_walks_away_from_who_caught_him(core):
    sess = guided(core, "Playground", PLAYGROUND)
    sess.until("caught", lambda: sess.variable(CAUGHT), 300)
    here = sess.word("tile_x"), sess.word("tile_y")
    assert event_cell(sess, CATCHER)[1] == here[1], "it came from elsewhere"
    # Held still by nobody: each bump is a wait after the one before.
    before = sess.variable(CAUGHT)
    sess.run(A_WHILE)
    bumps = sess.variable(CAUGHT) - before
    assert 1 < bumps <= A_WHILE // WAIT, "%d bumps in %d ticks" % (bumps, A_WHILE)
    sess.run(20, ("left",))
    assert sess.word("tile_x") < here[0], "the hero did not walk away"
