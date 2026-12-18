"""A box closed by A or on its own, the waits inside one, and `Wait`.

The cases, from the tester's "Commands", go to the workshop, map 24, show
their box and set variable 2231 once the page goes past it:

    close          three lines, closed by A: with a direction held the
                   hero does not move while the box is up, which is
                   `Game_Player::UpdateNextMovementAction`'s guard
    auto-close-1   the same with `\\|\\^` at the end: a second's pause after
                   the last letter, and the box closes on its own
    auto-close-3   with three pauses
    waits          `\\.`, `\\|` and `\\!` in the middle: a quarter of a
                   second, a second, and until a key, with what is written
                   so far on screen; an A does not cut a timed wait
    wait           variable 2232, `Wait` of two seconds, and 2233

RM2k types a box a letter at a time and stops at each wait —the console
too since 2026-10-20, `runtime/message_pace.s`—, and reads the pauses of
the tail after the box's last letter. They came from A Blurred Line's
suite, in the ports, on 2026-11-29, where they were `close`, `close-right`,
`auto-close`, `auto-close-3`, `waits` and `wait` on its maps 7 and 73, and
`test_cores.py` ran `close` and `waits` in both cores, which every test
here does.
"""

import pytest

from rm2k_snes_harness import golden

from workshop import arrived, same

# A second, in ticks: RPG_RT's pause.
PAUSE = 61


def typed(sess, limit=300):
    sess.until("the box typed", sess.box_up, limit)


@pytest.mark.parametrize("held", ((), ("right",)))
def test_a_box_closed_by_a_and_the_pad_held(core, held):
    sess = arrived(core, "close")
    cell = sess.cell()
    for _ in range(300):
        if sess.box_up():
            break
        sess.advance(*held)
    else:
        raise AssertionError("the box was not typed")
    sess.run(40, holding=held)
    assert sess.cell() == cell, "the hero walked with a box up"
    assert not sess.variable(2231), "the page went on with the box up"
    if not held:
        golden("close-open", sess.image(), core)
    sess.press("a")
    sess.until("the page past the box", lambda: sess.variable(2231), 60)
    assert not sess.byte("msg_open")


def closes_after(core, case):
    """Ticks from the box typed whole to the window closed on its own."""
    sess = arrived(core, case)
    typed(sess)
    start = sess.tick
    sess.until("the box closed on its own",
               lambda: not sess.byte("msg_open"), 600)
    assert sess.variable(2231) or sess.running_a_page()
    return sess.tick - start


def test_a_box_closes_on_its_own_after_its_pauses(core):
    one, three = closes_after(core, "auto-close-1"), closes_after(core, "auto-close-3")
    assert PAUSE <= one <= PAUSE + 2, (
        "one pause closed the box %d ticks after its last letter" % one)
    assert three - one == 2 * PAUSE, (
        "three pauses took %d ticks more than one, and not two seconds"
        % (three - one))


def test_the_waits_in_the_middle_of_a_box(core):
    sess = arrived(core, "waits")
    sess.until("the box typing", lambda: sess.byte("msg_open"), 120, seen=True)
    # Each stop is the screen unchanged for ten ticks: (its first tick, its
    # screen, how long it lasted). The A goes in during the second, the
    # timed second, which it must not cut; the third waits for a key.
    stops, last, still = [], sess.image(), 0
    for _ in range(400):
        sess.advance()
        image = sess.image()
        if same(image, last):
            still += 1
            if still == 10:
                stops.append([sess.tick - 10, image, 10])
                if len(stops) == 2:
                    sess.press("a")
                    still += 2
            elif still > 10:
                stops[-1][2] = still
        else:
            still = 0
        last = image
        # The third is the key's: its arrow blinks every 20 ticks.
        if len(stops) == 3:
            break
    else:
        raise AssertionError("the box stopped %d times, and not three" % len(stops))
    assert stops[1][2] >= PAUSE - 5, (
        "the second's wait lasted %d ticks with an A in it" % stops[1][2])
    for (_, image, _), name in zip(stops, ("quarter", "second", "key")):
        golden("waits-" + name, image, core)
    assert not sess.variable(2231)
    sess.press("a")
    typed(sess)
    sess.run(10)
    golden("waits-end", sess.image(), core)
    sess.press("a")
    sess.until("the page past the box", lambda: sess.variable(2231), 60)


def test_a_wait_waits(core):
    sess = arrived(core, "wait")
    sess.until("before the wait", lambda: sess.variable(2232), 120)
    start = sess.tick
    sess.until("after the wait", lambda: sess.variable(2233), 300)
    took = sess.tick - start
    assert 119 <= took <= 121, "`Wait` of two seconds took %d ticks" % took
