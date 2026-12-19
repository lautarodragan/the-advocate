"""A song on one side, with the MSU-1 and without it.

A `PlayBGM`'s balance moves the song to a side. The SPC700 has a volume for
each; the MSU-1 one for both, so there the balance is in the track: a song
has one at each tempo and balance the game asks for, and the ROM picks it
when the song **starts**, `msu_track_pick` in runtime/bgm_level.s. Until
2026-12-19 every track played centred. As with the tempo —see
`test_msu_tempos.py`—, a `PlayBGM` that only changes the balance of the song
that plays does not change its track.

On the side stage, map 601: below the landing a soundman plays `Estro4-2` in
the middle, at balance 10, at 10 and tempo 80, or at 90; on the left a fader
fades it out; on the right a pest's Wisp has 1 HP, and behind there is a save
point.

Which track starts is heard, with the card's tracks turned into tones, one
each. That the build's own tracks are on their side is heard too, with them.
"""

import json
import os
from array import array

import numpy
import pytest

import audio
from battle import Fight, until_the_battle
from msu_card import TRACK_HEADER, TRACK_RATE, card, tracks_of
from play import (CONTINUE, boot, choose, forget_saves, go_to, pass_title,
                  save_at_the_save_point)
from rm2k_snes_harness import cartridge
from test_battle_silence import options, song, with_and_without
from test_msu_tempos import heard, is_near, talk, tone

SIDE_STAGE, LANDING = 601, (10, 9)
SONG = "Estro4-2"
# The soundman's options, and the (tempo, balance) of each.
CENTRE, LEFT, SLOW_LEFT, RIGHT = range(4)
ASKED = {CENTRE: (100, 50), LEFT: (100, 10), SLOW_LEFT: (80, 10),
         RIGHT: (100, 90)}
# Each one's tone, in Hz, far apart and none a multiple of another.
TONES = {CENTRE: 700, LEFT: 1100, SLOW_LEFT: 1700, RIGHT: 2300}
# How much louder the song is on its side, in dB, at the least. RPG_RT's pan
# is all the way to it at 10 and at 90, and the SPC700's other side off; but
# FluidR3's strings are recorded in stereo, one sample on each side, and a pan
# takes the far one to the middle and no further: 5 dB in a track.
TO_A_SIDE = 4


def tracks():
    """{(tempo, balance): number} of the song's tracks, from the build."""
    with open(os.path.join(cartridge("release").directory,
                           "music.json")) as f:
        of_the_song = next(s for s in json.load(f)["songs"]
                           if s["name"] == SONG)
    return {(t["tempo"], t["balance"]): t["track"]
            for t in of_the_song["tracks"]}


def card_of_tones(directory):
    """The build's card, with the tracks the soundman asks for turned into
    a tone each."""
    sfc = card(directory)
    for option, at in ASKED.items():
        path = "%s-%d.pcm" % (os.path.splitext(sfc)[0], tracks()[at])
        os.unlink(path)
        with open(path, "wb") as f:
            f.write(b"MSU1" + bytes(4) + tone(20, TONES[option]))
    return sfc


def arrived(sess):
    go_to(sess, "Side stage")
    sess.until_control()
    assert (sess.map_(), sess.cell()) == (SIDE_STAGE, LANDING)
    return sess


def with_tones(tmp_path, core):
    return arrived(boot(core, rom=card_of_tones(tmp_path / "card"), msu=True))


def ask(sess, option):
    talk(sess, "down")
    choose(sess, option)
    sess.until_control()


