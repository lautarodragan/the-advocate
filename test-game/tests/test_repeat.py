"""A held arrow in the pause menu moves the cursor by itself:
`Input::IsRepeated`.

RM2k —and EasyRPG, `src/input.cpp`— fires it on the frame it is pressed,
again 23 frames later, and from there every 4. `arrows_repeat` does it in
`control.s`, inside `read_pad`, so every screen that looks at the arrows'
edge carries it; here it is the pause menu, opened on the meadow. The slot
screen's, which does not wrap, is in `test_save.py`; that the key input
with wait does **not** repeat is `test_holding_a_direction_does_not_answer`
in `test_key.py`.

Counted in hardware frames: the repeat counts laps of `read_pad`, which the
menu runs once a vblank. A Blurred Line's, in the ports, until 2026-11-29.
"""

from play import boot, screen_opened, tap

# `REPEAT_WAIT` and `REPEAT_EVERY` from `control.s`, EasyRPG's and the ones
# measured in RPG_RT.
WAIT = 23
EVERY = 4


def menu(core):
    """The game booted and the pause menu open on the meadow."""
    sess = boot(core)
    for _ in range(6):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()
    return sess


def frames_it_moves_on(sess, frames, *buttons):
    """The frames, from the first with `buttons` held, on which the menu's
    cursor changed."""
    sess.console.hold(*buttons)
    moves, before = [], sess.byte("title_sel")
    for n in range(frames):
        sess.console.run(1)
        now = sess.byte("title_sel")
        if now != before:
            moves.append(n)
            before = now
    return moves


def test_holding_down_moves_on_press_at_23_and_every_4(core):
    """Three seconds holding down: the first move on the edge's frame, the
    second 23 frames later, and the rest every 4; the menu wraps around
    while repeating, like EasyRPG's `endless_scrolling`."""
    sess = menu(core)
    moves = frames_it_moves_on(sess, 180, "down")
    assert moves, "holding down did not move the cursor"
    first = moves[0]
    assert moves == [first] + list(range(first + WAIT, 180, EVERY)), (
        "it moved on frames %s" % moves)


def test_up_repeats_the_same(core):
    """The same count with up: the counter is shared by the four arrows."""
    sess = menu(core)
    moves = frames_it_moves_on(sess, 60, "up")
    first = moves[0]
    assert moves == [first] + list(range(first + WAIT, 60, EVERY)), (
        "it moved on frames %s" % moves)


def test_releasing_cuts_and_the_wait_starts_over(core):
    """Releasing in the middle of the repeat leaves nothing going, and
    pressing again waits the whole 23 frames again."""
    sess = menu(core)
    frames_it_moves_on(sess, 40, "down")
    assert frames_it_moves_on(sess, 60) == [], "it kept moving when released"
    moves = frames_it_moves_on(sess, 40, "down")
    first = moves[0]
    assert moves == [first] + list(range(first + WAIT, 40, EVERY)), (
        "it moved on frames %s" % moves)


def test_held_b_does_not_repeat(core):
    """B is not an arrow: held, it closes the menu once and does not open it
    again, which it would if it repeated —the map opens the menu on B's
    edge—."""
    sess = menu(core)
    sess.console.hold("b")
    for _ in range(120):
        sess.console.run(1)
    sess.console.hold()
    assert not sess.byte("menu_open"), "held B opened the menu again"
