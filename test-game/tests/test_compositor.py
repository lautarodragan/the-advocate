"""The text compositor with a line length that cannot be.

This is the net that was missing twice. A text box carries, per line, a byte
with how many characters it has, and that byte comes from the cartridge.
`compose_char` writes into `text_buf` with an offset that comes from the
letter's x, so a line that goes past `MESSAGE_WIDTH` pixels writes **outside
the buffer**, and what is on the other side is the window's HDMA table, the
OAM image and `vq_n`, the counter of the pose queue. With a high `vq_n`,
`vram_drain` uploads 128-byte blocks to arbitrary VRAM addresses and the
screen turns to garbage a few frames later, somewhere else entirely. It is
what taro reported twice —Delcentric's factory on 2026-09-13 and the Neon
Vipers' cutscene on 2026-09-14— and both times the root cause was a pointer
added wrong, not the compositor.

That is why the length is made up **from outside** instead of building a
cartridge with a broken message: what we want to measure is not how the bad
length got there, but that a bad length —wherever it comes from— cuts the
line instead of breaking the screen.

Until 2026-10-03 the limit was in columns, 39, because each letter was six
pixels wide; with the variable-width font it is in pixels, and how many
letters fit depends on which ones they are: the legal line is measured with
the same `font_advance` the ROM uses.

It runs on the test game as it boots, on the meadow: what is made up is
the RAM, and the boxes it reads are the block's first ones, whatever they
are. It was A Blurred Line's until 2026-11-29.
"""

import pytest

from rm2k_snes_harness import core_name

from play import boot
from text_block import in_the_rom

# A length that cannot exist: the width is 240 pixels and the narrowest
# letter advances two, so two hundred always go past it —with the ones at the
# start of the text block, about 700 pixels—, and they are enough to reach
# the VRAM queue: `vq_n` falls at `text_buf` + 2535, and the buffer is 1968
# long.
MADE_UP_LENGTH = 200

# How many ticks the line is given to compose. `MSG_CHARS` characters per
# tick, so two hundred fit in about forty; sixty is margin.
TICKS = 60


def _compose(p, length, ticks=TICKS):
    """Sets the compositor to build a line of `length` characters and lets it
    run.

    It is the state `message_tick` leaves itself in after reading the length
    byte from the cartridge, skipping that read: `msg_primed` at 1 says the
    line's background is already in the buffer, so the next thing it does is
    compose. `msg_ptr` points to the text block, which is readable ROM: which
    characters come out of there does not matter, where they are written does.
    """
    messages = p.symbol("messages")
    p.console.write_ram(p.symbol("msg_ptr") & 0x1FFFF,
                        [messages & 0xFF, (messages >> 8) & 0xFF,
                         (messages >> 16) & 0xFF])
    for name, value in (("msg_lines", 1), ("msg_line", 0),
                        ("msg_col", 0), ("msg_length", length),
                        ("msg_primed", 1), ("msg_upload", 0),
                        ("msg_state", 1)):
        p.put_byte(name, value)
    # And the x where the line starts, the window's border: with the
    # variable-width font each letter starts where `msg_x` says, which the
    # start of the line sets. Without this it is worth whatever is in the
    # WRAM —$5555 in the batch's core—, all the letters land outside in both
    # runs, and the test passes without having composed anything: that is how
    # it passed, without the limit, the first time it was run red.
    border = p.symbol("WINDOW_BORDER")
    p.put_word("msg_x", border)
    # And where a letter may reach, the text area's edge, which the start of
    # the line sets too since 2026-10-15 —a face on the right moves it—: with
    # the WRAM's $5555 there every letter would be drawn. See
    # `msg_face_line` in runtime/message_face.s.
    edge = border + p.symbol("MESSAGE_WIDTH") + 1
    p.put_word("MSG_EDGE", edge)
    # And with no half of a pair nor digits of a variable waiting, which is the
    # other thing the start of the line leaves set: see `msg_letter`. They
    # live in far RAM, which does not start at zero.
    p.put_byte("FAR_MSG_SECOND", 0)
    p.put_byte("MSG_DIGITS_N", 0)
    p.run(ticks)
    return p


def _ram_tail(p):
    """Everything that lives between the end of `text_buf` and the end of the
    VRAM queue, which is exactly what an overflow of the compositor
    tramples."""
    start = p.symbol("hdma_sc") & 0x1FFFF
    end = ((p.symbol("vq_n") & 0x1FFFF) + 1
           + p.symbol("VQ_MAX") * p.symbol("VQ_STRIDE"))
    return bytes(p.console.ram(start, end - start)), start


