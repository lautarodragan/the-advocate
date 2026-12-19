"""How many objects and slivers the PPU takes on each line, from an OAM.

The console draws at most **32 objects** on a line —range over, bit 6 of
`STAT77`, `$213E`— and fetches at most **34 slivers** of 8 pixels for them
—time over, bit 7—. What goes past is not drawn: past 32 objects, the ones
with the highest OAM index, which in this runtime are the ones further back;
but past 34 slivers, the ones **in front**, since the fetch goes from the last
of those 32 to the first and stops.
No emulator the suite's goldens use hides that, but it is not something
the goldens can be asked: what they freeze is what was drawn.

This counts it the way the PPU does, read off bsnes's accurate PPU
—`sfc/ppu/object.cpp`, `onScanline`, `evaluate` and `fetch`— and checked
against Mesen2's —`SnesPpu.cpp`, `EvaluateNextLineSprites`,
`FetchSpritePosition` and `FetchSpriteAttributes`—, which agree:

* **The sizes are OBSEL's**: bits 5-7 choose the pair, and the high table's
  bit says which of the two. `SIZES` is the console's table, including the
  two rectangular ones.
* **X has nine bits**: 256..511 are -256..-1. An object is out of range if
  it starts in that half and ends before 512 —wholly left of the screen—;
  one at exactly 256 (-256) **counts** though it is never drawn: both
  emulators keep that quirk.
* **Y wraps at 256**: an object whose last line goes past 255 is also on
  the lines 0.. of the top. Lines are evaluated from 0 to 223, and the one
  evaluated on line N is drawn on the screen's line N + 1: the lines here
  are the OAM's, the ones its Y is written in.
* **Except that line 224 is evaluated too**, whose objects would be
  drawn on line 225, which is not shown, and it raises `STAT77`'s flags:
  in Mesen2 —`_vblankStartScanline` is 225 in `SnesPpu.cpp`— and in
  bsnes's accurate PPU —its `main.cpp` evaluates every line up to 240 and
  `fetch` raises the flags whatever the line; those of 225 to 240 come
  after the NMI's read and line 0 clears them—. bsnes's fast PPU, the
  libretro core the suite runs, and snes9x stop at 223. The console is not
  measured. So the flags are predicted over `FLAGGED_LINES`, one more than
  what is drawn: an OAM that keeps its hidden objects off it says the same
  on every emulator.
* **Range over is more than 32 in range**, counted over all 128, from the
  first object —`$2103` bit 7, the priority rotation, moves the first; this
  runtime never sets it—.
* **The slivers are counted only for the first 32 in range**, and each 8
  pixels of their width is one, **transparent or not**: the PPU fetches
  before it knows what is in it. A sliver is skipped only if it is wholly
  off the screen —its X in 256..504—, except for an object at X 256, whose
  every sliver counts.

It knows no game. It is a copy of A Blurred Line's `tests/harness/ppu_objects.py`,
in the ports, whose root scripts still import that one; the debug screen's
counts came here with their test on 2026-11-30.
"""

# OBSEL bits 5-7: (small, large), as (width, height). Mesen2's
# `oamWidth`/`oamHeight` and bsnes's `OAM::Object::width`/`height`.
SIZES = (
    ((8, 8), (16, 16)),
    ((8, 8), (32, 32)),
    ((8, 8), (64, 64)),
    ((16, 16), (32, 32)),
    ((16, 16), (64, 64)),
    ((32, 32), (64, 64)),
    ((16, 32), (32, 64)),
    ((16, 32), (32, 32)),
)

LINES = 224             # evaluated: 0..223
FLAGGED_LINES = 225     # and line 224, which is not drawn
MAX_OBJECTS = 32        # range over past this
MAX_SLIVERS = 34        # time over past this


def objects(oam, high, obsel):
    """The 128 objects of an OAM —its 512 bytes and its 32 high ones— as
    (index, x, y, width, height), X with its nine bits (0..511)."""
    result = []
    for k in range(128):
        x, y = oam[k * 4], oam[k * 4 + 1]
        bits = high[k >> 2] >> ((k & 3) * 2)
        x |= (bits & 1) << 8
        width, height = SIZES[(obsel >> 5) & 7][(bits >> 1) & 1]
        result.append((k, x, y, width, height))
    return result


def on_line(x, y, width, height, line):
    """bsnes's `onScanline`."""
    if x > 256 and x + width - 1 < 512:
        return False
    if y <= line < y + height:
        return True
    return y + height >= 256 and line < ((y + height) & 255)


def slivers(x, width):
    """How many slivers of the object the PPU fetches: bsnes's `fetch`."""
    count = 0
    for tx in range(width // 8):
        sx = (x + tx * 8) & 511
        if x != 256 and sx >= 256 and sx + 7 < 512:
            continue
        count += 1
    return count


def per_line(objs, first=0, lines=LINES):
    """[(objects in range, slivers fetched, [indices in range])] for each
    line 0..223, or up to `lines`. `objs` as `objects` gives them; `first`
    is the first object evaluated —0 without the priority rotation—.

    The objects are the full count, past 32 too, so that it says by how much
    it goes over; the slivers, like the PPU, only those of the first 32."""
    ordered = sorted(objs, key=lambda o: (o[0] - first) & 127)
    result = []
    for line in range(lines):
        seen = [o for o in ordered if on_line(o[1], o[2], o[3], o[4], line)]
        fetched = sum(slivers(o[1], o[3]) for o in seen[:MAX_OBJECTS])
        result.append((len(seen), fetched, [o[0] for o in seen]))
    return result


def over(counts):
    """The lines that go over, as (line, objects, slivers, indices)."""
    return [(line, n, s, k) for line, (n, s, k) in enumerate(counts)
            if n > MAX_OBJECTS or s > MAX_SLIVERS]


def flags(counts):
    """What `STAT77` would say for a frame with these counts: bit 7 time
    over, bit 6 range over."""
    value = 0
    for n, s, _ in counts:
        if n > MAX_OBJECTS:
            value |= 0x40
        if s > MAX_SLIVERS:
            value |= 0x80
    return value
