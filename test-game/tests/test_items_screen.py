"""The pause menu's items screen at the camp: its goldens, a switch item, a
grey one, a medicine's actor choice, the list scrolling, frame by frame,
and an arrow held over a long list.

RM2k's `Scene_Item`. What the hero carries is what the camp gives: the
Way Home every game starts with, the barrel's eleven —the Herb Tea, the
Tonic, the Ladle and the Apron, and trinkets—, the larder's twelve more
Herb Teas, and the heap's twenty trinkets. The Ladle is the grey one: a
weapon cannot be used from here. The list shows `ITEM_ROWS` rows, so the
barrel's alone already scroll.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_items_drawing.py` and the items half of its
`test_menu_golden.py`, in the ports, until 2026-11-30, where the inventory
came from test pages or was written in RAM. Two stay there: the busiest
list, which is that game's measure of its own items, and the empty list,
which the test game's hero, who always carries the Way Home, never sees.
"""

from rm2k_snes_harness import golden

from play import (CAMP, MEADOW, TITLE_HEADROOM, close_the_boxes,
                  open_the_pause_menu, step, talk, with_the_stores)
from screens import compare, press, settle, transition, whole

WAY_HOME, HERB_TEA, LADLE = 3, 290, 292
# The barrel's inventory, as the list shows it: the Way Home and 290-300.
STORES = 12
# With the heap's twenty trinkets, 42 to 61.
LONG = STORES + 20


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def row(sess):
    return sess.byte("title_sel")


def the_larder(sess):
    """From below the landing, a step right and the larder below."""
    step(sess, "right")
    talk(sess, "down")
    close_the_boxes(sess)


def the_heap(sess):
    """From below the landing, two steps right and down to the heap."""
    step(sess, "right", 2)
    talk(sess, "down")
    close_the_boxes(sess)


def enter(sess):
    """From the map to the items screen: B, and A on Item."""
    open_the_pause_menu(sess)
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    settle(sess)
    return sess


def stocked(core, campers=False):
    """The barrel's and the larder's: Herb Tea thirteen times."""
    sess = with_the_stores(core, campers)
    the_larder(sess)
    assert count(sess, HERB_TEA) == 13
    return sess


def test_the_screen_looks_like_its_goldens(core):
    """As it is entered, and with the cursor two further down, on the
    Tonic. B goes back to the menu."""
    sess = enter(stocked(core))
    compare(sess, "items", core, "the items screen as it is entered")
    press(sess, "down")
    press(sess, "down")
    compare(sess, "items-2", core, "the cursor on the Tonic")
    press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("menu_open"), "B had to go back to the menu, not to the map"


def test_the_way_home_is_used_and_not_used_up(core):
    """The Way Home is a switch item of no uses —RM2k's "infinite"—: it
    goes straight back to the map, its common event takes the hero to the
    meadow, and it is still there."""
    sess = enter(stocked(core))
    press(sess, "a", 20)
    assert not sess.byte("menu_open"), "using the Way Home had to go back to the map"
    sess.until("on the meadow", lambda: sess.map_() == MEADOW and sess.has_control(), 600)
    assert count(sess, WAY_HOME) == 1, "the Way Home was used up and has infinite uses"


def test_a_grey_item_does_nothing(core):
    """The Ladle, a weapon: A on it leaves the screen as it was."""
    sess = enter(stocked(core))
    for _ in range(3):
        press(sess, "down")
    press(sess, "a", 20)
    assert sess.byte("menu_open")
    assert count(sess, LADLE) == 1
    compare(sess, "items-grey", core, "the cursor on the Ladle, grey")


def test_the_medicine_opens_the_actor_choice_and_is_not_used_up(core):
    """The Herb Tea is white and opens `Scene_ActorTarget`. Bartholomew has
    his HP whole, so it is of no use to him and is not used up —healing for
    real is another test's—; B goes back to the list with the cursor where
    it was. With the campers the list has the Journal and Wren's gear
    before the tea."""
    sess = enter(stocked(core, campers=True))
    tea = [n for n in range(1, 301) if count(sess, n)].index(HERB_TEA)
    for _ in range(tea):
        press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    for chosen in (0, 1):
        compare(sess, "items-tea-choice-%d" % chosen, core,
                "the actor choice with the cursor on %d" % chosen)
        press(sess, "down")
    press(sess, "a", 20)                # Bartholomew, whole
    assert count(sess, HERB_TEA) == 13, "the tea was used up without an effect"
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "items-tea", core, "back on the list, on the tea")


def test_the_list_scrolls_when_the_cursor_leaves(core):
    """The barrel's twelve in `ITEM_ROWS` rows: down to the last the list
    scrolls by what is left over, and up to the first it comes back."""
    sess = enter(with_the_stores(core))
    for _ in range(STORES - 1):
        press(sess, "down")
    assert sess.byte("pick_sel") == STORES - sess.symbol("ITEM_ROWS")
    compare(sess, "items-down", core, "the last item, the list scrolled")
    press(sess, "down")                 # there are no more: it stays
    compare(sess, "items-down", core, "down past the last")
    for _ in range(STORES - 1):
        press(sess, "up")
    assert sess.byte("pick_sel") == 0
    compare(sess, "items-up", core, "the first item, the list back")


