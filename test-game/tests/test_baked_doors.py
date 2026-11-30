"""A door between two maps whose still events are drawn into the background:
the chapel, map 57, and the cloister, 56, each with the mill's switch panel
drawn into its background and a door to the other.

They were A Blurred Line's, in the ports, until 2026-11-30, from test
pages: `test_door_30_28` of `tests/rpgmaker/test_walk_golden.py`, a door
walked onto with the pad on a map no playthrough reaches, and
`tests/rpgmaker/test_grid_top.py`, Lashe City's maps 8 and 9, the second
of which no playthrough reaches either.

* **The door, walked.** From the chapel's landing the pad is held down
  until the map changes: three cells, the door, its fade, and the hero on
  the cloister at the cell the door says, facing where it says. What is compared is the whole
  screen after crossing: tiles, upper layer, the panel drawn into the
  background, the hero. The map is loaded inside the black, which does not
  run the clock.
* **Each map's cells are its own.** What the events drawn into the
  background show lives in the map's grid, and the runs of tilemap words
  that rewrite it live at the top of bank $7F's upper half, `GRID_TOP`,
  beside the inn's gold window —see `GRID_TOP` in the runtime's
  `far_ram.s`—. On each arrival every such event's grid cell holds the
  block of the pose it shows now (`POSED_LAST`), which is what a map that
  kept the other one's would get wrong. The chapel's panel is turned on
  before leaving, so the way back finds it on and the cloister's off.
"""

from rm2k_snes_harness import golden

from play import boot, go_to, step
from text_block import in_the_rom

CLOISTER, CHAPEL = 56, 57
CHAPEL_LANDING = (10, 7)
# Where the chapel's door leaves the hero on the cloister, facing right, and
# where the cloister's door leaves them on the chapel, facing up.
INTO_THE_CLOISTER = (15, 11)
INTO_THE_CHAPEL = (10, 9)
# Each map's panel switch.
PANEL_56, PANEL_57 = 1911, 1912
# Ticks after the arrival, the screen settled.
SETTLED = 30


def at_the_chapel(core):
    sess = boot(core)
    go_to(sess, "Chapel")
    sess.until("control on the chapel",
               lambda: sess.map_() == CHAPEL and sess.has_control(), 600)
    assert sess.cell() == CHAPEL_LANDING
    return sess


def through_the_door(sess, direction, where, cell):
    """Holds `direction` until the hero is on map `where`, and lets go: a
    pad still held there would walk on. Then until they have control."""
    for _ in range(300):
        sess.advance(direction)
        if sess.map_() == where:
            break
    else:
        raise AssertionError("walking %s the hero never left map %d"
                             % (direction, sess.map_()))
    sess.until("control on map %d" % where, sess.has_control, 300)
    assert sess.cell() == cell, (
        "the door leaves the hero at %s, and they are at %s" % (cell, sess.cell()))


def _posed_record(sess):
    """The loaded map's record in `posed_table`, read from the cartridge, as
    [(grid address, none block, [block per key])]. See `posed.rs` in
    rm2k-snes-mapdata."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    k = in_the_rom(sess.symbol("posed_table"))
    index = sess.word("map_current")
    while True:
        number = rom[k] | (rom[k + 1] << 8)
        assert number != 0xFFFF, (
            "map %d has no events drawn into its background" % sess.map_())
        if number == index:
            break
        k += 5
    record = rom[k + 2] | (rom[k + 3] << 8) | (rom[k + 4] << 16)
    r = in_the_rom(record)
    out = []
    for n in range(rom[r]):
        e = r + 1 + n * sess.symbol("POSED_STRIDE")
        grid = rom[e] | (rom[e + 1] << 8) | (rom[e + 2] << 16)
        none = rom[e + 7] | (rom[e + 8] << 8)
        start = rom[e + 9] | (rom[e + 10] << 8)
        blocks = [rom[r + start + 2 * j] | (rom[r + start + 2 * j + 1] << 8)
                  for j in range(12 * 8)]
        out.append((grid, none, blocks))
    return out


def cells_wrong(sess):
    """The events drawn into the background whose grid cell does not hold
    the block of what they show now, as text."""
    events = _posed_record(sess)
    keys = sess.console.ram(sess.symbol("POSED_LAST") & 0x1FFFF, len(events))
    narrow = sess.word("cell_bytes") == 1
    wrong = []
    for n, ((grid, none, blocks), key) in enumerate(zip(events, keys)):
        expected = none if key == 0xFF else blocks[key]
        b = sess.console.ram(grid & 0x1FFFF, 2)
        seen = b[0] if narrow else b[0] | (b[1] << 8)
        if narrow:
            expected &= 0xFF
        if seen != expected:
            wrong.append("event %d (key %d): the cell holds %d and not %d"
                         % (n, key, seen, expected))
    return wrong


def test_the_door_walked_down_lands_on_the_cloister(core):
    sess = at_the_chapel(core)
    through_the_door(sess, "down", CLOISTER, INTO_THE_CLOISTER)
    assert sess.byte("hero_dir") == sess.symbol("DIR_RIGHT")
    sess.run(SETTLED)
    golden("chapel-door", sess.image(), core)


def test_between_two_baked_maps_each_keeps_its_own(core):
    sess = at_the_chapel(core)
    assert not cells_wrong(sess), "the chapel: %s" % "; ".join(cells_wrong(sess))
    # The chapel's panel, up at (6, 3): four left, three up, and A.
    step(sess, "left", 4)
    step(sess, "up", 3)
    for _ in range(6):
        sess.press("a")
        if sess.switch(PANEL_57):
            break
    assert sess.switch(PANEL_57), "A on the chapel's panel did not turn it on"
    sess.until("control", sess.has_control, 300)
    step(sess, "down", 3)
    step(sess, "right", 4)
    through_the_door(sess, "down", CLOISTER, INTO_THE_CLOISTER)
    assert not sess.switch(PANEL_56)
    wrong = cells_wrong(sess)
    assert not wrong, "the cloister: %s" % "; ".join(wrong)
    through_the_door(sess, "right", CHAPEL, INTO_THE_CHAPEL)
    wrong = cells_wrong(sess)
    assert not wrong, "the chapel again: %s" % "; ".join(wrong)
    sess.run(2)
    golden("chapel-panel-on", sess.image(), core)
