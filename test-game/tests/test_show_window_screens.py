"""RPG Maker 2000 PLUS's `ShowWindow` under the screens that write the text
layer: they take its tilemap, which is also the windows' screen, `SW_MAP`
—see the top of the runtime's show_window.s—, and the windows compose it
again when the map comes back.

The study, map 100, on its cartridge `study`, as in
`test_show_window_list.py`: A on the list leaves the title and the list up
and gives the hero back, under them. From there:

* **The pause menu**, its items screen with the Herb Tea the study gives,
  and the tea's actor choice, then back to the map, B by B.
* **The debug screen**, which START opens: the cartridge is built with
  `--debug-screen`, and its font travels in the `.msu`.
* **The stationer's shop**, above the start: the one screen of these that
  comes back with `back_to_map` and not through `load_window`, so nothing
  but the text layer's own `tl_reset` tells the windows that their screen
  was taken —`sw_layer_taken`—.

After each one, the screen is the one before it, pixel for pixel, and
`SW_MAP` is what the windows' tilemap in VRAM holds on the rows they take:
composed again from the windows' records and the layer above, and not left
with the text layer's tilemap in it, which would go up the next time a
window changed. Byte for byte it is not the one before: the text is
composed again into another run of tiles. bsnes does not expose the
VRAM, so there only the pixels are looked at.

What nobody checks: the battle, the equipment, skills and custom menus'
screens, and the save screen, which the study does not reach; they come
back through `load_window`, as the items screen does.
"""

from rm2k_snes_harness import Session, core_name

from play import open_the_pause_menu, talk
from screens import press
from test_show_window_list import CARTRIDGE, STUDY, windows_up

HERB_TEA = 290
SETTLE = 60


def screen(sess):
    """`SW_MAP`'s rows the windows take —from `SW_TOP` to `SW_BOT`—, as
    words, and the same rows of the windows' tilemap in VRAM: the screen's
    row r is the tilemap's row r + `SW_OFF`, wrapping —`sw_commit`—."""
    top, bot = sess.byte("SW_TOP"), sess.byte("SW_BOT")
    raw = sess.console.ram(sess._ram("far_text_layer") + top * 64,
                           (bot - top) * 64)
    composed = [raw[i] | raw[i + 1] << 8 for i in range(0, len(raw), 2)]
    if core_name(sess.core) != "snes9x":
        return composed, composed       # bsnes does not expose the VRAM
    shown = []
    for r in range(top, bot):
        row = (r + sess.byte("SW_OFF")) % 32
        shown += sess.console.vram(sess.word("SW_SC") + row * 32, 32)
    return composed, shown


def the_windows_under(core):
    """The study with its windows up and the hero under them."""
    sess = Session(core, on=CARTRIDGE, msu=True)
    sess.until("the study", lambda: sess.map_() == STUDY, 600)
    windows_up(sess)
    sess.press("a")
    sess.until("control under the windows", sess.has_control, 600)
    windows_up(sess)
    return sess


def back(sess, image, what):
    sess.until("control after %s" % what, sess.has_control, 600)
    windows_up(sess)
    composed, shown = screen(sess)
    assert composed == shown, (
        "after %s the windows' screen in RAM is not what the VRAM shows" % what)
    assert sess.image().tobytes() == image.tobytes(), (
        "the screen is not what it was before %s" % what)


def test_the_screens_take_the_windows_down_and_give_them_back(core):
    sess = the_windows_under(core)
    image = sess.image()
    composed, shown = screen(sess)
    assert len(composed) == 28 * 32 and composed == shown, (
        "the windows do not take the whole screen, or RAM and VRAM differ")

    # The pause menu, Item, the tea and its actor choice, and back.
    open_the_pause_menu(sess)
    press(sess, "a", SETTLE)            # Item, the first row
    items = [n for n in range(1, 301)
             if sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + n, 1)[0]]
    for _ in range(items.index(HERB_TEA)):
        press(sess, "down", SETTLE)
    press(sess, "a", SETTLE)
    assert sess.byte("menu_open")
    for _ in range(3):                  # the choice, the items, the menu
        press(sess, "b", SETTLE)
    back(sess, image, "the pause menu and the actor choice")

    # The debug screen.
    press(sess, "start", SETTLE)
    assert sess.byte("menu_open"), "START did not open the debug screen"
    press(sess, "b", SETTLE)
    back(sess, image, "the debug screen")

    # The stationer's shop: B leaves it.
    talk(sess, "up")
    sess.screen_up()
    press(sess, "b", SETTLE)
    back(sess, image, "the shop")
