"""A sound effect a map asks for on arriving, before it has gone up.

A teleport's effects wait past the fade and go up in the idle end of the
game's ticks —`upload_placed` in the runtime's audio_package.s—, and one
asked for before its turn goes up whole in the tick that asks,
`effect_now_l`: the picture stops for as long as it takes. The case is A
Blurred Line's race, where a crash in a lap's first second stopped three times.

The porch and the lobby, maps 900 and 901, are the same bare room, whose
Crier rings the belfry's `Bell` from an autostart page, on the first ticks the
map is shown.
The porch is as every map; the lobby is in the project's `[sound_effects]
effects_uploaded_on_entry`, so its effects go up before it is shown and the
entry takes as long as they take.

Frame by frame and not tick by tick, since the stop is inside one tick: until
2026-12-25 "an effect that waited is heard some thirteen frames late" was a
recording that started with the tick, whose first frames are the upload. What
is late is the tick; the effect is heard on the frame the ROM starts it.
"""

import json
import os

import numpy
import pytest

from msu_card import card, far
from play import boot

PORCH, LOBBY = 900, 901
BELL = "Bell"
# What counts as heard, of 32768.
AUDIBLE = 200
# How many frames a map takes to arrive and ring, at most.
ARRIVES = 900
# How many frames after the ROM starts an effect it may be heard: the one it
# starts on, and the next if it starts near its end.
HEARD_WITHIN = 2
# The console's frames a second, NTSC.
FRAME_RATE = 60.0988


def _place(sess):
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as f:
        return json.load(f)["srcn"][BELL]


def _started(sess):
    state = far(sess, "SE_FRAMES", 12)
    return bool(state[0] or state[1])


def arrival(sess, map_, hold=False):
    """Goes to `map_` as a door does and runs it, frame by frame, until its
    bell is heard. With `hold`, the uploads are stopped from outside as soon
    as the bell waits for its own, which is what a map whose ticks have no
    time to spare does. Returns a dict:

    * `lit`: how many frames after the door the map was first seen;
    * `waiting_lit`: whether the bell was still waiting on that frame;
    * `stop`: how many frames the longest tick lasted since then, which is
      the one that rang the bell if it had to go up;
    * `heard`: how many frames after the one before the bell started its
      first sample above AUDIBLE came, a fraction;
    * `before`: the loudest sample from the door to there.
    """
    place = _place(sess)
    console = sess.console
    console.hold()
    since = len(console.audio)
    sess.go_to_map(map_, 10, 10, ticks=0)

    def waits():
        return far(sess, "FAR_WANTS", place + 1)[place] == 3

    lit = at = None
    ticks, length, stop = sess.word("ticks"), 0, 0
    for frame in range(ARRIVES):
        before = len(console.audio)
        console.run(1, draw=False)
        length += 1
        if sess.word("ticks") != ticks:
            stop = max(stop, length) if lit is not None else 0
            ticks, length = sess.word("ticks"), 0
        if sess.map_() != map_:
            continue
        if hold and waits():
            sess.put_byte("PKG_PENDING", 0)
        if lit is None and sess.byte("brightness"):
            lit, waiting = frame, waits()
        if _started(sess):
            # The interrupt starts it, in the tick that rang or in the next.
            at, stop = before, max(stop, length)
            break
    assert at is not None, "map %d's bell never started" % map_
    console.run(60, draw=False)

    def mono(audio):
        both = numpy.frombuffer(bytes(audio), dtype="<i2").astype(float)
        return numpy.abs(both[0::2] + both[1::2])

    loud = numpy.nonzero(mono(console.audio[at:]) > AUDIBLE)[0]
    assert len(loud), "map %d's bell started and nothing was heard" % map_
    return dict(lit=lit, waiting_lit=waiting, stop=stop,
                heard=loud[0] / (console.sample_rate() / FRAME_RATE),
                before=mono(console.audio[since:at]).max())


@pytest.fixture(params=[False, True], ids=["rom", "msu"])
def arrives(request, tmp_path, core):
    """`arrival`, on a game just booted, without MSU-1 and with it."""
    def go(map_, hold=False):
        how = {}
        if request.param:
            how = dict(rom=card(tmp_path / ("card-%d" % map_)), msu=True)
        seen = arrival(boot(core, **how), map_, hold)
        print("map %d: %s" % (map_, seen))
        assert seen["before"] < AUDIBLE, (
            "something sounded before the bell: the case does not hear it")
        return seen
    return go


def test_an_effect_that_waited_is_heard_as_soon_as_it_is_up(arrives):
    """The porch, with nothing of the bell up when it rings: the tick that
    rings it lasts what the upload does, and it is heard right then."""
    seen = arrives(PORCH, hold=True)
    assert seen["waiting_lit"] and seen["stop"] > 1, (
        "the bell was up before it rang: the case measures nothing (%s)"
        % seen)
    assert seen["heard"] < HEARD_WITHIN, (
        "the bell was heard %.1f frames after the ROM started it"
        % seen["heard"])


def test_a_listed_map_is_shown_with_its_effects_up(arrives):
    """The lobby: its bell is up when the map is first seen, and ringing it
    does not stop the picture."""
    seen = arrives(LOBBY)
    assert not seen["waiting_lit"], (
        "the lobby was shown with its bell still to go up")
    assert seen["stop"] == 1, (
        "a tick lasted %d frames with the lobby shown" % seen["stop"])
    assert seen["heard"] < HEARD_WITHIN, (
        "the bell was heard %.1f frames after the ROM started it"
        % seen["heard"])
