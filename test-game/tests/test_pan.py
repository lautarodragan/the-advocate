"""`PanScreen`: the camera moved without the hero moving, and back.

The cases, from the tester's "Commands", go to the workshop, map 24, whose
40x30 leave the camera room on every side, and wait half a second:

    pan        two cells right, waited for, then variable 2220 set; and
               back, waited for, then 2221
    pan-zero   2222 set, a return with wait with the camera already in its
               place, and 2223 set
    pan-rain   the rain on, and two cells right: the drops are stuck to the
               map and go with the camera

A return that has nothing to do takes no frame: the page goes on in the
same tick. Seen red in A Blurred Line with the old `rts`, which took one.
They came from its suite, in the ports, on 2026-11-29, where they were
`pan`, `pan-returns`, `pan-zero` and `pan-rain` on its map 6.
"""

from rm2k_snes_harness import golden

from workshop import arrived

CELLS = 2


def test_the_camera_pans_and_returns_waited_for(core):
    sess = arrived(core, "pan")
    start = sess.word("camera_x")
    hero = sess.cell()
    there = back = None
    for _ in range(300):
        sess.advance()
        camera = sess.word("camera_x")
        if there is None and camera == start + 16 * CELLS:
            there = sess.tick
            assert sess.cell() == hero, "the hero moved"
            golden("pan", sess.image(), core)
        if sess.variable(2220) and there is None:
            raise AssertionError("the page went on with the camera at %d, "
                                 "short of %d" % (camera, start + 16 * CELLS))
        if there is not None and back is None and camera == start:
            back = sess.tick
        if sess.variable(2221):
            break
    assert there is not None, "the camera never got two cells right"
    assert back is not None and back <= sess.tick, (
        "the page went on before the camera was back")


def test_a_return_with_nothing_to_do_takes_no_tick(core):
    sess = arrived(core, "pan-zero")
    for _ in range(300):
        if sess.variable(2222):
            break
        sess.advance()
    assert sess.variable(2223), (
        "the return with the camera in its place took a tick: 2223 is not "
        "set on the tick 2222 was")


def test_the_rain_goes_with_the_camera(core):
    sess = arrived(core, "pan-rain")
    sess.until("the pan over", sess.has_control, 300, seen=True)
    golden("pan-rain", sess.image(), core)
