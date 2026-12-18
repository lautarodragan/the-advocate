"""The yard's cases, counted from where they land.

The walking, routes and jumps cases came from A Blurred Line's suite, in
the ports, on 2026-11-29, where each was a test page the harness started
the ROM on: its `Teleport` left on the first tick, the rest of its commands
ran on arrival, and the test counted its ticks from the arrival. Here a
case is chosen on the meadow's board, which sets the yard's case variable
and goes there; the yard's director, an autostart event with a page per
case, runs the rest —on the yard, so that what they name, its events and
the graphics a route changes to, is the yard's for the converter—.

The ticks are counted from the turn the fade ends on. Measured against A
Blurred Line's harness on 2026-11-29, a route on the hero is on the same
pixel on the same tick both ways, so the ticks those tests chose —to land
halfway through a step, or on a pose— still mean the same.
"""

from play import boot, go_to, playing

# The yard, map 29: where the walking cases walk.
YARD = 29

# What a jump counts down from, and how much it takes off a frame at each
# of RM2k's six speeds: `Game_Character::Jump`'s numbers, which the ROM has
# in `jump_per_speed`; written here apart, as the tests' oracle.
JUMP_STEP = 256
JUMP_PER_SPEED = (8, 12, 16, 24, 32, 64)


def ticks_in_the_air(s):
    """`ceil(256 / s) - 1`: the first decrement falls on the frame that sets
    the jump up, and the landing frame is already at zero."""
    return -(-JUMP_STEP // s) - 1


def arrived(core, name, where=YARD, **options):
    """The tester's case `name`, chosen, and its `Teleport` to map `where`
    arrived: the session's `tick` is zero on the turn the fade ends."""
    sess = playing(core, name, **options)
    sess.until("leaving the meadow", lambda: sess.map_() == where, 600)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600)
    sess.tick = 0
    return sess


def guided(core, label, where, seen=False, **options):
    """A game booted and the guide's teleport `label` taken to map
    `where`: the session's `tick` is zero on the turn the fade ends, as
    `arrived` counts a case's. `seen`, if the screen is looked at there."""
    sess = boot(core, **options)
    go_to(sess, label)
    sess.until("on map %d" % where, lambda: sess.map_() == where, 600)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600, seen=seen)
    sess.tick = 0
    return sess


def at(sess, tick, holding=()):
    """Runs to `tick` ticks after the arrival."""
    assert tick >= sess.tick, "tick %d is already past: %d" % (tick, sess.tick)
    if tick > sess.tick:
        sess.run(tick - sess.tick, holding)
    return sess


def hero_speed(sess):
    """The hero's RM2k speed, from 1 to 6, in far RAM."""
    return sess.console.ram(sess.symbol("FAR_HERO_SPEED"), 1)[0]


def event_cell(sess, index):
    """The cell where the ROM has event `index` of its table now: from zero,
    in the order of the map's ids."""
    return sess.event(index)
