"""How long a `Wait` plus a `Teleport` lasts, against RPG_RT.

The tester's `laps` turns on the window's runner, map 32: an autostart page
that sends the hero twelve steps right with a `MoveEvent` that does not
wait, `Wait 15`, counts the lap and teleports to the same map and cell,
four times. The route lasts longer than the wait, so every lap is cut by
the jump. Four marks per lap: **S**, the hero's first step; **F**, the first
darker frame of the fade; **J**, the first back at full brightness.

**How RPG_RT was measured**, on 2026-11-30, by Mulita: the 2015 RPG_RT
(`RPG_RT_2015.exe`, the one Wine runs) under Wine with a virtual desktop
of 640x480, on a copy of the test game made with `advocate export` from
`src/` with two changes —the party starts on the window at (2, 10) and the
runner's page has no condition, so the laps start from New Game—, and with
the database's lists filled to be contiguous, without which RPG_RT stops
with "Invalid Common Event was specified" (the test game's lists have
gaps). The desktop was recorded with ffmpeg's `x11grab` at 60 frames per
second, and per frame the mean brightness and whether any pixel changed:
S the first changed frame at the map's brightness, F the first darker one,
J the first back at it, and the hero's frames those that changed from S to
F. Two recordings, the same in every lap of both:

    from the first step to F     89
    the fade, from F to J        67
    from J to the first step     2
    the whole lap, S to S        158
    the frames the hero moved    90

The ROM is read through the RAM and counted in **ticks**: in hardware
frames the console's fade is longer by what the map load takes inside the
black, three frames on the window —see the draft
`a-teleport-s-fade-lasts-the-map-load-longer-than-rpg-rt-s` in
the-advocate-work—. A Blurred Line measured the same against its own scene,
the run to work of its map 16, until this moved here on 2026-11-30
(`tests/rpgmaker/test_teleport_against_rm2k.py` in the ports, and
`tasks/teleport-takes-three-frames-too-many.md` in the-advocate-work).
"""

import pytest

from play import playing

WINDOW = 32
TICKS = 900                     # four laps and the arrival, with headroom

# What was measured in RPG_RT.
FROM_STEP_TO_FADE = 89
THE_FADE = 67
FROM_FADE_TO_STEP = 2
THE_LAP = 158
STEPS_OF_A_LAP = 90


@pytest.fixture(scope="module")
def laps():
    """Per lap, (S, F, J, ticks the hero moved): S the first tick with the
    hero somewhere else, F the first with brightness under the maximum and J
    the first that recovers it. The arrival from the meadow is not a lap: its
    fade ends before the first step."""
    from rm2k_snes_harness import retro
    sess = playing(retro.CORE, "laps")
    sess.until("on the window", lambda: sess.map_() == WINDOW, 600)
    before = None
    marks = []
    s = f = None
    steps = 0
    for _ in range(TICKS):
        sess.run(1)
        tick = sess.word("ticks")
        now = (sess.word("hero_x"), sess.word("hero_y"),
               sess.byte("brightness"), sess.byte("fade"))
        if before is not None:
            # A step is from a tick that started without a fade: the one that
            # loads the map also moves the hero, to the arrival cell.
            if now[:2] != before[:2] and not before[3]:
                if s is None:
                    s = tick
                steps += 1
            if s is not None and f is None and now[2] < before[2]:
                f = tick
            if f is not None and now[2] == 15 and before[2] < 15:
                marks.append((s, f, tick, steps))
                s = f = None
                steps = 0
        before = now
    assert len(marks) >= 4, (
        "there should be four laps with their fade in %d ticks, and there are "
        "%d: %s" % (TICKS, len(marks), marks))
    return marks


def test_from_the_first_step_to_the_fade(laps):
    """The first dark tick is the jump's, 90 after the wait's start."""
    for i, (s, f, _j, _p) in enumerate(laps):
        assert f - s == FROM_STEP_TO_FADE, (
            "lap %d: from the first step (%d) to the first tick of the fade "
            "(%d) there are %d, and in RPG_RT %d" % (i + 1, s, f, f - s,
                                                    FROM_STEP_TO_FADE))


def test_the_fade(laps):
    for i, (_s, f, j, _p) in enumerate(laps):
        assert j - f == THE_FADE, (
            "lap %d: the fade goes from %d to %d, %d ticks, and in RPG_RT "
            "%d" % (i + 1, f, j, j - f, THE_FADE))


def test_from_the_fade_to_the_step_and_back(laps):
    for i in range(len(laps) - 1):
        s, _f, j, _p = laps[i]
        s2 = laps[i + 1][0]
        assert (s2 - j, s2 - s) == (FROM_FADE_TO_STEP, THE_LAP), (
            "lap %d: from the end of the fade to the next step %d, and the "
            "lap %d; in RPG_RT %d and %d" % (i + 1, s2 - j, s2 - s,
                                             FROM_FADE_TO_STEP, THE_LAP))


def test_the_route_is_cut_by_the_jump(laps):
    """The route lasts longer than the wait: the hero walks up to the tick
    of the jump, included, and is cut there."""
    for i, (_s, _f, _j, steps) in enumerate(laps):
        assert steps == STEPS_OF_A_LAP, (
            "on lap %d the hero moves %d ticks before the cut, and in RPG_RT "
            "it moves %d frames" % (i + 1, steps, STEPS_OF_A_LAP))
