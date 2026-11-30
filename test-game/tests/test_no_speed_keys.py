"""A port that turns L and R off: the hero walks at the game's speed.

R raising the hero's speed and L lowering it is not RM2k's —the book's
divergence "The hero's speed with L and R", and `hero_speed_keys.s` in the
runtime—, so a port can turn them off with `--no-speed-keys` in its
cartridge's `flags`: `HERO_SPEED_KEYS` is zero, the main loop does not
call `speed_keys`, and the hero always walks at the game's speed, as in
RM2k. No port does yet; the `no-speed-keys` cartridge is that port.

What is measured is what is seen, as with the keys on: how many frames
the hero takes to cross a cell after three presses of R, from when the
step starts until it arrives. The game's speed is 4, a cell in 256 units
at `1 << (1 + speed)` a frame: 8 frames.

It was A Blurred Line's `test_a_cartridge_turns_them_off_with_no_speed_keys`,
on its `test-special` cartridge, which carried the flag among others;
it moved here on 2026-11-29: `tasks/the-move-the-small-cartridges.md` in
the-advocate-work.
"""

from rm2k_snes_harness import Session

CARTRIDGE = "no-speed-keys"
CLEARING = 4
GAME_SPEED = 4
FRAMES = 256 // (1 << (1 + GAME_SPEED))


def press(sess, button, times):
    """`times` presses of `button`, one frame held and one released each:
    the ROM looks at the edge on every frame."""
    for _ in range(times):
        sess.console.hold(button)
        sess.console.run(1)
        sess.console.hold()
        sess.console.run(1)


def frames_per_cell(sess, direction="up", cap=300):
    """How many frames the pad's next step in `direction` takes, from the
    frame it starts on to the one it arrives on; released on starting, as a
    step is not cut off halfway through a cell."""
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


def test_r_does_nothing_and_the_hero_walks_at_the_games_speed(core):
    sess = Session(core, on=CARTRIDGE)
    assert sess.symbol("HERO_SPEED_KEYS") == 0, (
        "%s was built with L and R: the test does not measure what it says"
        % CARTRIDGE)
    sess.until("control on the clearing",
               lambda: sess.map_() == CLEARING and sess.has_control(), 600)
    press(sess, "r", 3)
    assert sess.byte("FAR_SPEED_BONUS") == 0, \
        "R changed the speed on a cartridge built without L and R"
    frames = frames_per_cell(sess)
    assert frames == FRAMES, (
        "after three presses of R the hero crosses a cell in %d frames, and "
        "at the game's speed it is %d" % (frames, FRAMES))


def test_release_has_them(core):
    """The other side: the cartridge that gets played reads them, so what
    the one above finds is the flag's doing."""
    assert Session(core).symbol("HERO_SPEED_KEYS") == 1
