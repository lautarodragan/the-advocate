"""The cartridge's text block, walked box by box as the ROM reads it.

Read from the cartridge and not from the converter on purpose: what a test
wants to know is where a box ended up **in the ROM that runs**, and the
`.sym` and the bytes are the two things the ROM itself uses. A Blurred
Line's `text_box`, until 2026-11-29.

The block's format is the one the event compiler emits and `msg_start`
reads: a header byte with the lines in its bottom three bits, and each line
with its length **in letters** in front. A byte from `MESSAGE_PAIR_FIRST`
up is two letters, those of `message_pairs` —see `message_tick`—, so a
line's length in bytes comes out of reading it; `MESSAGE_VARIABLE` and
`MESSAGE_CONTROL` and `MESSAGE_NAME` go with one more byte behind, and are
not letters. Each
box starts at a multiple of `MESSAGES_STEP`, so between one and the next
there may be padding, and it is skipped. The walk stops at the first byte
that cannot be a header, which is what lies behind the last box.
"""

from collections import namedtuple

# A box: its offset from the block's start, the byte of the `.sfc` it
# starts at, its length in bytes, its lines as text, and per line the
# letters before each control or variable it carries.
Box = namedtuple("Box", "offset at length lines marks")


def in_the_rom(address):
    """From a long cartridge address to the offset in the file.

    It is ExHiROM's mapping and nothing else —`file_offset`, in the
    cartridge library's `banks.rs`—: the first 4 MB at `$C0-$FF`, with their
    high halves also at `$80-$BF`, and the second ones at `$40-$7D`, with
    theirs at `$00-$3F`. The code is linked at `$00` and `$01`, which fall
    in the copy of banks 0 and 1 of the second 4 MB: it is the same as the
    first's."""
    bank, inside = address >> 16, address & 0xFFFF
    if bank >= 0xC0:
        return (bank - 0xC0) << 16 | inside
    if bank >= 0x80:
        assert inside >= 0x8000, hex(address)
        return (bank - 0x80) << 16 | inside
    if bank >= 0x40:
        assert bank < 0x7E, hex(address)
        return 0x400000 | (bank - 0x40) << 16 | inside
    assert inside >= 0x8000, hex(address)
    return 0x400000 | bank << 16 | inside


def boxes(cart):
    symbols = cart.symbols
    start = in_the_rom(symbols["messages"])
    with open(cart.rom, "rb") as sfc:
        data = sfc.read()
    step = symbols["MESSAGES_STEP"]
    first = symbols["MESSAGE_PAIR_FIRST"]
    specials = (symbols["MESSAGE_VARIABLE"], symbols["MESSAGE_CONTROL"],
                symbols["MESSAGE_NAME"])
    pairs = in_the_rom(symbols["message_pairs"])
    out, offset = [], 0
    while offset < 0x10000 * step:
        header = data[start + offset]
        how_many, length = header & 0x07, 1
        if not 1 <= how_many <= 4:
            break
        lines, marks = [], []
        for _ in range(how_many):
            count = data[start + offset + length]
            length += 1
            letters, at = [], []
            while len(letters) < count:
                b = data[start + offset + length]
                length += 1
                if b in specials:
                    # A variable's value, a control —a wait, a colour, a
                    # speed— or a name: two bytes that count as one in the length and
                    # are not letters of the line.
                    length += 1
                    count -= 1
                    at.append(len(letters))
                elif b >= first:
                    k = pairs + 2 * (b - first)
                    letters += data[k:k + 2]
                else:
                    letters.append(b)
            lines.append("".join(chr(b + 32) for b in letters))
            marks.append(at)
        out.append(Box(offset, start + offset, length, lines, marks))
        offset += length
        offset += -offset % step
    return out
