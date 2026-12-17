"""A song asked for while another fades, with an `irq_music` at every point
of its start where one can land: the fade is the song's that goes, and none
of it may reach the one that comes.

With the MSU-1 the fade lowers the track's volume, which is one register for
whatever track plays. Until 2026-12-17 the new track was on some
instructions before the old song's fade was off: an IRQ in between wrote the
fade's volume over it, and the whole song played that quiet; and if it was
the fade's last frame, it cut the new song. The gap is some thirty cycles of
a frame's sixty thousand, so here the IRQ is forced in it —`forced_irq.py`—.

The interlude's conductor, map 210, asks for a song over a fade-out, for the
same one over its own, for one over a fade-in, and starts a battle over a
fade-out, whose song is the database's. With the volume nowhere to be read
—`MSU_VOLUME` is written only—, the core's audio is listened to: forced, the
new song has to sound as loud as it does without forcing.
"""

from array import array

import numpy
import pytest

from forced_irq import Forced, forced_copy
from msu_card import card, far
from play import boot, choose, go_to, walk_and_talk

INTERLUDE = 210
ANOTHER, THE_SAME, OVER_A_FADE_IN, A_BATTLE = range(4)
# A song's start, from its track to the IRQs back on.
STRETCHES = (("msu_start", "msu_start::fails"),
             ("music_start_level", "music_start_level::no_track"),
             ("msu_track_on", "msu_track_on::on"))
STORES = ("MSU_PLAYING",)
# How much of the new song is listened to, in frames, and how close the two
# levels have to be. Of the same track from its start, they are the same but
# for the resampling's phase; the fade had it at a tenth to two thirds.
LISTENED = 90
CLOSE = (0.95, 1.05)
# Below this nothing plays.
AUDIBLE = 250


def at_the_conductor(core, rom, msu=True):
    """The cartridge at `rom` played up to the conductor's choice."""
    sess = boot(core, rom=rom, msu=msu)
    assert bool(far(sess, "MSU_HAS")[0]) == msu
    go_to(sess, "Interlude")
    sess.until_control()
    assert sess.map_() == INTERLUDE
    walk_and_talk(sess, "up")
    return sess


def until_the_new_song(sess, option, each=lambda: None):
    """Frames from the choice until the fade has begun and is off: the new
    song has started."""
    choose(sess, option)
    for _ in range(300):
        sess.console.run(1)
        if sess.byte("bgm_fade"):
            break
    else:
        raise AssertionError("no fade began")
    for _ in range(900):
        each()
        sess.console.run(1)
        if not sess.byte("bgm_fade"):
            return
    raise AssertionError("the fade never ended")


def loudness(sess):
    """The RMS of the LISTENED frames that follow."""
    sess.console.audio = bytearray()
    sess.console.run(LISTENED)
    heard = numpy.asarray(array("h", bytes(sess.console.audio)), float)
    return float(numpy.sqrt(numpy.mean(heard * heard)))


@pytest.mark.parametrize("option", (ANOTHER, THE_SAME, OVER_A_FADE_IN,
                                    A_BATTLE),
                         ids=("another", "the-same", "over-a-fade-in",
                              "a-battle"))
def test_a_song_over_a_fade_plays_at_its_own_volume(tmp_path, core, option):
    sess = at_the_conductor(core, card(tmp_path / "plain"))
    until_the_new_song(sess, option)
    assert far(sess, "MSU_PLAYING")[0], "no track plays: nothing is measured"
    plain = loudness(sess)
    assert plain >= AUDIBLE, "the new song does not sound: %.0f" % plain

    forced = Forced(card(tmp_path / "forced"), *STRETCHES, stores=STORES)
    sess = at_the_conductor(core, forced.rom)
    forced.arm(sess)
    until_the_new_song(sess, option)
    seen = forced.seen(sess)
    assert any(times for _, times, _ in seen), "no IRQ was forced: %r" % seen
    level = loudness(sess) / plain
    assert CLOSE[0] <= level <= CLOSE[1], (
        "with an IRQ as it starts, the new song plays at %.2f of its volume: "
        "the old one's fade reached it. Forced: %r" % (level, seen))


def test_the_fades_last_frame_does_not_cut_the_new_song(tmp_path, core):
    """The same, with the fade one step from its end when the song is asked
    for. That it falls on that very frame is timing, so the level is held
    there from outside: two steps before each frame's own IRQ, which leaves
    one for the forced one."""
    forced = Forced(card(tmp_path / "forced"), *STRETCHES, stores=STORES)
    sess = at_the_conductor(core, forced.rom)
    forced.arm(sess)

    def hold():
        if sess.byte("bgm_fade"):
            two = 2 * sess.word("bgm_step")
            sess.console.write_ram(sess._ram("bgm_level"),
                                   [two & 0xFF, two >> 8])
    until_the_new_song(sess, ANOTHER, hold)
    seen = forced.seen(sess)
    assert any(times for _, times, _ in seen), "no IRQ was forced: %r" % seen
    assert far(sess, "MSU_PLAYING")[0], (
        "the old song's fade cut the new one's track. Forced: %r" % seen)
    heard = loudness(sess)
    assert heard >= AUDIBLE, "the new song does not sound: %.0f" % heard


def test_without_a_track_the_old_song_fades_until_it_is_silent(tmp_path, core):
    """The other side of when the fade goes off: without the MSU-1 the old
    song sounds on while the new one's samples go up, and with its fade
    already off it would jump back to its full volume."""
    copy = forced_copy(tmp_path / "copy", ("music_start_level",
                                           "music_start_done"),
                       reads=("music_off", "bgm_fade"))
    sess = at_the_conductor(core, copy.rom, msu=False)
    copy.arm(sess)
    until_the_new_song(sess, ANOTHER)
    on = [(name, fade) for name, times, off, fade in copy.seen(sess)
          if times and not off]
    assert on, "no IRQ found the old song on: %r" % copy.seen(sess)
    assert all(fade for _, fade in on), (
        "the old song is still on and its fade is off: %r" % on)
    assert not sess.byte("music_off"), "the new song does not play"