def test_scrolling_the_list_changes_only_the_text(core):
    """From taro, on 2026-09-30: when the list scrolled the screen went
    black for a frame and the windows' borders were redrawn too. Every
    frame from the press with the cursor on the last row —and up on the
    first— is the screen before or the one after, and the one after
    arrives within twelve frames and is its golden."""
    sess = enter(with_the_stores(core))
    rows = sess.symbol("ITEM_ROWS")
    for _ in range(rows - 1):
        press(sess, "down")
    compare(sess, "items-last-row", core, "the last row, before scrolling")
    seen = transition(sess, "down", pressed=2, after="items-scrolled-down",
                      core=core)
    assert whole(seen) and seen.index("after") < 12, (
        "frame by frame, the list scrolled down like this: %s" % seen)
    for _ in range(rows - 1):
        press(sess, "up")
    compare(sess, "items-first-row", core, "the first row, before scrolling up")
    seen = transition(sess, "up", pressed=2, after="items-up", core=core)
    assert whole(seen) and seen.index("after") < 12, (
        "frame by frame, the list scrolled up like this: %s" % seen)


def test_the_bar_moves_with_its_text(core):
    """Down twice from the first item: every frame is the screen before or
    the one after, the bar on the next row only with that item's
    description. Until 2026-12-15 the bar moved in the vblank after the
    press and the text arrived some frames later: Calandria measured it in
    A Blurred Line, the bar on the second row over the first item's
    description. The equipment's screen and the shop's had the same."""
    sess = enter(stocked(core))
    first = transition(sess, "down", core=core)
    second = transition(sess, "down", after="items-2", core=core)
    assert whole(first) and whole(second), (
        "frame by frame, down and down again: %s and %s" % (first, second))


def band(image, top, height):
    """Rows `top` to `top + height` of `image`, as bytes."""
    return image.crop((0, top, image.width, top + height)).tobytes()


def text_states(sess, n):
    """What each text the screen can show looks like: per top row, the
    band of each row with the bar and without it, and per item its
    description, walking the cursor one press at a time from the first
    item to the last and back. The same state has to show the same text
    every time."""
    rows, y0 = sess.symbol("ITEM_ROWS"), sess.symbol("ITEM_LIST_Y")
    helps = sess.symbol("ITEM_HELP_HEIGHT")
    plain, barred, descriptions = {}, {}, {}

    def keep(where, key, cut, what):
        assert where.setdefault(key, cut) == cut, (
            "%s %s showed two different texts on the way down and up"
            % (what, key))

    def look():
        settle(sess)
        image = sess.image().convert("RGB")
        cursor, top = row(sess), sess.byte("pick_sel")
        for r in range(rows):
            keep(barred if r == cursor - top else plain, (top, r),
                 band(image, y0 + 16 * r, 16), "the row (top, row)")
        keep(descriptions, cursor, band(image, 0, helps), "the description of")

    look()
    for button in ("down", "up"):
        for _ in range(n - 1):
            press(sess, button)
            look()
    assert len(descriptions) == n
    return plain, barred, descriptions


def shown_state(sess, image, n, states):
    """Whose description `image` shows —a set: two items can say the
    same— and which top row its list shows; empty or None if none."""
    rows, y0 = sess.symbol("ITEM_ROWS"), sess.symbol("ITEM_LIST_Y")
    plain, barred, descriptions = states
    image = image.convert("RGB")
    cuts = [band(image, y0 + 16 * r, 16) for r in range(rows)]
    top = next((t for t in range(n - rows + 1)
                if all(cuts[r] in (plain.get((t, r)), barred.get((t, r)))
                       for r in range(rows))), None)
    help_ = band(image, 0, sess.symbol("ITEM_HELP_HEIGHT"))
    items = frozenset(c for c, d in descriptions.items() if d == help_)
    return items, top


def hold_and_watch(sess, button, n, states, last):
    """Holds `button` until the cursor is on `last` and the text says so.
    In every frame the list has to show every row's item under one top
    row, and the text a state the cursor was in."""
    cursors = {(row(sess), sess.byte("pick_sel"))}
    shown = []
    for frame in range(600):
        sess.console.hold(button)
        sess.console.run(1)
        cursor = (row(sess), sess.byte("pick_sel"))
        cursors.add(cursor)
        items, top = shown_state(sess, sess.image(), n, states)
        item = next((c for c in sorted(items) if (c, top) in cursors), None)
        shown.append((frame, cursor, item, top))
        assert top is not None and item is not None, (
            "holding %s, frame %d showed the list from top %s and the "
            "description of items %s, which the cursor never was together "
            "—(frame, cursor, item, top) of the last frames: %s—"
            % (button, frame, top, sorted(items), shown[-12:]))
        if (item, top) == cursor and cursor[0] == last:
            break
    else:
        raise AssertionError("holding %s, the cursor and its text did not get"
                             " to %d: %s" % (button, last, shown[-12:]))
    sess.console.hold()


def test_holding_an_arrow_shows_every_row_s_item(core):
    """From taro, on 2026-10-18: holding the arrow over a long list, the
    rows that came in repeated the row next to them for a second or two,
    and the description lagged: the text layer switched its tilemap
    halfway when its pool ran out. Holding down from the first item to the
    last and then up, every frame has to show one top row's list whole and
    one description, and the two a state the cursor was in."""
    sess = with_the_stores(core)
    the_heap(sess)
    n = len([k for k in range(1, 301) if count(sess, k)])
    assert n == LONG, "the hero carries %d kinds and not %d" % (n, LONG)
    enter(sess)
    states = text_states(sess, n)
    hold_and_watch(sess, "down", n, states, n - 1)
    hold_and_watch(sess, "up", n, states, 0)


def test_the_map_after_closing_the_items(core):
    """B from the list, B from the menu: the camp, as it was."""
    sess = enter(stocked(core))
    press(sess, "b", TITLE_HEADROOM)
    press(sess, "b", 60)
    assert not sess.byte("menu_open") and sess.map_() == CAMP
    golden("items-returns", sess.image(), core)
