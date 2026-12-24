"""The maps whose pages a test needs carried: that their bytecode is in the
WRAM.

A page that goes on after its `Teleport` is carried to the new map —
`code_carry_before` and `code_carry_after`, in the runtime's
`decompress.s`— only when its map's bytecode was decompressed into the
WRAM. One past `LZ2_CAP_CODE`, or past what its grid leaves, runs from the
cartridge —`code_in_rom` in rm2k-snes-mapdata's `record.rs`—, where it does
not move, and nothing is carried: a test of what is carried then looks at
something else, and most would stay green.

So such a test starts from a small map, and says which with `from_wram`
before it plays. **Never from the meadow**: its bytecode is the tester's,
which grows with every case, and may be on either side.
"""

import os

from rm2k_snes_harness import cartridge

# Grass in the middle of nothing, with one event a page for each test that
# starts here.
ISLET = 190


def from_wram(map_id):
    """Fails, saying which map and by how many bytes, if `map_id`'s bytecode
    runs from the cartridge."""
    built = cartridge()
    raw = os.path.join(built.directory, "raw",
                       "%d.map_code.bin" % built.maps.index(map_id))
    if os.path.getsize(raw):
        return
    with open(os.path.join(built.directory, "converter.log")) as file:
        why = [line.strip() for line in file
               if line.startswith("map %d: its bytecode" % map_id)]
    raise AssertionError(
        "this test needs map %d's bytecode in the WRAM, for its page to be "
        "carried over a Teleport: %s. Its events have to shrink, or the test "
        "to start from another map" % (map_id, why[0] if why else
                                       "it has none, or the log does not say why"))
