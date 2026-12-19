"""A `MovePicture` of a picture that goes with the map moves it, by the rule
of RPG Maker 2000's own runtime: the drift, map 450, whose event runs on
arrival.

**The move's place less its `ShowPicture`'s, added to where the picture was
going.** So the first move of the 1, shown at (100, 60) and sent to
(140, 60), lands there; the second, to (140, 70), adds as much again across
and ten down, and lands at (180, 70). The 3, with the screen, goes where each
move says. The camera then pans three cells, and the 2, shown at (100, 90)
and moved to (140, 90), goes forty across on the map, and not to the 140th
pixel of a screen that is no longer where it was. A move that interrupts
another adds to where that one was going, and one back to the `ShowPicture`'s
place adds nothing: the 2 is sent sixty further, and half a second in, "back"
to (100, 90), so it arrives where the first of those two was taking it.

All of it was measured in the `RPG_RT.exe` four games of 2000 ship, under
Wine, with an event like this one; the runtime of 2015 goes to the place on
the screen at the moment of the move, and EasyRPG takes the old one's to stay
where it is. See the task
`a-movepicture-does-not-move-a-picture-fixed-to-the-map` in the tasks
repository: Desert Nightmare's shadow walks past a window that way.

In snes9x and in bsnes. Seen red with the tools before the change: the 1 and
the 2 stayed where they were shown.
"""

from rm2k_snes_harness import golden

from play import boot, go_to

STEP = 2940
# The highest number is in slot 0.
ONE, TWO, THREE = 2, 1, 0


def place(sess, slot):
    """Slot `slot`'s corner: the map's pixels for one that goes with it."""
    return tuple(int.from_bytes(sess.console.ram(sess._ram(name) + 2 * slot, 2),
                                "little") for name in ("PIC_X", "PIC_Y"))


def test_a_picture_with_the_map_moves_by_what_the_move_says(core):
    sess = boot(core)
    go_to(sess, "Drift")

    def at_step(step):
        sess.until("step %d" % step, lambda: sess.variable(STEP) == step, 900,
                   seen=step in (3, 6))
        return {slot: place(sess, slot) for slot in (ONE, TWO, THREE)}

    def gone(a, b, slot):
        return (b[slot][0] - a[slot][0], b[slot][1] - a[slot][1])

    shown = at_step(1)
    assert gone(shown, at_step(2), ONE) == (40, 0)
    twice = at_step(3)
    assert gone(shown, twice, ONE) == (80, 10), "the second move adds to the first"
    # With the screen, four fifths of RM2k's forty and no more the second time.
    assert gone(shown, twice, THREE)[0] == 32
    golden("drift-moved-twice", sess.image(), core)
    panned = at_step(4)
    assert gone(twice, panned, TWO) == (0, 0), "the camera moves no picture of the map's"
    moved = at_step(5)
    assert gone(panned, moved, TWO) == (40, 0), "from where the pan left the camera"
    assert gone(moved, at_step(6), TWO) == (60, 0), "to where the cut move was going"
    golden("drift-panned", sess.image(), core)
