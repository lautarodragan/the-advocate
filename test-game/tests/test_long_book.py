"""A box whose bytes cross a bank of the cartridge, and the one past it, read
like any other.

The text of every box the cartridge carries is one block, and when it is
more than a bank the packing starts it at a bank's beginning and goes on
into the next banks (`resolve` in the cartridge library). So the box that
straddles the first 64 KB is read across a bank boundary: its header and
first lengths in one bank, its letters in the next. The compositor
advanced `msg_ptr` with a sixteen-bit `inc`, so from the boundary on it
read the same bank's `$0000`: 3414 pixels wrong. And the box after it lies
whole in the next bank, where `msg_start` added the box's sixteen-bit
offset to the block's address and lost the carry: 3404 pixels wrong.

The library, map 23, from the guide: a long book —its volumes are pages of
their own events, out of reach— whose pages are all the same four lines,
each with a `\\c[0]`, the colour the text already has, at a place that is
that page's alone: no two pages fold into one box, and every page looks
the same. So the page that crosses and the one after it are compared
with the first, and **which pages those are is read from the cartridge**,
walking its block as `msg_start` does: the test game's text grows with
every case anyone adds, and a page fixed by hand would stop crossing on
the next merge. What has to hold, and is asserted before playing, is that
some page of the book crosses and some lies past it.

**Long enough is not enough**: every box starts at a multiple of
`MESSAGES_STEP`, and so does a bank, so a bank can begin exactly where a
page does, and then no page crosses it —on 2026-11-30, when the move of
ABL's tests brought more text before the library's, it did—. What makes it
hold wherever the book starts is that every page takes the same room, 72
bytes with its padding, and a bank is not a multiple of that: one bank
further on, where the next boundary falls inside a page has moved 16 bytes
(65536 mod 72), so of two boundaries in a row at most one falls between two
pages. So the book spans two banks and some, 1840 pages, wherever the text
before it leaves it: `Map0023.json`.

These were A Blurred Line's `text-crosses` and `text-far` of
`test_commands_golden.py`, with a test page, `push`, sized by hand so that a
box of map 255 crossed, in a cartridge of their own, until 2026-11-29.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, cartridge, golden
from rm2k_snes_harness.retro import fifteen_bits

from play import boot, go_to, walk_and_talk
from text_block import boxes

# The book's four lines, without their marks: `Map0023.json`.
PAGE = [
    "The long book goes on and on,",
    "page after page, every page",
    "the same as the last one, so",
    "that one of them crosses.",
]
# How far apart the marks' places are: a page's number is written in base
# `MARKS`, a digit per line from the second, as the place of its mark.
MARKS = 24


def page_number(marks):
    """The page a box is, from where its `\\c[0]`s are: `marks` is, per line,
    the letters before each control. The first line's control is the `\\>`
    that types the page at once."""
    digits = [at[0] for at in marks[1:] if at]
    return sum(d * MARKS ** k for k, d in enumerate(digits))


def the_book(cart):
    """The book's pages as the block holds them: (page, offset, file byte,
    length)."""
    out = []
    for box in boxes(cart):
        if box.lines == PAGE:
            out.append((page_number(box.marks), box.offset, box.at, box.length))
    return out


def the_two_pages(cart):
    pages = the_book(cart)
    assert pages, "the long book's pages are not in the block"
    crossing = [p for p in pages if p[2] >> 16 != (p[2] + p[3] - 1) >> 16]
    base = cart.symbols["messages"] & 0xFFFF
    # Past the one that crosses, which is the page read after it: a page
    # behind it, between two boundaries, would be one the book already
    # turned.
    far = [p for p in pages if crossing and p[0] > crossing[0][0]
           and base + p[1] > 0xFFFF and p not in crossing]
    step = cart.symbols["MESSAGES_STEP"]
    rooms = {p[3] + -p[3] % step for p in pages}
    assert crossing and far, (
        "the block is %d bytes from the bank's $%04X, and no page of the long "
        "book crosses a bank or lies past one: the book's pages take %s bytes "
        "of room and have to take one and the same, and the book has to span "
        "two banks, in Map0023.json"
        % (pages[-1][1] + pages[-1][3], base, sorted(rooms)))
    return crossing[0], far[0]


def page_turned(sess):
    sess.until("a page up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 300)
    # The arrow blinks: every page is looked at the same ticks after it
    # comes up.
    sess.run(4)


def page_shown(sess):
    page_turned(sess)
    return fifteen_bits(sess.image())


@pytest.mark.long
def test_the_page_across_the_bank_and_the_one_past_it(core):
    crossing, far = the_two_pages(cartridge())
    sess = boot(core)
    go_to(sess, "Library")
    sess.until("control in the library", sess.has_control, 600)
    walk_and_talk(sess, "up")
    first = page_shown(sess)
    looks = sess.image()
    messages = sess.symbol("messages")
    page = 0
    for (wanted, offset, _, length), name in ((crossing, "across the bank"),
                                              (far, "past it")):
        # The pages in between, hundreds of them, are only turned: nobody
        # looks at them.
        with sess.console.unseen():
            while page < wanted - 1:
                sess.press("a")
                page += 1
                page_turned(sess)
        sess.press("a")
        page += 1
        seen = page_shown(sess)
        # And it is that page the window read: the compositor's pointer
        # stops at its end.
        low, high, bank = sess.console.ram(sess.symbol("msg_ptr") & 0x1FFFF, 3)
        read_to = bank << 16 | high << 8 | low
        assert read_to == messages + offset + length, (
            "page %d should end at $%06X and the compositor stopped at $%06X"
            % (page, messages + offset + length, read_to))
        distinct = sum(1 for a, b in zip(first, seen) if a != b)
        assert distinct == 0, (
            "page %d, %s, is not drawn as the first: %d pixels"
            % (page, name, distinct))
    golden("long-book", looks, core)
