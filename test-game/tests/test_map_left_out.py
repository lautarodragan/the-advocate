"""A map the console has no room for is left out, and the rest is built.

The kaleidoscope, map 561, is 66x66 with no two cells alike: more blocks
than a grid's number names, whatever else is done with its tiles. The
converter leaves it out, says so in the cartridge's `degradations.json` —and
`advocate build` at its end—, and compiles the jumps to it as the box of a
missing map: see `test_missing_teleport.py`. The tester's `map-left-out`
jumps there and turns 2831 on.

Until 2026-12-19 such a map stopped the whole build, and this one did, with
`the picture needs more than 1024 distinct tiles`.
"""

import json
import os

from rm2k_snes_harness import MESSAGE_SHOWN, cartridge

from play import playing

KALEIDOSCOPE = 561
AFTER_JUMP = 2831


def test_only_that_map_is_left_out():
    path = os.path.join(cartridge("release").directory, "degradations.json")
    with open(path) as file:
        losses = json.load(file)["losses"]
    out = [loss["map"] for loss in losses if loss["kind"] == "map-left-out"]
    assert out == [KALEIDOSCOPE]


def test_it_says_what_is_in_the_way_and_what_can_be_done():
    path = os.path.join(cartridge("release").directory, "degradations.json")
    with open(path) as file:
        told, = json.load(file)["maps_left_out"]
    assert told["map"] == KALEIDOSCOPE
    assert told["name"].startswith('Map 0561 "')
    assert (told["stats"]["width"], told["stats"]["height"]) == (66, 66)
    assert "different cells" in told["problem"][0]
    # Where the grid could go is what it tried: a byte a cell names 256.
    assert [t["strategy"] for t in told["strategies_tried"]] == [
        "grid-of-two-bytes-a-cell", "grid-in-the-cartridge"]
    assert [t["strategy"] for t in told["strategies_that_do_not_apply"]] == [
        "grid-of-one-byte-a-cell"]
    assert "`561` in `excluded`" in told["ways_out"][-1]["what"]
    assert "--start-map-id 561" in told["see_the_original"]


def test_a_jump_to_it_is_the_box_of_a_missing_map(core):
    sess = playing(core, "map-left-out")
    sess.until("a message composed",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    assert not sess.switch(AFTER_JUMP), "the page went on past an open box"
    sess.press("a")
    sess.until("with control", sess.has_control, 300)
    assert sess.switch(AFTER_JUMP), "the page did not go on past its Teleport"
    assert sess.map_() == 1, "the game left the meadow"
