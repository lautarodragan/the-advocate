"""The engine's custom menu with the camp's journal: its option in the
pause menu, its subjects, tabs and pages, and the same screen opened from
the Journal item.

A feature of the tools RM2k does not have —`custom_menu.s` in the runtime,
`custom_menu.rs` in `rm2k-snes/screens/`—: `menus/journal.toml` declares
it, `[menus]` of `advocate.toml` names it. Wren hands the Journal over when
she joins at the camp, and the option is there while it is carried; she
also writes two of its tallies, and Bartholomew the third and the switch
that lights the fire, which changes her notes' page. Wren has a portrait,
drawn from her face; Bartholomew none, and a tab with no page.

A Blurred Line's portable console, in the ports, is the same engine with
that game's content, and stays there.

All in hardware frames: with the menu open `ticks` does not advance. The
pauses are long on purpose: the text arrives a few frames after the
window, and the portrait two rows a frame.
"""

from rm2k_snes_harness import golden
from rm2k_snes_harness.retro import fifteen_bits

from play import (boot, cursor_to, join_the_campers, screen_opened, tap,
                  to_the_camp)

# The pause menu's rows with the Journal: Item, Skill, Equip, Journal,
# Save, Quit.
JOURNAL_ROW = 3
SETTLE = 120


def at_the_camp_with_both(core):
    sess = boot(core)
    to_the_camp(sess)
    join_the_campers(sess)
    return sess


def open_the_pause_menu(sess):
    for _ in range(6):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()


def press(sess, button, frames=SETTLE):
    tap(sess, button)
    sess.console.run(frames)


def test_the_journal_from_the_pause_menu(core):
    """Its option between Equip and Save; Wren with her portrait and her
    tabs; her notes, the page whose switch is on, with Bartholomew's name
    and a tally written in; the chores' table, 99 as a word; Bartholomew on
    the same tab, which has no page for him and goes grey, and his recipe's
    lines; and back to the menu with the cursor on the option, and to the
    map."""
    sess = at_the_camp_with_both(core)
    open_the_pause_menu(sess)
    cursor_to(sess, JOURNAL_ROW, "pause menu")
    sess.console.run(10)
    golden("journal-menu", sess.image(), core)
    press(sess, "a")
    golden("journal-wren", sess.image(), core)
    press(sess, "a")
    golden("journal-wren-notes", sess.image(), core)
    press(sess, "b", 60)
    press(sess, "down", 30)
    press(sess, "a")
    golden("journal-wren-chores", sess.image(), core)
    press(sess, "b", 60)
    press(sess, "right")
    # The tab stays where it was, the second: Bartholomew's has no page,
    # and goes grey, with its help.
    golden("journal-bartholomew", sess.image(), core)
    press(sess, "up", 30)
    press(sess, "a")
    golden("journal-recipes", sess.image(), core)
    press(sess, "b", 60)
    press(sess, "b", 60)
    assert sess.byte("title_sel") == JOURNAL_ROW, (
        "back from the journal the menu's cursor is on row %d"
        % sess.byte("title_sel"))
    golden("journal-back-to-the-menu", sess.image(), core)
    press(sess, "b", 90)
    golden("journal-back-to-the-map", sess.image(), core)


def test_the_item_opens_the_same_screen(core):
    """The Journal used from the items screen turns on 1753, and common
    event 24, automatic with it, is the menu: it opens over the map, and
    draws what its option draws, at 15 bits."""
    sess = at_the_camp_with_both(core)
    open_the_pause_menu(sess)
    cursor_to(sess, JOURNAL_ROW, "pause menu")
    press(sess, "a")
    from_the_option = fifteen_bits(sess.image())

    sess = at_the_camp_with_both(core)
    open_the_pause_menu(sess)
    press(sess, "a", 60)               # Item
    # The Way Home, which the guide hands out, and the Journal after it.
    press(sess, "down", 10)
    press(sess, "a", 2)
    for _ in range(SETTLE * 2):
        sess.console.run(1)
        if sess.byte("menu_open") and not sess.switch(1753):
            break
    sess.console.run(SETTLE)
    assert fifteen_bits(sess.image()) == from_the_option, (
        "the journal from the item differs from the one from the pause menu")
