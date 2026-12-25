"""A map whose ground draws more distinct tiles than a tilemap entry names.

The attic, map 563, has every lower tile of its ChipSet and the upper ones
the hero walks over on one floor after another: more than 1,024 distinct 8x8
tiles, the most the ten bits of a tilemap entry number. Such a map converts
in no way at all, so there is nothing to weigh against the VRAM layouts:
until 2026-12-25 it was left out, as the kaleidoscope is —see
`test_map_left_out.py`—. Now its tiles most like each other are fused first
until it converts, and then, as any map whose ground is over, from the start
to what its layout holds —`fused_first` in Wally's `layers.rs`—.
"""

import json
import os

from rm2k_snes_harness import cartridge, golden

from arrival import at, guided
from play import step

ATTIC = 563
SETTLED = 10


def test_the_attic_is_there_with_its_tiles_fused(core):
    sess = guided(core, "Attic", ATTIC)
    at(sess, SETTLED)
    golden("attic", sess.image().convert("RGB"), core)
    # Another screen of it, down and to the right.
    step(sess, "right", 8)
    step(sess, "down", 4)
    sess.run(SETTLED)
    golden("attic-corner", sess.image().convert("RGB"), core)


def test_the_build_says_how_many_were_fused():
    with open(os.path.join(cartridge("release").directory, "degradations.json")) as file:
        losses = json.load(file)["losses"]
    mine = [loss for loss in losses if loss.get("map") == ATTIC]
    assert not [loss for loss in mine if loss["kind"] == "map-left-out"], mine
    fused = [loss["text"] for loss in mine if loss["kind"] == "background-tiles-fused"]
    assert len(fused) == 1 and "distinct background tiles were fused" in fused[0], mine
    assert "the layouts leave" in fused[0], (
        "fused to what an entry names, and not to what its layout holds: %s" % fused[0])
