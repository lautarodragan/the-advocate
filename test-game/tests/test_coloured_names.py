"""The escapes in an actor's name, which RPG_RT reads in the box that writes
it: it puts the names in the text before it reads the text's escapes. The
Longing Ribbon calls an actor `\\C[6]Not Lea` and the next one `rned`
—twelve letters is what the editor takes—, and its battles' menu says
`\\N[2]\\N[3]`: "Not Learned", in grey. And it cuts a code anywhere between
two names, `Rage \\C` and `[0]Cost`.

The cartridge read none: a renamed actor's letters came out one by one and
each was drawn. See `escape_feed` in `runtime/actor_names.s`.

The case `coloured-names` shows a box with its codes written in it; then
renames eight actors, and shows a box that says the same with their names:
one whole code, one cut before its bracket, one cut after its backslash, one
whose other half is the box's own letters, and a speed and a wait. Then a
choice with the names in its options. `coloured-names-battle` has a troop's
page say two of them, plain, as the battle draws every box; and the labels,
map 835, on the cartridge `study`, is two windows of RPG Maker 2000 PLUS's
`ShowWindow`, one with each.

What nobody checks: a name in a `ShowWindow` longer than the letter the
converter measures it as, which is cut —the line's cells are the
converter's—, and a name with an escape the box drops, `\\$` or `\\_`.

Seen red with `NAME_ESCAPES` at 0, which is the runtime as it was.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session, engine, golden

from battle import Fight, lines, until_the_battle
from play import playing

STUDY, LABELS = 100, 835
TYPING = 2
# The message window, at the top so as not to cover the hero, and a one-line
# `ShowWindow`.
WINDOW = 80
ROWS = 32


def typed(sess):
    """Waits for the next box to be typed, whole, and answers the ticks it
    took from when its window was up."""
    sess.until("a box being typed",
               lambda: sess.byte("MSG_TYPE") == TYPING, 300)
    ticks = 0
    while not (sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload")):
        sess.advance()
        ticks += 1
        assert ticks < 600, "the box is not over"
    # A few ticks more, so that what follows the letters is up.
    for _ in range(30):
        sess.advance()
    return ticks


def rows(image, top, bottom):
    return image.crop((0, top, 256, bottom)).tobytes()


def test_a_box_with_the_names_is_the_box_with_their_text(core):
    sess = playing(core, "coloured-names")
    ticks = typed(sess)
    written = rows(sess.image(), 0, WINDOW)
    sess.press("a")
    assert typed(sess) == ticks, "the names' speed or their wait"
    image = sess.image()
    assert rows(image, 0, WINDOW) == written
    golden("coloured-names", image, core)


def test_a_choice_has_the_colours_and_the_menu_the_name_as_written(core):
    sess = playing(core, "coloured-names")
    for _ in range(2):
        typed(sess)
        sess.press("a")
    typed(sess)
    # Down, which draws the options again.
    sess.press("down")
    for _ in range(30):
        sess.advance()
    golden("coloured-names-choice", sess.image(), core)
    sess.press("a")
    sess.until("the case over", sess.has_control, 300)
    # The text screens draw a name plainly, as RPG_RT's.
    sess.choose("b")
    sess.screen_up()
    golden("coloured-names-menu", sess.image(), core)


def test_a_troops_page_says_them_without_the_codes(core):
    sess = playing(core, "coloured-names-battle")
    until_the_battle(sess)
    f = Fight(sess)
    for _ in range(1500):
        if f.word(sess.symbol("BA_PAGE_MSG")) != 0xFFFF:
            break
        sess.console.run(1)
    sess.console.run(8)
    said = [r.strip() for r in lines(sess, engine.BA_PAGE_MSG_ROW0, 4)]
    assert [r for r in said if r] == ["Not Learned, +20% Attack."]


def test_a_window_reads_them_too(core):
    sess = Session(core, on="study")
    sess.until("the study", lambda: sess.map_() == STUDY, 600)
    sess.until("its windows", lambda: sess.byte("SW_SHOWN"), 600)
    sess.press("b")
    sess.until("the study left", sess.has_control, 600)
    sess.go_to_map(LABELS, 10, 10)
    sess.until("the labels", lambda: sess.byte("SW_SHOWN")
               and sess.byte("SW_CUR") == 0xFF
               and not sess.byte("SW_UPLOAD"), 600)
    sess.run(20)
    image = sess.image()
    golden("coloured-names-window", image, core)
    assert rows(image, ROWS, 2 * ROWS) == rows(image, 0, ROWS)
