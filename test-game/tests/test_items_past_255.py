"""Items past the cartridge's 255th: listed, named, sold, bought and worn.

Until 2026-10-15 the cartridge's item tables were indexed with a byte, and
the converter left out the ones past the 255th —the task
`the-item-index-in-16-bits`—. The database has items 42 to 300, written by
a script, and the cartridge carries every item some page gives or some
shop sells: the camp's junk dealer sells 42 to 275, so with what the other
cases give the cartridge carries more than 255, and the last ones are past
a byte. An item some
other case starts giving moves the Ladle up a place: the junk dealer's list
is what gives it back, one shorter per new item. The Ladle, 292, is exactly the 255th place,
the Apron, 293, the 256th, and Acorn 300 the last. The barrel below the camp's landing hands over
290 to 300 and a purse; the pedlar sells the medicines, the Ladle, the
Apron and the last two; the items screen and the shop list them by their
place in the tables, and Bartholomew wears the Ladle.

Not one of each in the inventory: the items screen lists 255 kinds at
most, `ITEM_LIST_MAX` in `runtime/items.s`, and the kinds past it are the
last places, the ones this asks about.

A Blurred Line's, in the ports, until 2026-11-29, where the items past 255
were its whole game's —264 of its 420— and the battle's indices were pushed
past 255 by `--text-padding`, a flag of its `test-special`.
"""

from rm2k_snes_harness import golden

from play import (INSIST, boot, cursor_to, go_home, join_the_campers,
                  screen_opened, tap, to_the_camp)

LADLE, APRON, LAST = 292, 293, 300
BARTHOLOMEW = 12
SETTLE = 60


def in_the_rom(address):
    """From a long cartridge address to the offset in the file: ExHiROM's
    mapping, `file_offset` in the cartridge library's `banks.rs`. A Blurred
    Line's harness has the same."""
    bank, inside = address >> 16, address & 0xFFFF
    if bank >= 0xC0:
        return (bank - 0xC0) << 16 | inside
    if bank >= 0x80:
        return (bank - 0x80) << 16 | inside
    if bank >= 0x40:
        return 0x400000 | (bank - 0x40) << 16 | inside
    return 0x400000 | bank << 16 | inside


def place(sess, number):
    """The item's place in the cartridge's tables, from `item_k`: a word
    per RM2k number, $FFFF for one it does not carry."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(sess.symbol("item_k")) + 2 * number
    return rom[at] | (rom[at + 1] << 8)


def press(sess, button, frames=SETTLE):
    tap(sess, button)
    sess.console.run(frames)


def talk(sess, direction):
    """Walks `direction` until something stops the hero, and A on it, in
    frames: the shop opens a screen with no ticks."""
    sess.walk_until_blocked(direction)
    for _ in range(INSIST):
        tap(sess, "a")
        for _ in range(30):
            sess.console.run(1)
            if sess.running_a_page() or sess.byte("menu_open"):
                return


def with_the_stores(core, campers=False):
    """At the camp with the barrel opened: one of every item, and 500 G.
    The barrel is below the landing. With `campers`, Wren and Bartholomew
    joined first, and the Way Home and the guide back to the landing."""
    sess = boot(core)
    to_the_camp(sess)
    if campers:
        join_the_campers(sess)
        go_home(sess)
        to_the_camp(sess)
    talk(sess, "down")
    sess.until("the box", sess.box_up, 300)
    sess.press("a")
    sess.until_control()
    return sess


def to_the_last(sess, frames=150):
    """Down held long enough to reach the end of a list of a dozen: a list
    does not wrap, and the repeat moves every four frames."""
    sess.console.hold("down")
    sess.console.run(frames)
    sess.console.hold()
    sess.console.run(SETTLE)


def open_the_pause_menu(sess):
    for _ in range(INSIST):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()


def test_the_last_items_are_past_the_255th(core):
    sess = boot(core)
    assert place(sess, LADLE) == 255, (
        "the Ladle is at %d: shorten the camp's junk dealer by as many"
        % place(sess, LADLE))
    assert place(sess, APRON) == 256
    assert place(sess, LAST) > 256


def test_the_items_screen_lists_and_names_them(core):
    """The items screen with the barrel's items, at the end of the list:
    Acorn 300 and the ones before it, named, with their counts, and the
    last one's description on top."""
    sess = with_the_stores(core)
    open_the_pause_menu(sess)
    press(sess, "a")                  # Item
    to_the_last(sess)
    golden("items-past-255", sess.image(), core)


def test_the_pedlar_sells_them(core):
    """The pedlar's buy list —the Herb Tea, the Tonic, the Ladle, the Apron
    and the last two, all past the 255th but the first two—; Acorn 300
    bought, and the sell list at its end."""
    sess = with_the_stores(core)
    talk(sess, "up")
    sess.screen_up()
    golden("shop-past-255", sess.image(), core)
    press(sess, "a")                  # Buy
    golden("shop-past-255-buy", sess.image(), core)
    to_the_last(sess)                 # Acorn 300
    press(sess, "a")                  # how many: one
    press(sess, "a")
    golden("shop-past-255-bought", sess.image(), core)
    press(sess, "b")
    press(sess, "down")               # Sell
    press(sess, "a")
    to_the_last(sess)
    golden("shop-past-255-sell", sess.image(), core)


def test_bartholomew_wears_the_ladle(core):
    """The equipment screen's weapon list for Bartholomew has the Ladle, the
    255th place, and wearing it raises his attack by its 14."""
    sess = with_the_stores(core, campers=True)
    open_the_pause_menu(sess)
    cursor_to(sess, 2, "pause menu")  # Equip
    press(sess, "a")
    cursor_to(sess, 2, "party")       # Bartholomew, third
    press(sess, "a")
    press(sess, "a")                  # the weapon's slot
    golden("equipment-past-255", sess.image(), core)
    press(sess, "a")                  # the Ladle, the only one he can hold
    golden("equipment-past-255-worn", sess.image(), core)
