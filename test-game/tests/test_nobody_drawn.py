"""A map with nobody to draw does not wipe the VRAM.

Loading a map uploads by DMA what its record says —how many sprite tiles,
how many colours—, and a DMA of zero bytes **is not nothing: it is one of
65536**. So a map where nobody is drawn —a party led by someone with no
picture, and no event with one— uploaded 64 KB of the LZ2 buffer over the
whole VRAM, and the screen ended up in stripes: Vampires Dawn's intro, on
2026-10-11. See `load_sprite` in the runtime's `load_graphics.s`.

In `release` that map cannot happen: who can lead is the whole cartridge's
question, and every leader the game has but one has a picture. So the
`nobody` cartridge is that game: it starts on the clearing, which has no
events, led by Nobody, actor 14, whose CharSet has not one opaque pixel,
and nothing in it changes the party. Its map record has no sprite tiles,
which is what the test checks first.

It was A Blurred Line's `tests/rpgmaker/test_dma_from_zero.py`, in the
ports, until 2026-11-30: a copy of its `release` with map 94's sprite
count zeroed in the record, on a map no playthrough reaches.
"""

from rm2k_snes_harness import Session, golden

from text_block import in_the_rom

CARTRIDGE = "nobody"
CLEARING = 4


def test_a_map_with_nobody_to_draw_keeps_its_vram(core):
    sess = Session(core, on=CARTRIDGE)
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    record = in_the_rom(sess.symbol("map_table")
                        + sess.cartridge.maps.index(CLEARING)
                        * sess.symbol("MAP_STRIDE"))
    field = record + sess.symbol("M_SPRITE_TILES")
    assert rom[field] | rom[field + 1] << 8 == 0, (
        "the clearing has sprite tiles in %s: the test does not look at "
        "what it says" % CARTRIDGE)
    sess.until("control on the clearing",
               lambda: sess.map_() == CLEARING and sess.has_control(), 600)
    sess.run(30)
    golden("nobody-drawn", sess.image(), core)
