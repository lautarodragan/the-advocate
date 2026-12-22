"""Events drawn with a ChipSet tile go as up to four 8x8 objects, and take no
slot.

A 16x16 tile drawn as a character was a 32x32 object, three quarters of it
transparent: four slivers on each of its lines where two do, and a row's
pieces reaching up into the row above, whose lines got both rows'. The
Longing Ribbon's gates, two rows of six such events, asked a line for 56
slivers of the 34 the PPU draws, and the heroine walking through them lost
her head. Since 2026-12-20 each quarter of the tile that draws something is
an 8x8 object, out of the four tiles its look has once in the sprite bank:
see `tiled_rows.s` and Wally's `tiled.rs`.

The wicket, map 660: a gate of twelve such events, a lintel whose ends each
leave a quarter empty over a fence, which its keeper slides open, three cells
to each side, before walking the hero down into the gap, on the lintel's row.

* Every tick from the arrival until the hero has control, the OAM the ROM
  leaves is counted with `ppu_objects`: no line goes over. As 32x32 objects
  each line of the lintel had all twelve, 48 slivers.
* The gate is 44 8x8 objects, closed and open: one per quarter that draws.
* Closed and open, against their goldens.
"""

from rm2k_snes_harness import golden

import ppu_objects
from arrival import guided
from test_debug_screen import obsel

WICKET = 660
OPEN = 2930
# The lintel's ends leave a quarter each: 4 + 4 + 3 + 3 + 3 + 3, and six
# whole pieces of fence.
QUARTERS = 20 + 24
# Before its keeper starts: he waits two seconds.
CLOSED_AT = 40


def counted(sess):
    """The objects the OAM the ROM left in its shadow puts on screen, and
    what the PPU makes of them line by line."""
    oam = sess.console.ram(sess.symbol("oam"), 512)
    high = sess.console.ram(sess.symbol("oam_high"), 32)
    used = sess.byte("oam_slot")
    objects = ppu_objects.objects(oam, high, obsel(sess, WICKET))
    return objects[:used], ppu_objects.per_line(objects)


def small(objects):
    """The 8x8 objects on screen: this map leaves three below it, at line
    248, which are not the gate's."""
    return sum(1 for _, _, y, width, _ in objects if width == 8 and y < 224)


def test_a_gate_of_tiles_slides_open_within_every_line(core):
    sess = guided(core, "Wicket", WICKET)
    over = []
    while sess.tick < CLOSED_AT:
        sess.advance(draw=sess.tick + 1 == CLOSED_AT)
        objects, lines = counted(sess)
        over += [(sess.tick, line) for line, *_ in ppu_objects.over(lines)]
    assert not over, "closed, lines over the PPU's limits, (tick, line): %s" % over[:8]
    assert small(objects) == QUARTERS
    golden("wicket-closed", sess.image(), core)
    limit = sess.tick + 600
    while not (sess.switch(OPEN) and sess.has_control()):
        assert sess.tick < limit, "the keeper did not open the gate"
        sess.advance()
        objects, lines = counted(sess)
        over += [(sess.tick, line) for line, *_ in ppu_objects.over(lines)]
    assert not over, "opening, lines over the PPU's limits, (tick, line): %s" % over[:8]
    assert small(objects) == QUARTERS
    assert sess.cell() == (10, 6), "the hero is not in the gap: %s" % (sess.cell(),)
    sess.run(2)
    golden("wicket-open", sess.image(), core)
