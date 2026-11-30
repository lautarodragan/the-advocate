"""The pause menu's party panel with the whole camp: three rows of four,
the bar past the third scrolling a row, and the party's conditions where
the rows say "Normal".

RM2k's `Window_MenuStatus`, and `Window_Base::DrawActorState`: the
condition the actor shows —the dead one at zero HP, otherwise the held one
of highest priority— in its colour, on the menu, the actor choice and the
skills screen's status line.

The party is the whole camp —Wren, Bartholomew, Ossie and Pim—; the
fire-eater's smoke poisons them all and his big finish knocks Bartholomew
out.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_party_scroll.py` and `test_menu_conditions.py`,
in the ports, until 2026-11-30, where the party was the debug map's and
the conditions were written in RAM.
"""

from play import (BIG_FINISH, SMOKE, TITLE_HEADROOM, cursor_to,
                  open_the_pause_menu, the_whole_camp)
from screens import compare, press, transition, whole

EQUIP, SKILL = 2, 1


def bar(row, top=0):
    return "menu-full-party-bar-%d-top-%d" % (row, top)


def choosing_whom(sess):
    """Down to Equip and A: the bar on the first member."""
    cursor_to(sess, EQUIP, "pause menu")
    press(sess, "a", TITLE_HEADROOM)


def test_the_menu_shows_three_rows_with_their_sp(core):
    """Wren, Bartholomew and Ossie, each with SP under the HP, and the down
    arrow under them: Pim is below."""
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    compare(sess, "menu-full-party", core, "the menu with the whole camp")


def test_the_bar_past_the_third_scrolls_a_row(core):
    """Down twice the bar is on Ossie's row; the third time the panel
    moves a whole row —Bartholomew, Ossie and Pim, the up arrow— with the
    bar on the last. Up comes back the same way."""
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    choosing_whom(sess)
    compare(sess, bar(0), core, "the bar on Wren")
    press(sess, "down")
    press(sess, "down")
    compare(sess, bar(2), core, "the bar on Ossie, no scroll yet")
    press(sess, "down")
    compare(sess, bar(3, 1), core, "the bar on Pim, a row scrolled")
    press(sess, "up")
    press(sess, "up")
    compare(sess, bar(1, 1), core, "the bar on Bartholomew, at the top")
    press(sess, "up")
    compare(sess, bar(0), core, "the bar on Wren, back at the top")


def test_wrapping_around_scrolls_to_the_other_end(core):
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    choosing_whom(sess)
    press(sess, "up")
    compare(sess, bar(3, 1), core, "up from Wren")
    press(sess, "down")
    compare(sess, bar(0), core, "down from Pim")


def test_b_leaves_it_scrolled_and_the_next_choice_starts_at_the_top(core):
    """B while choosing erases the bar and leaves the panel where it was;
    choosing again starts on the first member."""
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    choosing_whom(sess)
    press(sess, "up")
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "menu-full-party-scrolled", core, "B with the panel scrolled")
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, bar(0), core, "choosing again")


def test_the_scroll_has_no_frame_in_between(core):
    """Every frame from the press that scrolls is the screen before or the
    one after, which arrives within eight frames."""
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    choosing_whom(sess)
    press(sess, "down")
    press(sess, "down")
    compare(sess, bar(2), core)
    seen = transition(sess, "down", pressed=2, after=bar(3, 1), core=core)
    assert whole(seen) and seen.index("after") < 8, (
        "frame by frame, the panel scrolled like this: %s" % seen)


# --- conditions -------------------------------------------------------------------


def test_the_menu_shows_each_ones_condition(core):
    """After the smoke and the big finish: Wren's and Ossie's Poison in its
    colour, Bartholomew's dead one, and past the scroll Pim's Poison."""
    sess = the_whole_camp(core, SMOKE, BIG_FINISH)
    open_the_pause_menu(sess)
    compare(sess, "menu-conditions", core, "the menu with the party's conditions")
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "up")                   # Pim, scrolled
    compare(sess, "menu-conditions-scrolled", core, "a row scrolled")


def test_the_skills_screen_shows_the_condition(core):
    """Wren's status line on the skills screen, poisoned."""
    sess = the_whole_camp(core, SMOKE)
    open_the_pause_menu(sess)
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "skills-conditions", core, "Wren's skills screen, poisoned")
