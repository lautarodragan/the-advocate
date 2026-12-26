"""The shop at the camp: three shopkeepers opened by talking to them, each
mode of `Scene_Shop` pixel by pixel against its goldens, the party's
window, and every switch between its screens frame by frame.

* The pedlar, above the landing: `OpenShop` with message set 0 and six
  wares. Each mode, once, with the barrel's 500 G.
* The armourer, up and right of the landing: set 1, whose re-greeting
  takes two lines and moves the commands down one; and selling from a list
  longer than its window.
* The junk dealer, right of the barrel: so many wares that the buy list
  scrolls.

Between them the bar goes through every place whose patch is different —the
last row of each list and the last command, which cross the strip at the
bottom of their window: see `compact_shop` in `rm2k-snes-screens`—.

All in hardware frames: the shop stops the clock.

A Blurred Line's `test_shop_drawing.py` and `test_shop_frames_drawing.py`,
in the ports, until 2026-11-30, where three shopkeepers of Lashe City
Interiors were reached by writing the party, the gold and the inventory in
RAM and teleporting before them. The party's window is not drawn here:
the RTP's System leaves it no room —the converter says so, "the shop shows
no party"—, and `test_shop_party.py` looks at it on a cartridge with a
plainer one.
"""

import os

from PIL import Image
from rm2k_snes_harness.game import current

from play import TITLE_HEADROOM, step, talk, with_the_stores
from screens import (compare, distinct_pixels, press, settled,
                     text_settled, transition, whole)

TONIC, ZITHER, ACORN = 291, 299, 300
GOLD = 500


def gold(sess):
    b = sess.console.ram(sess.symbol("gold") & 0x1FFFF, 3)
    return b[0] | (b[1] << 8) | (b[2] << 16)


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def carried(sess):
    """The kinds the hero carries, by number: the sell list's order."""
    return [n for n in range(1, 301) if count(sess, n)]


def opened(sess, direction):
    """`talk` towards a shopkeeper, and the shop up and settled."""
    talk(sess, direction)
    for _ in range(120):
        if sess.byte("menu_open"):
            break
        sess.console.run(1)
    assert sess.byte("menu_open"), "the shop did not open"
    sess.console.run(TITLE_HEADROOM)
    return sess


def at_the_pedlar(core):
    """The barrel opened, back on the landing and up to the pedlar."""
    sess = with_the_stores(core)
    step(sess, "up")
    return opened(sess, "up")


def at_the_armourer(core):
    """The campers joined and the barrel opened; up beside the pedlar and
    right to the armourer."""
    sess = with_the_stores(core, campers=True)
    step(sess, "up", 3)
    return opened(sess, "right")


def at_the_junk_dealer(core):
    sess = with_the_stores(core)
    step(sess, "right", 3)
    return opened(sess, "down")


def what(mode, chosen, top=0, count=1, regreeting=False):
    return ("the shop in mode %d, the cursor on %d, row %d on top, %d of it"
            "%s" % (mode, chosen, top, count, ", re-greeting" if regreeting else ""))


