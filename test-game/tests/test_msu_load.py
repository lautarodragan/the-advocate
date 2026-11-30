"""What travels in the `.msu` arrives in the VRAM and the WRAM, after
loading each map, byte for byte as the converter says it has to be.

A game whose ROM is not enough carries in the `.msu` the streams that do
not fit —`[rom] msu = "required"`; see `pack_with_msu` in
rm2k-snes-cartridge—, and the ROM decompresses them reading the MSU-1's
data port: `lz2_msu` in runtime/decompress.s. `test-msu` carries all of
them there —`--msu-everything`, see `advocate.toml`— and goes through each
of its maps: what is left has to be what the converter left uncompressed
beside the cartridge, in `raw/` —see `write_raw`—, and not anything that
comes out of a ROM.

It is looked at right after the load, in the first frame in which
`fade_kind` went back to zero: the fade freezes the game, so until it ends
nobody tramples what went up. Two things do change, and are looked at on
their own: the ChipSet's animated run, which `anim_load` overwrites with
the drawing the clock calls for —it has to be one of the block's—, and the
hero's pose. It also runs in bsnes, which powers on with the WRAM full of
garbage: a decompressor that read something uninitialised would give
something else there. That core does not expose the VRAM through libretro,
so there what was left in the WRAM is looked at.

Until 2026-11-29 it was the `.msu` half of A Blurred Line's
`test_decompressed_load.py`, in the ports, which keeps the other —the same
over its `release`—.
"""

import os

from rm2k_snes_harness import core_name

from audio import in_the_rom
from play import boot
from test_msu_required import beside, msu_of

MSU = "test-msu"
BYTES_PER_TILE_8BPP = 64
BYTES_PER_TILE_4BPP = 32


def _raw(p, index, kind):
    with open(os.path.join(p.cartridge.directory, "raw",
                           "%d.%s.bin" % (index, kind)), "rb") as f:
        return f.read()


class Record:
    """A map's record in `map_table`, read from the cartridge."""

    def __init__(self, p, index):
        self.base = (in_the_rom(p.symbol("map_table"))
                     + index * p.symbol("MAP_STRIDE"))
        self.p = p

    def word(self, field):
        k = self.base + self.p.symbol(field)
        return self.p.rom[k] | self.p.rom[k + 1] << 8

    def byte(self, field):
        return self.p.rom[self.base + self.p.symbol(field)]

    def pointer(self, field):
        k = self.base + self.p.symbol(field)
        return self.p.rom[k] | self.p.rom[k + 1] << 8 | self.p.rom[k + 2] << 16


def _animated_runs(p, index):
    """[(VRAM word, bytes per drawing, offset of drawing 0)] of the families
    that animate in this map, read from `anim_table`."""
    rom, runs = p.rom, []
    for family in range(p.symbol("ANIM_FAMILIES")):
        k = (in_the_rom(p.symbol("anim_table")) + index * p.symbol("ANIM_STRIDE")
             + family * p.symbol("ANIM_FAM_STRIDE"))
        vram, zero, length = (rom[k] | rom[k + 1] << 8, rom[k + 2] | rom[k + 3] << 8,
                              rom[k + 4] | rom[k + 5] << 8)
        if rom[k + 6]:
            runs.append((vram, length, zero))
    return runs


