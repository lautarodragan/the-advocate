"""How far a panorama scrolled on its own travels in the saved game.

RM2k saves the parallax's position —`SaveMapInfo::position_x` and `_y`,
easyrpg's `Game_Map::Parallax`— and a loaded game shows it where it was,
not at zero, which is where a map's panorama starts. The ROM saves
`PANO_AX` with the rest, in the order `save_table` says, and the load
keeps it in a map that shows its panorama (`PANO_KEEP` in the runtime's
`pano.s`).

The observatory, map 53: a slab of grass in the night sky, `Stars`,
scrolling on its own on both axes, with a save point in its middle. The
guide lands the hero below it. The sky scrolls a while, the game is
saved there, and Continue from the title loads it.

In snes9x alone: bsnes keeps the SRAM from one console to the next and
does not let it be cleared, as `test_save.py` says.

A Blurred Line's `test_panorama_golden.py`'s
`test_save_and_load_in_a_map_with_a_panorama`, in the ports, until
2026-11-30, where a test page opened the save screen on map 5 and the
harness then moved the hero to map 255, under the bridge, from outside.
"""

import os

import pytest
from PIL import Image

from rm2k_snes_harness import core_name, golden

from battle import in_the_rom
from play import boot, forget_saves, go_to, load, save_at_the_save_point

OBSERVATORY = 53
LANDING = (10, 8)
# The panorama's size, which its position wraps around, in 1/32 pixel.
WRAP = tuple(32 * n for n in Image.open(os.path.join(
    os.path.dirname(__file__), "..", "Panorama", "Stars.png")).size)
# How long the sky scrolls before saving, in ticks.
SCROLLED = 300


def position(sess):
    """How far the panorama scrolled on its own, per axis, in 1/32 of a
    pixel: `PANO_AX`."""
    raw = sess.console.ram(sess.symbol("PANO_AX") & 0xFFFF, 4)
    return raw[0] | (raw[1] << 8), raw[2] | (raw[3] << 8)


def saved_position(sess, slot=0):
    """`PANO_AX` as slot `slot` keeps it: `save_table`, read from the ROM,
    walked line by line —an address and a length— up to its line."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(sess.symbol("save_table"))
    wanted = sess.symbol("PANO_AX") & 0xFFFF
    offset = 0
    while True:
        address = rom[at] | (rom[at + 1] << 8)
        length = rom[at + 2] | (rom[at + 3] << 8)
        assert length, "`save_table` has no line for PANO_AX"
        if address == wanted:
            break
        offset += length
        at += 4
    where = (sess.symbol("SRAM_DATA") - sess.symbol("SRAM_WINDOW")
             + slot * sess.symbol("SRAM_STRIDE") + offset)
    raw = sess.console.sram(where, 4)
    return raw[0] | (raw[1] << 8), raw[2] | (raw[3] << 8)


def apart(a, b, wrap):
    far = (a - b) % wrap
    return min(far, wrap - far)


def test_the_panorama_comes_back_where_it_was_saved(core):
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = boot(core)
    try:
        go_to(sess, "Observatory")
        sess.until("control in the observatory",
                   lambda: sess.map_() == OBSERVATORY and sess.has_control(), 600)
        assert sess.cell() == LANDING, sess.cell()
        start = position(sess)
        sess.run(SCROLLED)
        before = position(sess)
        moved = [apart(b, s, w) for b, s, w in zip(before, start, WRAP)]
        assert all(moved), "the sky did not scroll on both axes: %s to %s" % (start, before)
        save_at_the_save_point(sess, 0)
        saved = saved_position(sess)
        assert saved != (0, 0), "the saved game stored the panorama at zero"
        assert all(apart(s, b, w) < m for s, b, w, m in zip(saved, before, WRAP, moved)), (
            "the panorama was at %s before saving and the save holds %s"
            % (before, saved))
        load(sess, 0)
        assert sess.map_() == OBSERVATORY
        loaded = position(sess)
        # What the fade in and the first ticks after the load scroll keeps it
        # a little ahead of what was saved; loaded at zero, as on entering a
        # map, it would be as far as it scrolled before saving.
        for axis in (0, 1):
            assert apart(loaded[axis], saved[axis], WRAP[axis]) < moved[axis] // 2, (
                "loaded, the panorama is at %s, and it was saved at %s, %s "
                "from where the map starts it" % (loaded, saved, moved))
        golden("panorama-loaded", sess.image(), core)
    finally:
        forget_saves(sess)