def test_buy_and_sell(core):
    sess = at_the_pedlar(core)
    s = sess.symbol

    def check(mode, chosen=0, count=1, regreeting=False, name=""):
        compare(sess, "shop-" + name, core, what(mode, chosen, 0, count, regreeting))

    check(s("TI_MAIN"), name="main")
    press(sess, "a", 8)
    check(s("TI_BUY"), name="buy")
    press(sess, "down", 8)
    check(s("TI_BUY"), 1, name="buy-2")
    press(sess, "a", 8)
    check(s("TI_COUNT_BUY"), 1, name="how-many")
    press(sess, "right", 8)
    check(s("TI_COUNT_BUY"), 1, 2, name="how-many-2")
    press(sess, "up", 8)                # +10, capped by the gold: 500 / 40
    check(s("TI_COUNT_BUY"), 1, 12, name="how-many-12")
    press(sess, "up", 8)                # and no further
    check(s("TI_COUNT_BUY"), 1, 12, name="how-many-12")
    press(sess, "a", 8)
    left = GOLD - 12 * 40
    assert gold(sess) == left
    assert count(sess, TONIC) == 13
    check(s("TI_BOUGHT"), 1, name="bought")
    sess.console.run(s("TI_SECOND"))
    check(s("TI_BUY"), 1, name="buy-after")
    press(sess, "b", 8)
    check(s("TI_MAIN"), 0, regreeting=True, name="regreeting")
    press(sess, "down", 8)
    press(sess, "a", 8)
    check(s("TI_SELL"), name="sell")
    for _ in range(carried(sess).index(TONIC)):
        press(sess, "down", 8)
    press(sess, "a", 8)
    press(sess, "up", 8)                # +10 of the thirteen
    check(s("TI_COUNT_SALE"), 2, 11, name="how-many-sale")
    press(sess, "a", 8)
    assert gold(sess) == left + 11 * (40 // 2)
    assert count(sess, TONIC) == 2
    sess.console.run(s("TI_SECOND"))
    press(sess, "b", 8)
    press(sess, "down", 8)
    press(sess, "down", 8)
    press(sess, "a", 20)                # Leave
    assert not sess.byte("menu_open"), "Leave did not close the shop"


def test_the_two_line_regreeting_and_selling_with_the_list_scrolled(core):
    """The armourer's set: the re-greeting in two lines; the sell list down
    past its window, to the zither before the last —the acorn, which sells
    for nothing and so cannot be sold—, and the zither sold: the cursor
    stays on its row, which the acorn is now, the last."""
    sess = at_the_armourer(core)
    s = sess.symbol

    def check(mode, chosen=0, top=0, count=1, regreeting=False, name=""):
        compare(sess, "shop-armourer-" + name, core,
                what(mode, chosen, top, count, regreeting))

    check(s("TI_MAIN"), name="main")
    press(sess, "a", 8)
    press(sess, "b", 8)
    check(s("TI_MAIN"), 0, regreeting=True, name="regreeting")
    press(sess, "down", 8)
    press(sess, "down", 8)
    check(s("TI_MAIN"), 2, regreeting=True, name="regreeting-leave")
    press(sess, "up", 8)
    press(sess, "a", 8)
    check(s("TI_SELL"), name="sell")
    kinds = carried(sess)
    assert kinds[-2:] == [ZITHER, ACORN]
    for _ in range(len(kinds) - 2):
        press(sess, "down", 8)
    check(s("TI_SELL"), len(kinds) - 2, name="sell-run")
    press(sess, "a", 8)
    check(s("TI_COUNT_SALE"), len(kinds) - 2, name="how-many-sale")
    press(sess, "a", 8)
    assert count(sess, ZITHER) == 0
    assert gold(sess) == GOLD + 50 // 2
    check(s("TI_SOLD"), len(kinds) - 2, name="sold")
    sess.console.run(s("TI_SECOND"))
    check(s("TI_SELL"), len(kinds) - 2, name="sell-after")


def test_buy_with_the_list_scrolled(core):
    """The junk dealer's list, five in view: to the last in view, two past
    it, and three back up."""
    sess = at_the_junk_dealer(core)
    s = sess.symbol

    def check(chosen, top, name):
        compare(sess, "shop-junk-" + name, core, what(s("TI_BUY"), chosen, top))

    press(sess, "a", 8)
    for _ in range(4):
        press(sess, "down", 8)
    check(4, 0, "last")
    press(sess, "down", 8)
    press(sess, "down", 8)
    check(6, 2, "run")
    for _ in range(3):
        press(sess, "up", 8)
    check(3, 2, "run-up")


def test_the_money_leaves_the_frame_alone(core):
    """The gold, on the message's line, and the total, in the list's window,
    with a term as long as `Window_Gold` has room for, " Coins": RM2k's
    `DrawCurrencyValue` ends it at the window's inner edge, so the frame to
    its right is the one the same window has on a screen without money. Red
    until 2026-12-26: the term started at a fixed place, with room for some
    two letters, and went over the frame and off the screen."""
    sess = at_the_pedlar(core)

    def frame(top, bottom):
        return settled(sess).convert("RGB").crop((248, top, 256, bottom))

    message, wares = (192, 224), (48, 144)
    press(sess, "a", 8)
    gold_there = frame(*message)
    press(sess, "a", 8)
    total_there = frame(*wares)
    press(sess, "a", 8)                 # bought: that window goes empty
    assert sess.byte("comp_col") == sess.symbol("TI_BOUGHT")
    assert not distinct_pixels(total_there, frame(*wares)), (
        "the total goes over its window's frame")
    sess.console.run(sess.symbol("TI_SECOND"))
    press(sess, "b", 8)
    press(sess, "down", 8)
    press(sess, "a", 8)                 # Sell, which shows no gold
    assert sess.byte("comp_col") == sess.symbol("TI_SELL")
    assert not distinct_pixels(gold_there, frame(*message)), (
        "the gold goes over its window's frame")


# --- frame by frame ----------------------------------------------------------

# From taro, on 2026-11-22, playing A Blurred Line: going from one of the
# shop's screens to another showed, for up to twelve frames, the new
# screen's windows with the old one's text; and opening it, a frame whose
# top was black. RM2k switches from one frame to the next.
#
# Each switch in the order they are played, from the pedlar's main choice:
# its name, the button, and in how many frames the screen after is whole,
# counted from the press. Measured on 2026-11-30 in snes9x and bsnes. They
# are ceilings: a change that makes a screen arrive later is a regression,
# and one that makes it earlier lowers them. To how many was four until
# 2026-12-26, when the currency went from "G" to " Coins": five more letters
# to typeset after the total, with the same tools.
TRANSITIONS = (
    ("main-to-buy", "a", 13),
    ("buy-down", "down", 5),
    ("buy-to-how-many", "a", 5),
    ("how-many-to-buy", "b", 7),
    ("buy-to-main", "b", 5),
    ("main-down", "down", 1),
    ("main-to-sell", "a", 12),
    ("sell-to-main", "b", 5),
)
WATCH = 40
STAYS = 4


def play(core):
    """Every switch, in order: (name, cap, what each frame showed)."""
    sess = at_the_pedlar(core)
    return [(name, cap, transition(sess, button, WATCH, STAYS, pressed=2,
                                   mask=members(sess)))
            for name, button, cap in TRANSITIONS]


def members(sess):
    """A mask that paints the party window's members and their arrows
    black: they walk, and the arrows blink, `TI_PARTY_RATE` frames each, so
    the same screen shows them in another frame from one frame to the
    next. Where they are is `Window_ShopParty`'s —`layout.rs` in
    `rm2k-snes-screens`—."""
    s = sess.symbol

    def mask(image):
        image = image.convert("RGB")
        for k in range(s("TI_PARTY_MEMBERS")):
            x = s("TI_PARTY_X0") + k * s("TI_PARTY_STEP")
            image.paste((0, 0, 0), (x, s("TI_PARTY_Y0"),
                                    x + max(24, s("TI_ARROW_DX") + 8),
                                    s("TI_PARTY_Y0") + max(32, s("TI_ARROW_DY") + 8)))
        return image
    return mask


def test_every_frame_is_the_screen_before_or_after(core):
    wrong = ["%s: %s" % (name, seen) for name, _, seen in play(core)
             if not whole(seen, STAYS)]
    assert not wrong, (
        "frame by frame —before, after, or how many pixels a frame differs "
        "from the after one—: %s" % "; ".join(wrong))


def test_how_many_frames_each_switch_takes(core):
    late = ["%s in %s, not %d" % (name, arrival, cap)
            for name, cap, arrival in ((name, cap, seen.index("after")
                                        if "after" in seen else "none")
                                       for name, cap, seen in play(core))
            if arrival == "none" or arrival > cap]
    assert not late, "these arrived late: %s" % "; ".join(late)


def test_the_shop_opens_on_a_whole_frame(core):
    """From the A on the pedlar: once the screen goes black, every frame is
    black or the whole main choice, its golden. Not a frame whose top is
    still black and whose bottom is already the shop —the screen turned on
    in the middle of a frame—."""
    sess = with_the_stores(core)
    step(sess, "up")
    sess.walk_until_blocked("up")
    after = Image.open(os.path.join(current().goldens, "shop-main.png")).convert("RGB")
    seen = []
    for frame in range(90):
        sess.console.hold(*(("a",) if frame < 2 else ()))
        sess.console.run(1)
        capture = sess.image().convert("RGB")
        if max(capture.tobytes()) == 0:
            seen.append("black")
        elif not distinct_pixels(capture, after):
            seen.append("after")
        elif "black" in seen:
            seen.append(distinct_pixels(capture, after))
        else:
            seen.append("map")
        if seen[-STAYS:] == ["after"] * STAYS and text_settled(sess):
            break
    first = seen.index("black") if "black" in seen else len(seen)
    assert (all(v == "map" for v in seen[:first])
            and all(v in ("black", "after") for v in seen[first:])
            and seen[-STAYS:] == ["after"] * STAYS), (
        "frame by frame from the A —the map, black, the main choice, or how "
        "many pixels a frame differs from it—: %s" % seen)