def _vram(p, word, length):
    return b"".join(w.to_bytes(2, "little")
                    for w in p.console.vram(word, length // 2))


def _load(p, map_id):
    """Asks for the map with a door's fade, to its start cell, and runs
    until the frame in which the load ended. A test of the load and not of
    walking to it: the door is asked from outside —`go_to_map`— because
    every map of the cartridge is gone through, the same way."""
    index = p.cartridge.maps.index(map_id)
    record = Record(p, index)
    p.go_to_map(map_id, record.word("M_HERO_START_X") // 16,
                record.word("M_HERO_START_Y") // 16, ticks=0)
    for _ in range(400):
        p.console.run(1)
        if not p.byte("fade_kind"):
            assert p.map_() == map_id, (
                "map %d was asked for and the ROM loaded %d" % (map_id, p.map_()))
            return
    raise AssertionError("map %d did not finish loading in 400 frames" % map_id)


def _different(seen, expected, step):
    """The numbers of the tiles —of `step` bytes— that do not match."""
    if len(seen) != len(expected):
        return ["length %d against %d" % (len(seen), len(expected))]
    return [t for t in range(len(expected) // step)
            if seen[t * step:(t + 1) * step] != expected[t * step:(t + 1) * step]]


def _check_the_vram(p, index):
    """What does not match in the VRAM of map `index`, just loaded."""
    record = Record(p, index)
    wrong = []

    # The background's tiles, minus the animated runs.
    base = record.word("M_VRAM_TILES")
    raw = _raw(p, index, "map_tiles")
    assert len(raw) == record.word("M_MAP_TILES") * BYTES_PER_TILE_8BPP
    seen = bytearray(_vram(p, base, len(raw)))
    expected = bytearray(raw)
    anim = _raw(p, index, "anim_tiles")
    runs = _animated_runs(p, index)
    for k, (vram, length, zero) in enumerate(runs):
        start = (vram - base) * 2
        # Its drawings go one after another from 0 up to where the next
        # family starts: see `anim_bytes` in `rm2k-snes-mapdata`.
        end = runs[k + 1][2] if k + 1 < len(runs) else len(anim)
        drawings = [anim[d:d + length] for d in range(zero, end, length)]
        if bytes(seen[start:start + length]) not in drawings:
            wrong.append("the animated run at $%04X is none of its %d drawings"
                         % (vram, len(drawings)))
        seen[start:start + length] = bytes(length)
        expected[start:start + length] = bytes(length)
    t = _different(bytes(seen), bytes(expected), BYTES_PER_TILE_8BPP)
    if t:
        wrong.append("different background tiles: %s" % t[:12])

    # The layer above: its base is the high nibble of BG12NBA. A map with
    # the panorama on BG2 —`PANO_ON` at 3— has none.
    raw = _raw(p, index, "above_tiles")
    assert len(raw) == record.word("M_ABOVE_TILES") * BYTES_PER_TILE_4BPP
    base = (record.byte("M_BG12NBA_VALUE") & 0xF0) << 8
    t = [] if p.byte("PANO_ON") == 3 else _different(
        _vram(p, base, len(raw)), raw, BYTES_PER_TILE_4BPP)
    if t:
        wrong.append("different tiles in the layer above: %s" % t[:12])

    # The sprites, minus the hero's pose: block 0, four rows of four tiles
    # that in the name grid go sixteen at a time.
    raw = _raw(p, index, "sprite_tiles")
    assert len(raw) == record.word("M_SPRITE_TILES") * BYTES_PER_TILE_4BPP
    seen = bytearray(_vram(p, record.word("M_VRAM_SPRITE"), len(raw)))
    expected = bytearray(raw)
    for row in range(4):
        for col in range(4):
            start = (row * 16 + col) * BYTES_PER_TILE_4BPP
            if start < len(seen):
                seen[start:start + BYTES_PER_TILE_4BPP] = bytes(BYTES_PER_TILE_4BPP)
                expected[start:start + BYTES_PER_TILE_4BPP] = bytes(BYTES_PER_TILE_4BPP)
    t = _different(bytes(seen), bytes(expected), BYTES_PER_TILE_4BPP)
    # A map with a slot cache —bit 7 of `SHARE_N`— loads its slots blank and
    # fills them with the poses of what comes on screen: see `cache_slots.s`.
    if p.byte("SHARE_N") & 0x80:
        t = [k for k in t
             if any(expected[k * BYTES_PER_TILE_4BPP:(k + 1) * BYTES_PER_TILE_4BPP])]
    if t:
        wrong.append("different sprite tiles: %s" % t[:12])
    return wrong


def _grid(p):
    """The grid in the WRAM, as long as the map's: the high half of bank $7E
    and, past 32 KB, that of $7F. A cell is one byte or two, as
    `cell_bytes` says."""
    length = p.word("map_width") * p.word("map_height") * p.word("cell_bytes")
    half = p.symbol("GRID_END") - p.symbol("GRID")
    low = p.console.ram(p._ram("GRID"), min(length, half))
    high = (p.console.ram(p._ram("GRID_HIGH"), length - half)
            if length > half else b"")
    return bytes(low) + bytes(high)


def _check_the_grid(p, index):
    raw = _raw(p, index, "map_cells")
    seen = _grid(p)
    if seen == raw:
        return []
    if len(seen) != len(raw):
        return ["the grid is %d long and the converter says %d" % (len(seen), len(raw))]
    cells = [k for k in range(0, len(raw), 2) if seen[k:k + 2] != raw[k:k + 2]]
    return ["%d different grid cells, the first at byte %d" % (len(cells), cells[0])]


def _check_behind_the_grid(p, index):
    """The block table, its passability, the bytecode and the page table,
    which live in the WRAM where the grid ends —see `lz2_grid`—: that the
    record and `map_code` point there, and that what is there is what the
    converter says. The address is the converter's and the place the
    decompressor's, so this checks that they agree."""
    blocks = _raw(p, index, "map_ram")
    code = _raw(p, index, "map_code")
    pages = _raw(p, index, "map_pages")
    raw = blocks + code + pages
    record = Record(p, index)
    half = p.symbol("GRID_END") - p.symbol("GRID")
    place = p.symbol("GRID_HIGH") + max(0, len(_raw(p, index, "map_cells")) - half)
    wrong = []
    if record.pointer("M_PTR_MAP_BLOCKS") != place:
        wrong.append("the block table is at $%06X and the record points to $%06X"
                     % (place, record.pointer("M_PTR_MAP_BLOCKS")))
    passability = record.pointer("M_PTR_BLOCK_PASS")
    if not place <= passability <= place + len(raw):
        wrong.append("the passability points to $%06X, outside what is behind "
                     "the grid" % passability)
    row = in_the_rom(p.symbol("map_code")) + index * p.symbol("MAP_CODE_STRIDE")
    base = p.rom[row + 4] | p.rom[row + 5] << 8
    length = p.rom[row + 6] | p.rom[row + 7] << 8
    if (base, length) != ((place + len(blocks)) & 0xFFFF, len(code)):
        wrong.append("map_code says the bytecode is at $%04X and %d long; it is "
                     "at $%04X and %d long" % (base, length,
                                               (place + len(blocks)) & 0xFFFF,
                                               len(code)))
    table = record.pointer("M_PTR_PAGES")
    behind = place + len(blocks) + len(code)
    if pages and table != behind:
        wrong.append("the page table is at $%06X and the record points to $%06X"
                     % (behind, table))
    if not pages and table >> 16 in (0x7E, 0x7F):
        wrong.append("the converter left no page table behind the grid and the "
                     "record points to $%06X" % table)
    if place + len(raw) > p.symbol("GRID_TOP"):
        wrong.append("what lives behind the grid ends at $%06X, past GRID_TOP, "
                     "$%06X" % (place + len(raw), p.symbol("GRID_TOP")))
    seen = bytes(p.console.ram(place & 0x1FFFF, len(raw)))
    if seen != raw:
        k = next(k for k in range(len(raw)) if seen[k] != raw[k])
        wrong.append("what is behind the grid differs from byte %d on%s"
                     % (k, ", in the page table" if k >= len(blocks) + len(code)
                        else ""))
    return wrong


def _check_the_wram(p, index):
    """What does not match in the WRAM: the grid and what is behind it, the
    animation's drawings, which stay while the map lasts, and the load
    buffer, which has the last thing decompressed —the sprites—."""
    wrong = _check_the_grid(p, index) + _check_behind_the_grid(p, index)
    for symbol, kind in (("ANIM_DRAWINGS", "anim_tiles"),
                         ("LZ2_BUFFER", "sprite_tiles")):
        raw = _raw(p, index, kind)
        seen = p.console.ram(p._ram(symbol), len(raw))
        t = _different(bytes(seen), raw, BYTES_PER_TILE_4BPP)
        if t:
            wrong.append("%s in %s different, tiles %s" % (kind, symbol, t[:12]))
    return wrong


def _everything_travels_in_the_msu(p):
    """That each map's streams really are in the `.msu`: the bank of their
    pointers is `MSU_SPILL_BANK`. Otherwise, this would look at the ROM's
    path again."""
    for index, map_id in enumerate(p.cartridge.maps):
        record = Record(p, index)
        for field in ("M_PTR_MAP_TILES", "M_PTR_MAP_CELLS", "M_PTR_ANIM_TILES"):
            assert record.pointer(field) >> 16 == p.symbol("MSU_SPILL_BANK"), (
                "the %s of map %d is in the ROM, at $%06X: `test-msu` no longer "
                "carries everything in the `.msu`"
                % (field, map_id, record.pointer(field)))


def test_what_travels_in_the_msu_arrives_the_same_as_from_the_rom(tmp_path, core):
    p = boot(core, on=MSU, msu=True, rom=beside(tmp_path, MSU, msu_of(MSU)))
    with open(p.cartridge.rom, "rb") as f:
        p.rom = f.read()
    _everything_travels_in_the_msu(p)
    seen = {}
    for index, map_id in enumerate(p.cartridge.maps):
        _load(p, map_id)
        seen[map_id] = _check_the_wram(p, index)
        if core_name(core) != "bsnes":
            seen[map_id] += _check_the_vram(p, index)
    wrong = ["map %d: %s" % (m, "; ".join(v)) for m, v in seen.items() if v]
    assert not wrong, "%d of %d maps with something else:\n%s" % (
        len(wrong), len(seen), "\n".join(wrong))
