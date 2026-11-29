"""The grid of a big map: one that goes one byte a cell, past the first
32 KB, and one that does not fit in WRAM at all.

The grid lives in WRAM, the upper halves of banks $7E and $7F, 64 KB. Until
2026-10-17 a cell was two bytes, so a map past 32,768 cells did not fit and
stopped the build: Zounds' dream, map 30, is 200x200, and the game had it
left out by hand —see `tasks/a-200x200-map-does-not-fit-the-cell-stream.md`
in the-advocate-work—. Now a map with at most 256 blocks goes one byte a
cell, and one that fits neither way keeps its grid in the cartridge —see
`rom_grid.s`—; until 2026-11-29 that one was left out with a warning.

The plain, map 6, is 200x200 and has three blocks: its grid is 40,000
bytes, and cell 32,768, (168, 163), is the first in $7F's half. Case
`big-narrow-map` leaves the hero at (100, 158); the test walks down across
rows 163 and 164 to the bush at (100, 170), and then right along row 163
across x 168 to the bush at (175, 163). Each walk ends on a golden.

The vast, map 7, is 330x200: 66,000 cells, past even one byte a cell, so
its grid stays in the cartridge, one byte a cell, from the start of a bank;
cell 65,536, (196, 198), is the first in the next bank. Case `vast-map`
leaves the hero at (196, 190); the test walks down across rows 197 and 198
to the map's border, left along row 198 across x 196 to the bush at (186,
198), right across it again to the bush at (205, 198), and up from (204,
198) across rows 198 and 197 to the bush at (204, 186): every way a
pointer crosses a bank, forwards and back. Three of the walks end on a
golden. It is Vampires Dawn's world in small: see
`tasks/vampires-dawn-s-world-grid-does-not-fit-in-wram.md` in
the-advocate-work.

Seen red with the tools before the change: the build stopped at the plain,
"a stream of map_cells is 47232 bytes and 32768 fit in WRAM"; and the vast
was left out, which `test_a_map_too_big_for_wram_keeps_its_grid_in_the_cartridge`
sees as a map not in the cartridge.
"""

from rm2k_snes_harness import golden

from play import playing

PLAIN, VAST = 6, 7


def test_a_200x200_map_walks_across_the_two_halves_of_its_grid(core):
    sess = playing(core, "big-narrow-map")
    sess.until("on map %d with control" % PLAIN,
               lambda: sess.map_() == PLAIN and sess.has_control(), 600)
    assert sess.word("cell_bytes") == 1, "the plain's grid is not one byte a cell"
    assert sess.cell() == (100, 158), "the hero is at %s" % (sess.cell(),)
    # Down, across the rows where the grid changes bank, to the bush.
    assert sess.walk_until_blocked("down", 300) == (100, 169)
    golden("plain-down", sess.image(), core)
    # Up to row 163, and right across (168, 163) to the other bush.
    for _ in range(200):
        if sess.cell()[1] <= 163:
            break
        sess.advance("up")
    sess.until("standing on row 163",
               lambda: sess.word("hero_y") == 163 * 16, 60)
    assert sess.walk_until_blocked("right", 1500) == (174, 163)
    golden("plain-right", sess.image(), core)


def test_a_map_too_big_for_wram_keeps_its_grid_in_the_cartridge(core):
    sess = playing(core, "vast-map")
    assert VAST in sess.cartridge.maps, "the vast is not in the cartridge"
    sess.until("on map %d with control" % VAST,
               lambda: sess.map_() == VAST and sess.has_control(), 600)
    assert sess.word("grid_linear") == 0xFFFF, "the vast's grid is not in the cartridge"
    assert sess.word("cell_bytes") == 1, "the vast's grid is not one byte a cell"
    base = sess.symbol("rom_grid_0")
    low, high, bank = sess.console.ram(sess._ram("grid_base"), 3)
    assert low | high << 8 | bank << 16 == base, "the vast's grid is not where the record says"
    assert base & 0xFFFF == 0, "the vast's grid does not start a bank: %06X" % base
    assert sess.cell() == (196, 190), "the hero is at %s" % (sess.cell(),)
    # Down, across the rows where the grid changes bank, to the border.
    assert sess.walk_until_blocked("down", 300) == (196, 198)
    golden("vast-down", sess.image(), core)
    # Left across (196, 198), back into the first bank, and right again.
    assert sess.walk_until_blocked("left", 600) == (187, 198)
    assert sess.walk_until_blocked("right", 600) == (204, 198)
    golden("vast-right", sess.image(), core)
    # And up, from the second bank into the first.
    assert sess.walk_until_blocked("up", 600) == (204, 187)
    golden("vast-up", sess.image(), core)
