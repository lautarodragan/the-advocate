"""L and R: R raises the hero's speed and L lowers it, from 1 to 6.

It is not RM2k's —the book's divergence "The hero's speed with L and R",
and `hero_speed_keys.s` in the runtime—. What is measured is what is seen:
**how many frames the hero takes to cross a cell** with the pad, from when
the step starts until it arrives. RM2k crosses a cell in 256 units at
`1 << (1 + speed)` per frame: 64, 32, 16, 8, 4 and 2 frames from speed 1
to 6. A port without them is `test_no_speed_keys.py`.

The reckoning is in hardware frames and not in ticks: the step moves forward
once per turn of the loop, and on the clearing, standing still with nothing
in front, each turn is one frame. The case `speed` puts the hero there, at
(10, 3), with the bush two cells up: one cell up is always free.

It came from A Blurred Line's `tests/rpgmaker/test_speed_with_l_and_r.py`,
in the ports, on 2026-11-30, where it pressed the keys on its map 6.
"""

from play import boot, choice_ready, run_case, talk_to

CLEARING = 4
YARD = 29
GAME_SPEED = 4

# What a cell takes at each speed, from RM2k.
FRAMES = {v: 256 // (1 << (1 + v)) for v in range(1, 7)}


def press(sess, button, times=1):
    """`times` presses of `button`, one frame held and one released each: the
    ROM looks at the edge on every frame. A few ticks go first: right after
    the boot the first press is lost, as the board's A is (`talk_to`)."""
    sess.run(5)
    for _ in range(times):
        sess.console.hold(button)
        sess.console.run(1)
        sess.console.hold()
        sess.console.run(1)


def frames_per_cell(sess, direction="up", cap=300):
    """How many frames the pad's next step in `direction` takes, counting
    from the frame in which it starts —`begin_step` already moves forward in
    that one— up to the one it arrives on. It is released on starting: a step
    is not cut off halfway through a cell."""
    sess.console.hold(direction)
    for _ in range(cap):
        sess.console.run(1)
        if sess.byte("step_left"):
            break
    else:
        raise AssertionError("the hero did not start walking")
    sess.console.hold()
    frames = 1
    while sess.byte("step_left"):
        sess.console.run(1)
        frames += 1
        assert frames < cap, "the step did not finish"
    return frames


def on_the_clearing(sess):
    """The tester's `speed`, chosen, until the player has control on the
    clearing's cell."""
    run_case(sess, "speed")
    sess.until("control on the clearing",
               lambda: sess.map_() == CLEARING and sess.has_control(), 600)
    assert sess.cell() == (10, 3)
    return sess


def test_untouched_it_walks_at_the_games(core):
    sess = on_the_clearing(boot(core))
    assert frames_per_cell(sess) == FRAMES[GAME_SPEED]


def test_r_raises_and_l_lowers_up_to_the_caps(core):
    """From the starting 4: R once is 5, twice 6, and five times stays at 6;
    L once is 3, three times 1, and five times stays at 1."""
    for button, times, speed in (("r", 1, 5), ("r", 2, 6), ("r", 5, 6),
                                 ("l", 1, 3), ("l", 3, 1), ("l", 5, 1)):
        sess = on_the_clearing(boot(core))
        press(sess, button, times)
        frames = frames_per_cell(sess)
        assert frames == FRAMES[speed], (
            "with %d presses of %s the hero crosses the cell in %d frames, and "
            "at speed %d it is %d"
            % (times, button.upper(), frames, speed, FRAMES[speed]))
        assert sess.byte("FAR_HERO_SPEED") == GAME_SPEED, \
            "L and R touched the game's speed, which is the one that travels in the save"


def test_from_the_cap_one_press_already_changes(core):
    """With the game at 6 and two earlier R presses that did nothing, one L
    already lowers to 5: the bonus is recomputed from what it walks at, it
    does not accumulate."""
    sess = on_the_clearing(boot(core))
    # Poked, not played, as `test_speed.py` does: in the game only a route's
    # speed commands change it; what is asked is the keys' arithmetic.
    sess.put_byte("FAR_HERO_SPEED", 6)
    press(sess, "r", 2)
    press(sess, "l")
    assert frames_per_cell(sess) == FRAMES[5]


def test_it_goes_on_after_changing_map(core):
    """R pressed on the meadow, before the tester's teleport: the clearing
    walks with it."""
    sess = boot(core)
    press(sess, "r")
    on_the_clearing(sess)
    assert frames_per_cell(sess) == FRAMES[5]


def test_the_route_walks_at_the_games_and_then_returns(core):
    """`route-speed`, on the yard, raises the game's speed to 5 with 28,
    takes three steps, lowers it to 4 with 29 and takes two more. With two
    R presses before it, a bonus of +2, the route walks the same as without
    it —4 frames per cell at 5, 8 at 4— and the pad, when it finishes, at
    4 + 2."""
    sess = boot(core)
    press(sess, "r", 2)
    run_case(sess, "route-speed")
    sess.until("on the yard", lambda: sess.map_() == YARD, 600)
    # Counted in ticks, not frames: the yard is not the clearing, and the
    # turn of the loop the route starts on can take two frames there —it
    # did once the test game had five parallel common events to look at
    # every turn, on 2026-11-30—. The step moves once per turn either way.
    steps = []
    frames, before = 0, 0
    for _ in range(900):
        sess.advance()
        now = sess.byte("step_left")
        if now:
            frames += 1
        elif before:
            steps.append(frames + 1)
            frames = 0
        before = now
        if len(steps) == 5:
            break
    assert steps == [FRAMES[5], FRAMES[5], FRAMES[5], FRAMES[4], FRAMES[4]], (
        "the route's steps took %s turns: with the bonus inside they would "
        "be at 6 and 6" % steps)
    sess.until_control()
    assert sess.byte("FAR_HERO_SPEED") == GAME_SPEED
    assert frames_per_cell(sess) == FRAMES[6], \
        "when the route finished, the pad did not go back to the bonus"


def test_with_a_box_open_it_does_nothing(core):
    """The tester's board open, its choice on screen: R changes nothing."""
    sess = boot(core)
    talk_to(sess, "down")
    sess.until("the board's choice", lambda: choice_ready(sess), 600)
    assert sess.byte("msg_open"), "the choice is up and no box is open"
    press(sess, "r", 3)
    assert sess.byte("FAR_SPEED_BONUS") == 0, \
        "R changed the speed with a box open"
