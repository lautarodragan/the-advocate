"""`ChangeScreenTransitions` before a `Teleport`: the mosaic, the zoom that
the console does as the fade, and the cut and "none" to erase and to show.

The cases, from the tester's "Commands", wait half a second on the meadow,
choose the transitions and teleport to the workshop, map 24:

    transition-mosaic      the mosaic (17) both ways
    transition-zoom        the zoom (16) both ways, which the console does
                           as the plain fade: taro's, 2026-09-26
    transition-cut         the cut (19) to erase
    transition-none        "none" (20) to erase, which is the cut
    transition-show-cut    the cut to show
    transition-show-none   "none" to show

The mosaic and the fade are looked at halfway down each ramp, where they
differ; the cut by the ROM's RAM —`fade`, `brightness`, `fade_kind`—
against the fade's whole ramp. See the book's divergence "The teleport
transitions". They came from A Blurred Line's suite, in the ports, on
2026-11-29, where they jumped from its map 2 to its map 5, and
`test_cores.py` ran the mosaic and the zoom in both cores, which every test
here does.
"""

import pytest

from rm2k_snes_harness import golden

from play import playing

WORKSHOP = 24


def jumping(core, case):
    """The case chosen, and the session on the first tick of the jump's
    fade."""
    sess = playing(core, case)
    sess.until("the jump's fade", lambda: sess.byte("fade"), 300)
    sess.tick = 0
    return sess


def ramp(core, case):
    """From the jump: the ticks the brightness takes to reach zero, the tick
    the map's load starts, and the ticks from the load to the fade's end with
    full brightness.

    The load's start and not its end: a load inside a fade that goes on black
    after it counts each frame it takes as one of those black ticks —see
    `LOAD_POLL` in the runtime's `enter_map.s`—, so the tick `fade_kind` is
    cleared on is later by as many frames as the load took. `map_current`
    changes as the load starts."""
    sess = jumping(core, case)
    black = loaded = None
    for _ in range(200):
        if black is None and sess.byte("brightness") == 0:
            black = sess.tick
        if loaded is None and sess.map_() == WORKSHOP:
            loaded = sess.tick
        if loaded is not None and not sess.byte("fade") \
                and sess.byte("brightness") == 15:
            return black, loaded, sess.tick - loaded
        sess.advance()
    raise AssertionError("%s: the fade did not end" % case)


@pytest.mark.parametrize("case", ("transition-mosaic", "transition-zoom"))
def test_halfway_down_and_up(core, case):
    black, loaded, up = ramp(core, case)
    assert black > 10 and up > 10, (
        "%s: the ramps took %d ticks down and %d up" % (case, black, up))
    # Halfway is the brightness at the middle of its sixteen steps.
    sess = jumping(core, case)
    sess.until("halfway down", lambda: sess.byte("brightness") <= 8, 200,
               seen=True)
    golden("%s-erasing" % case, sess.image(), core)
    sess.until("the map loaded", lambda: not sess.byte("fade_kind"), 200)
    sess.until("halfway up", lambda: sess.byte("brightness") >= 7, 200,
               seen=True)
    golden("%s-showing" % case, sess.image(), core)


@pytest.mark.parametrize("case", ("transition-cut", "transition-none"))
def test_erasing_with_the_cut(core, case):
    """Black on the jump's tick, and the map loaded on the next: the load
    is `fade_tick`'s, at the start of the next round."""
    black, loaded, _ = ramp(core, case)
    assert (black, loaded) == (0, 1), (
        "%s: black at %s and loaded at %s" % (case, black, loaded))
    fade, _, _ = ramp(core, "transition-zoom")
    assert fade > 10, "the fade of the same jump took %d ticks: this looks at nothing" % fade


@pytest.mark.parametrize("case", ("transition-show-cut", "transition-show-none"))
def test_showing_with_the_cut(core, case):
    """The fade over, at full brightness, on the load's tick: RM2k's
    `TransitionCutIn`, one frame, and "none", zero."""
    _, loaded, up = ramp(core, case)
    assert up == 0, "%s: the fade ended %d ticks after the load" % (case, up)
    sess = jumping(core, case)
    sess.run(loaded + 1)
    assert sess.map_() == WORKSHOP
    golden("%s-%d" % (case, loaded + 1), sess.image(), core)
