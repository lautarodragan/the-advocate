"""Still events that animate, alike, sharing a slot: the wings' two marchers.

Two People1 marchers stand on the hero's layer, "Continuous" animation,
their pages with no commands. In RM2k they step in place, and they never
turn toward the hero: `ScheduleForegroundExecution` returns on an empty
list before turning anyone. The two have the same look and speed, so they
show the same column on every frame, and they share one slot —`moves` in
Wally—: the first one uploads its pose for both.

Until 2026-10-16 the event compiler said those empty pages turn, a still
one that turns animates in a slot of its own, and on A Blurred Line's
Paradise Burning, map 148, sixty-one torches did not fit: they stood still.
What is looked at here is that both are drawn from the same tiles, and
that those tiles step while the hero stands still.

It was A Blurred Line's `tests/rpgmaker/test_still_animation_twins.py`, in
the ports, until 2026-11-30: map 148 is one no playthrough reaches.
"""

import pytest

from rm2k_snes_harness import core_name

import sheet
from play import boot, go_to

WINGS = 58
FRAMES = 120


def the_marchers(sess):
    """The two objects of the marchers' row, as (tile, silhouette), left to
    right: they are the only ones on row 4, two cells apart."""
    oam = sess.console.ram(sess.symbol("oam") & 0x1FFFF, 512)
    by_place = {(x, y): image for x, y, image in sheet.drawn_silhouettes(sess)}
    rows = {}
    for k in range(128):
        x, y, tile, attr = oam[k * 4:k * 4 + 4]
        if (x, y) in by_place:
            rows.setdefault(y, []).append((x, tile | ((attr & 1) << 8),
                                           by_place[(x, y)]))
    pairs = [sorted(row) for row in rows.values()
             if len(row) == 2 and abs(row[0][0] - row[1][0]) == 32]
    assert len(pairs) == 1, "the marchers are not two objects on one row"
    return [(tile, image) for _, tile, image in pairs[0]]


def test_the_marchers_step_together_from_one_slot(core):
    if core_name(core) == "bsnes":
        # Its libretro core exposes no VRAM, which is what this reads; A
        # Blurred Line's test ran on snes9x alone too.
        pytest.skip("bsnes's core does not expose the VRAM")
    sess = boot(core)
    go_to(sess, "Wings")
    sess.until("control on the wings",
               lambda: sess.map_() == WINGS and sess.has_control(), 600)
    seen = set()
    for _ in range(FRAMES // 4):
        sess.run(4)
        (tile, pose), (twin_tile, twin_pose) = the_marchers(sess)
        assert tile == twin_tile, (
            "the marchers are drawn from tiles %d and %d: each has a slot"
            % (tile, twin_tile))
        assert pose == twin_pose
        seen.add(tuple(tuple(row) for row in pose))
    assert len(seen) >= 2, (
        "the marchers showed a single pose in %d frames: they stand still"
        % FRAMES)