def plays(sess, limit=600):
    """The option whose tone is heard, waiting for one."""
    for _ in range(limit // 12):
        pitch = heard(sess)
        for option, hertz in TONES.items():
            if is_near(pitch, hertz):
                return option
    raise AssertionError("no track of %s is heard" % SONG)


@pytest.mark.parametrize("option", ASKED, ids=[
    "centre", "left", "slow-left", "right"])
def test_a_song_starts_the_track_of_its_balance(tmp_path, core, option):
    sess = with_tones(tmp_path, core)
    ask(sess, option)
    assert plays(sess) == option


def test_another_balance_does_not_start_the_song_over(tmp_path, core):
    """The track that plays goes on; the one asked for starts the next time
    the song does, here after a battle."""
    sess = with_tones(tmp_path, core)
    ask(sess, CENTRE)
    assert plays(sess) == CENTRE
    ask(sess, SLOW_LEFT)
    assert plays(sess) == CENTRE
    assert audio.level(sess) == (128, 10, 205)
    talk(sess, "right")
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    fight.close()
    assert plays(sess) == SLOW_LEFT


def test_a_loaded_game_starts_the_track_of_its_balance(tmp_path, core):
    sess = with_tones(tmp_path, core)
    ask(sess, LEFT)
    sess.advance("up")
    sess.advance()
    save_at_the_save_point(sess)
    sess.reset()
    pass_title(sess, CONTINUE, 0)
    assert plays(sess) == LEFT
    forget_saves(sess)


def to_the_left(samples):
    """How much louder the left side is, in dB, of interleaved samples."""
    pairs = numpy.asarray(samples, float).reshape(-1, 2)
    left, right = numpy.sqrt((pairs ** 2).mean(axis=0)) + 1
    assert max(left, right) > 100, "nothing is heard"
    return 20 * numpy.log10(left / right)


def is_on_its_side(option, samples):
    lean = to_the_left(samples)
    balance = ASKED[option][1]
    if balance == 50:
        assert abs(lean) < 2, "centred, and %.1f dB to the left" % lean
    else:
        assert (lean if balance < 50 else -lean) > TO_A_SIDE, (
            "at balance %d, and %.1f dB to the left" % (balance, lean))


@with_and_without
@pytest.mark.parametrize("option", (CENTRE, LEFT, RIGHT),
                         ids=("centre", "left", "right"))
def test_the_song_is_heard_on_its_side(tmp_path, core, option, msu):
    sess = arrived(boot(core, **options(tmp_path, msu)))
    ask(sess, option)
    index = audio.song_index(sess, SONG)
    sess.until("the song", lambda: song(sess) == index, 600)
    sess.console.run(30)
    sess.console.audio = bytearray()
    sess.console.run(240)
    is_on_its_side(option, array("h", bytes(sess.console.audio)))


def sides(sess):
    """(left, right), in RMS, of four seconds from here."""
    sess.console.run(30)
    sess.console.audio = bytearray()
    sess.console.run(240)
    pairs = numpy.array(array("h", bytes(sess.console.audio)),
                        float).reshape(-1, 2)
    return numpy.sqrt((pairs ** 2).mean(axis=0))


def test_the_spc700_leans_by_the_pan_law(core):
    """RPG_RT moves a MIDI's pans by twice what the balance is from 50: at 40,
    from 64 to 44, which the pan law —sine and cosine, 128 steps— makes 4.4 dB
    between the sides. Until 2026-12-19 the SPC700 followed a recording's
    curve, 6 dB.

    Backstage, map 621, whose understudy plays another song and then
    `Estro5-1`, at 50 or at 40: both from its start, so the notes heard are the
    same."""
    def lean(option):
        sess = boot(core)
        go_to(sess, "Backstage")
        sess.until_control()
        for asked in (0, option):
            talk(sess, "down")
            choose(sess, asked)
            sess.until_control()
        left, right = sides(sess)
        return 20 * numpy.log10(left / right)

    law = -20 * numpy.log10(numpy.tan(numpy.radians(44 / 128 * 90)))
    assert lean(2) - lean(1) == pytest.approx(law, abs=0.5)


@pytest.mark.parametrize("option,far_side", ((LEFT, 1), (RIGHT, 0)),
                         ids=("left", "right"))
def test_the_spc700s_far_side_is_off(core, option, far_side):
    """At 10 and at 90 the pan is all the way: the other side, off. With the
    recording's curve it was 24 dB down."""
    sess = arrived(boot(core))
    ask(sess, option)
    index = audio.song_index(sess, SONG)
    sess.until("the song", lambda: song(sess) == index, 600)
    heard_on = sides(sess)
    assert heard_on[1 - far_side] > 100, "nothing is heard"
    assert heard_on[far_side] < 4, "the far side: %.1f" % heard_on[far_side]


def test_the_builds_tracks_are_on_their_sides():
    base = os.path.splitext(cartridge("release").rom)[0]
    there = tracks_of(base)
    for option, at in ASKED.items():
        with open(there[tracks()[at]], "rb") as f:
            f.seek(TRACK_HEADER)
            is_on_its_side(option, array("h", f.read(4 * TRACK_RATE * 10)))
