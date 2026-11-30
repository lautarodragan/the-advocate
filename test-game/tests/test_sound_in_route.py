"""The sound effect inside a forced route: command 35.

In RM2k it plays when the route reaches that step (`Game_Character::
UpdateMoveRoute`, `play_sound_effect`), without costing a frame: the command
that follows runs in the same one. Until 2026-09-27 the converter dropped it.
Now it goes with the effect's index behind it —the same one as `OP_SOUND`— and
the ROM plays it with `sound_play`, on the hero (`sound_hero`) and on an event
(`sound_ev`): they are two paths and each one has its case. The yard's
director runs them, with `Knock`, which the route itself puts in the yard's
audio package:

* `sound-in-route`: the hero, two steps to the right, the effect and another
  step.
* `sound-in-route-event`: the walker, a wait and the effect.
* `sound-in-route-jump`: the hero jumps in place with the effect inside the
  jump, and takes a step. There RM2k does not play it —`BeginMoveRouteJump`
  only adds up the steps up to the `end_jump`— and the converter drops it.

What is looked at is the state of the two effect voices in far RAM
(`SE_FRAMES` and `SE_NEW`, see `sound_effects.s`): an effect starts when the
frames a voice has left go up. It came from A Blurred Line's
`tests/rpgmaker/test_sound_in_route.py`, in the ports, on 2026-11-30, where
the cases were on its map 10 with `Close1`.
"""

import json
import os

from audio import _rom, in_the_rom
from play import playing

EFFECT = ("Knock", 100, 100, 50)


def row(sess, sound=EFFECT):
    """The effect's row of `sound_table`: the sample, the pitch, the volume of
    each side and the frames it lasts. The index comes from `effects.json`,
    which the converter writes next to the cartridge in the order of
    `Songs.sounds`."""
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as a:
        sounds = [tuple(s) for s in json.load(a)["sounds"]]
    k = sounds.index(sound)
    base = in_the_rom(sess.symbol("sound_table")) + 7 * k
    return _rom(sess)[base:base + 7]


def _voices(sess):
    """(frames it has left, sample) of each of the two voices."""
    return [(sess.word(frames), sess.byte(new))
            for frames, new in (("SE_FRAMES", "SE_NEW"), ("SE2_FRAMES", "SE2_NEW"))]


def starts(sess, ticks, look=None):
    """[(tick, sample, frames, whatever `look` returns)] for each effect that
    starts in the next `ticks`."""
    out = []
    before = _voices(sess)
    for tick in range(ticks):
        sess.run(1)
        now = _voices(sess)
        for (c0, _m0), (c1, m1) in zip(before, now):
            if c1 > c0:
                out.append((tick, m1, c1, look(sess) if look else None))
        before = now
    return out


def on_the_yard(core, case):
    """The case chosen, from the tick its map is the yard: the director runs
    on arriving, before the fade is over."""
    sess = playing(core, case)
    sess.until("on the yard", lambda: sess.map_() == 29, 600)
    return sess


def test_on_the_hero_it_sounds_on_its_step(core):
    """It plays once, with `Knock`'s sample and whole, on the tick in which
    the hero finishes the second step and starts the third: the cell is
    already the third one's destination, because the step changes it when it
    starts."""
    sess = on_the_yard(core, "sound-in-route")
    x0 = sess.word("tile_x")
    expected = row(sess)
    seen = starts(sess, 240, look=lambda p: p.word("tile_x") - x0)
    assert len(seen) == 1, (
        "the route asks for one effect and %d played: %s" % (len(seen), seen))
    _tick, sample, frames, cells = seen[0]
    assert sample == expected[0], (
        "sample %d played and Knock's is %d" % (sample, expected[0]))
    lasts = expected[5] | (expected[6] << 8)
    assert lasts - 2 <= frames <= lasts, (
        "Knock lasts %d frames and started with %d" % (lasts, frames))
    assert cells == 3, (
        "the effect goes after the second step and before the third, so it "
        "plays with the third starting: the hero was %d cells along" % cells)
    assert sess.word("tile_x") == x0 + 3, "the route did not finish its steps"


def test_on_an_event_it_sounds(core):
    """It plays once, with `Knock`'s sample: it is `sound_ev`, the events'
    path, which reads the bytecode's operand with the slot in X."""
    sess = on_the_yard(core, "sound-in-route-event")
    expected = row(sess)
    seen = starts(sess, 240)
    assert [m for _t, m, _c, _ in seen] == [expected[0]], (
        "the walker's route asks for Knock (sample %d) and %s started"
        % (expected[0], seen))


def test_inside_a_jump_it_does_not_sound(core):
    """Inside a jump it does not play, and the route goes on: after the jump
    in place it takes its step to the right."""
    sess = on_the_yard(core, "sound-in-route-jump")
    x0 = sess.word("tile_x")
    seen = starts(sess, 240)
    assert seen == [], (
        "the effect goes inside the jump and RM2k does not play it, and %s "
        "played" % (seen,))
    assert sess.word("tile_x") == x0 + 1, (
        "after the jump the route takes a step: the hero is at %d and left "
        "from %d" % (sess.word("tile_x"), x0))