def test_a_made_up_length_does_not_write_outside_the_buffer(core):
    """The case that broke the screen, measured by difference.

    The same thing is run twice and only the length changes: once with the
    letters that fit in the line, which is the legal maximum, and once with
    200. If the limit works, the second draws the same letters, swallows the
    extra ones without writing them, and **the RAM at the other end stays
    identical**. Comparing against the first run instead of against a list of
    addresses is what makes the test not depend on which characters come out
    of the cartridge nor on where each variable is.

    Checked red by removing the limit from `message_tick`: **207 different
    bytes**, from `hdma_sc` to inside `vq`; and on 2026-10-03, with the pixel
    limit, 394.

    The two sessions cannot be alive at once —the libretro core is a single
    one and starting the second resets the first— so the picture of the first
    is taken before starting the other.
    """
    if core_name(core) == "bsnes":
        # Two boots of bsnes start with different garbage in the WRAM, and
        # the bytes past the buffer the ROM never writes differ with it.
        pytest.skip("two bsnes boots do not start with the same WRAM")
    legal = boot(core)
    before, start = _ram_tail(
        _compose(legal, _letters_that_fit(legal)))
    after, _ = _ram_tail(_compose(boot(core), MADE_UP_LENGTH))
    distinct = [start + i for i in range(len(before))
                if before[i] != after[i]]
    assert not distinct, (
        "a line of %d characters wrote %d bytes outside `text_buf`, over the "
        "window's HDMA, the OAM image and the VRAM queue: %s..."
        % (MADE_UP_LENGTH, len(distinct), distinct[:8]))


def test_the_cut_line_still_consumes_its_bytes(core):
    """The limit cuts the drawing, not the reading.

    It is the half a naive limit runs over: if the compositor stopped reading
    at column 39, the pointer would be thirty-one bytes behind and the next
    line would start from the middle of this one, that is, the limit would
    turn an ugly line into the whole message shifted. It is measured with
    `msg_ptr`, which when the line ends has to have advanced the seventy
    characters.
    """
    p = boot(core)
    messages = p.symbol("messages")
    _compose(p, MADE_UP_LENGTH)
    low, high, bank = p.console.ram(p.symbol("msg_ptr") & 0x1FFFF, 3)
    ptr = (bank << 16) | (high << 8) | low
    expected = _bytes_of_the_letters(p, MADE_UP_LENGTH)
    assert ptr - messages == expected, (
        "the compositor has to consume the line's %d characters even if it "
        "only draws %d, which from the start of the block are %d bytes: it "
        "advanced %d"
        % (MADE_UP_LENGTH, _letters_that_fit(p), expected,
           ptr - messages))


def _letters(p, how_many):
    """The first `how_many` letters at the start of `messages`, as font
    indices, with the pairs unpacked: a byte from `MESSAGE_PAIR_FIRST` up is
    a pair, whose two letters are in `message_pairs`."""
    first = p.symbol("MESSAGE_PAIR_FIRST")
    with open(p.cartridge.rom, "rb") as f:
        rom = f.read()
    i = in_the_rom(p.symbol("messages"))
    pairs = in_the_rom(p.symbol("message_pairs"))
    out = []
    while len(out) < how_many:
        b = rom[i]
        i += 1
        if b >= first:
            k = pairs + 2 * (b - first)
            out.extend(rom[k:k + 2])
        else:
            out.append(b)
    return out[:how_many]


def _letters_that_fit(p):
    """How many letters from the start of `messages` fit in a line: the ones
    that add up to `MESSAGE_WIDTH` pixels or less with the ROM's advances."""
    with open(p.cartridge.rom, "rb") as f:
        rom = f.read()
    advance = in_the_rom(p.symbol("font_advance"))
    width = p.symbol("MESSAGE_WIDTH")
    used = 0
    for n, letter in enumerate(_letters(p, MADE_UP_LENGTH)):
        used += rom[advance + letter]
        if used > width:
            return n
    raise AssertionError("%d letters fit whole in the line: the made-up "
                         "length does not go past it" % MADE_UP_LENGTH)


def _bytes_of_the_letters(p, letters):
    """How many bytes from the start of `messages` are needed for `letters`
    letters: a byte from `MESSAGE_PAIR_FIRST` up is a pair, two letters —see
    `message_tick`—. If the last one falls in the first half of a pair, that
    byte was read all the same."""
    first = p.symbol("MESSAGE_PAIR_FIRST")
    with open(p.cartridge.rom, "rb") as f:
        rom = f.read()
    i = in_the_rom(p.symbol("messages"))
    letters_read = bytes_read = 0
    while letters_read < letters:
        letters_read += 2 if rom[i + bytes_read] >= first else 1
        bytes_read += 1
    return bytes_read
