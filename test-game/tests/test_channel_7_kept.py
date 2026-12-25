"""What channel 7 draws by HDMA is still there on the frame a vblank ran past
its end.

`vram_drain` zeroes a pose's empty tiles with a DMA on channel 7, and what
asks for its HDMA —a hole in the dark, the hero's feet in a bush, a
picture's shadow— points it back at its table later in the same vblank. One
that ran past its end does not get there, and HDMAEN still has the channel on:
the frame read `pose_zero`, a zero, as its table, and so did the next ones
until a vblank did get there. The light went out for a
frame, the feet were whole and the shadow was not there. Seen on Vampires
Dawn's map 201, one frame in some minutes walking: see
`tasks/what-channel-7-draws-goes-out-for-a-frame-when-a-vblank-runs-past.md`
in the tasks repository.

**The scene**, on the `test-channel-7` cartridge, whose probe's `VBLANK_STALL`
makes every vblank run past: the hero turns on the spot, between two who
are in his way, which uploads a pose a turn and moves nothing else. **Each
frame is one of his two looks**, as they are with no stall. In the
thicket he is in the bush, between the fourth and the fifth; in the cellar,
under the Lamplighter's light.

A shadow has no scene here, for lack of a map with one: it is the same
channel, kept by the same lines.
"""

import pytest

from rm2k_snes_harness import Session

from play import close_the_boxes, step, walk_and_talk

PROBE = "test-channel-7"
THICKET, CELLAR = 40, 830
# A line no vblank gets to: the stall ends on the next frame's first.
PAST = 262
TURNS = 6


def at(core, case, map_):
    sess = Session(core, case=case, on=PROBE)
    sess.until("on the map", lambda: sess.map_() == map_, 600)
    sess.until_control()
    return sess


def between_two_in_the_bush(core):
    sess = at(core, "thicket", THICKET)
    step(sess, "left", 2)
    step(sess, "up", 4)
    assert sess.cell() == (11, 3) and sess.byte("BUSH_WIN")
    return sess


def under_the_light(core):
    sess = at(core, "cellar", CELLAR)
    walk_and_talk(sess, "right")
    sess.until("the light", lambda: sess.byte("HOLE_LIT"), 600)
    close_the_boxes(sess)
    sess.until_control()
    return sess


def shot(sess):
    return sess.image().convert("RGB").tobytes()


def turned(sess, way, frames):
    """The frames of a turn, one by one."""
    seen = []
    for frame in range(frames):
        sess.console.hold(*((way,) if frame < 6 else ()))
        sess.console.run(1)
        seen.append(shot(sess))
    return seen


@pytest.mark.parametrize("scene", [between_two_in_the_bush, under_the_light],
                         ids=["bush", "hole"])
def test_a_vblank_past_its_end_leaves_channel_7_its_table(core, scene):
    sess = scene(core)
    cell = sess.cell()
    looks = {way: turned(sess, way, 30)[-1] for way in ("left", "right")}
    assert looks["left"] != looks["right"], "he does not turn"
    sess.put_word("VBLANK_STALL", PAST)
    wrong = []
    for n in range(TURNS):
        way = ("left", "right")[n % 2]
        frames = turned(sess, way, 16)
        wrong += [(n, frame) for frame, seen in enumerate(frames)
                  if seen not in looks.values()]
        assert not wrong, "turns and frames that are neither look: %s" % wrong
        assert frames[-1] == looks[way], "he did not turn %s" % way
    assert sess.cell() == cell, "he walked: this compares nothing"
