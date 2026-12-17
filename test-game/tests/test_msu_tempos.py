"""A song at another tempo, with MSU-1: the track it starts with, and the
one it goes on with.

A track plays at one speed, so a song has one at each tempo the game asks
for, and the ROM picks it when the song **starts**:
`msu_track_pick` in runtime/bgm_level.s. A `PlayBGM` of the song already
playing changes its tempo and nothing that is heard, because another track
would start it over, and RM2k does not; the tempo counts the next time it
starts.

On the rehearsal, map 150, whose own song is `Estro6-1` at 130. The shed's
flautist asks for it at 100, and the conductor, right below the landing, at
60, 70 and 150: five tempos and five tracks. On the left the
page-turner remembers the song, fades it out and plays what he remembers,
or offers a night for the one coin he gives; on the right a pest's Wisp has
1 HP; and behind, a save point.

**Which track plays is heard, on both cores**, and bsnes' log of the
MSU-1's accesses is not on snes9x. So the card's tracks of `Estro6-1` are
not the build's but tones: each starts with a second of one tone, the same
in all of them, and goes on with another of its own. The first says that the
song started over, and the second which track it is. That the build's own
are the song at those tempos is the last test here, and the crate's in
`tempos.rs`, `midi.rs` and `tracks.rs`.
"""

import json
import os
from array import array

import numpy
import pytest

import audio
from battle import Fight, until_the_battle
from msu_card import TRACK_HEADER, TRACK_RATE, card, far, tracks_of
from play import (CONTINUE, boot, choose, forget_saves, go_home, go_to,
                  pass_title, save_at_the_save_point)
from rm2k_snes_harness import cartridge, core_name

REHEARSAL = 150
LANDING = (10, 9)
SONG = "Estro6-1"
# The conductor's options, and the page-turner's.
LARGO, LENTO, PRESTO, SILENCE = range(4)
FROM_THE_TOP, SLEEP = range(2)
INSIST = 6

# The tone every track starts with, and each one's own, in Hz: far apart,
# and none a multiple of another.
START = 3100
TONES = {60: 700, 70: 900, 100: 1100, 130: 1700, 150: 2300}
START_SECONDS = 1
# How long is listened to at a time, in frames: 0.2 s tells 5 Hz apart.
WINDOW = 12


def tracks():
    """{tempo: number} of the song's tracks, from what the build made."""
    with open(os.path.join(cartridge("release").directory,
                           "music.json")) as f:
        song = next(s for s in json.load(f)["songs"] if s["name"] == SONG)
    return {t["tempo"]: t["track"] for t in song["tracks"]}


def tone(seconds, hertz):
    t = numpy.arange(int(seconds * TRACK_RATE)) / TRACK_RATE
    wave = (12000 * numpy.sin(2 * numpy.pi * hertz * t)).astype("<i2")
    return numpy.repeat(wave, 2).tobytes()


def card_of_tones(directory):
    """The build's card, with `Estro6-1`'s tracks turned into tones."""
    sfc = card(directory)
    for tempo, number in tracks().items():
        path = "%s-%d.pcm" % (os.path.splitext(sfc)[0], number)
        os.unlink(path)
        with open(path, "wb") as f:
            # It loops past its first tone, so only a start plays it.
            f.write(b"MSU1")
            f.write((START_SECONDS * TRACK_RATE).to_bytes(4, "little"))
            f.write(tone(START_SECONDS, START) + tone(20, TONES[tempo]))
    return sfc


def heard(sess):
    """The loudest pitch of the next `WINDOW` frames, in Hz, or None."""
    sess.console.audio = bytearray()
    sess.console.run(WINDOW)
    left = numpy.asarray(array("h", bytes(sess.console.audio))[::2], float)
    if numpy.abs(left).max() < 1000:
        return None
    spectrum = numpy.abs(numpy.fft.rfft(left * numpy.hanning(len(left))))
    return numpy.argmax(spectrum) * sess.console.sample_rate() / len(left)


def is_near(pitch, hertz):
    return pitch is not None and abs(pitch - hertz) < 20


def starts(sess, limit=1200):
    """Listens until the song starts, and returns the tempo of the track it
    started."""
    for _ in range(limit // WINDOW):
        if is_near(heard(sess), START):
            break
    else:
        raise AssertionError("%s did not start in %d frames" % (SONG, limit))
    sess.console.run(START_SECONDS * 60)
    return goes_on(sess)


def goes_on(sess):
    """The tempo of the track that plays, which is past its start."""
    pitch = heard(sess)
    for tempo, hertz in TONES.items():
        if is_near(pitch, hertz):
            return tempo
    raise AssertionError("what plays is none of %s's tracks, past their "
                         "start: %s Hz" % (SONG, pitch))


def step_asked(sess):
    """The tempo the ROM holds, which is the last one asked for."""
    return round(audio.level(sess)[2] * 100 / 256)


def at_the_rehearsal(tmp_path, core):
    assert sorted(tracks()) == sorted(TONES), (
        "%s's tracks are at %s: the game asks for other tempos than this "
        "test was written for" % (SONG, sorted(tracks())))
    sess = boot(core, rom=card_of_tones(tmp_path / "card"), msu=True)
    assert far(sess, "MSU_HAS")[0], (
        "MSU-1 did not turn on: this test measures nothing")
    go_to(sess, "Rehearsal")
    return sess


def settled(sess):
    sess.until_control()
    assert (sess.map_(), sess.cell()) == (REHEARSAL, LANDING)
    return sess


def talk(sess, direction):
    """Turns to whoever is `direction` of the landing, and A on them."""
    sess.advance(direction)
    sess.advance()
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page() or sess.byte("menu_open"):
            return
    raise AssertionError("A looking %s started nothing" % direction)


def ask(sess, option):
    talk(sess, "down")
    choose(sess, option)


def slowed_down(tmp_path, core):
    """At the rehearsal with the song asked for at 60 while its track at
    130 plays, which goes on."""
    sess = at_the_rehearsal(tmp_path, core)
    assert starts(sess) == 130
    settled(sess)
    ask(sess, LARGO)
    sess.until_control()
    assert step_asked(sess) == 60
    return sess


def test_a_maps_own_song_starts_the_track_at_its_tempo(tmp_path, core):
    sess = at_the_rehearsal(tmp_path, core)
    assert starts(sess) == 130


def test_another_tempo_does_not_start_the_song_over(tmp_path, core):
    """The conductor's `Largo` and `Presto` over the song that plays: its
    track goes on, and the level is the one asked for."""
    sess = slowed_down(tmp_path, core)
    for option, tempo in ((None, 60), (PRESTO, 150)):
        if option is not None:
            ask(sess, option)
            sess.until_control()
        assert step_asked(sess) == tempo
        for _ in range(START_SECONDS * 60 // WINDOW):
            assert goes_on(sess) == 130


def test_a_map_with_the_song_that_plays_does_not_start_it_over(tmp_path,
                                                               core):
    """Home from the rehearsal and back to it: the meadow has no song of its
    own, so the one asked for at 60 goes on, and the rehearsal's is the same
    at 130. The level is the map's again, and the track never changed."""
    sess = slowed_down(tmp_path, core)
    go_home(sess)
    assert goes_on(sess) == 130
    go_to(sess, "Rehearsal")
    settled(sess)
    assert step_asked(sess) == 130
    for _ in range(2 * START_SECONDS * 60 // WINDOW):
        assert goes_on(sess) == 130


@pytest.mark.parametrize("option, tempo",
                         [(LARGO, 60), (LENTO, 70), (PRESTO, 150)],
                         ids=["largo-60", "lento-70", "presto-150"])
def test_a_song_starts_the_track_at_the_tempo_asked_for(tmp_path, core,
                                                        option, tempo):
    """After the conductor's `Silence`, the song starts again at the tempo
    he is asked for."""
    sess = at_the_rehearsal(tmp_path, core)
    settled(sess)
    ask(sess, SILENCE)
    sess.until("the fade's end", lambda: not far(sess, "MSU_PLAYING")[0], 300)
    sess.until_control()
    ask(sess, option)
    assert starts(sess) == tempo


def test_back_from_a_battle_the_song_starts_at_the_tempo_it_had(tmp_path,
                                                                core):
    """The battle's own song stops the rehearsal's, which starts over with
    the tempo last asked for: 60, and not the 130 it was playing at."""
    sess = slowed_down(tmp_path, core)
    talk(sess, "right")
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    assert sess.word("song_current") == sess.symbol("BA_SONG")
    fight.play_out()
    fight.close()
    assert starts(sess) == 60


def test_a_remembered_song_starts_at_the_tempo_it_had(tmp_path, core):
    """The page-turner's `MemorizeBGM`, `FadeOutBGM` and
    `PlayMemorizedBGM`."""
    sess = slowed_down(tmp_path, core)
    talk(sess, "left")
    choose(sess, FROM_THE_TOP)
    assert starts(sess) == 60


def test_after_a_night_at_the_inn_the_song_starts_at_the_tempo_it_had(
        tmp_path, core):
    sess = slowed_down(tmp_path, core)
    talk(sess, "left")
    choose(sess, SLEEP)
    sess.until("the inn's choice", lambda: sess.byte("pick_active"), 300)
    choose(sess, 0)
    assert starts(sess) == 60


def test_a_loaded_game_starts_the_song_at_the_tempo_it_had(tmp_path, core):
    """Saved while the track at 130 played, with 60 asked for."""
    sess = slowed_down(tmp_path, core)
    sess.advance("up")
    sess.advance()
    save_at_the_save_point(sess)
    sess.reset()
    pass_title(sess, CONTINUE, 0)
    assert starts(sess) == 60
    # bsnes does not let the SRAM be written, nor needs it: each of its
    # consoles has a directory of its own for it.
    if core_name(core) == "snes9x":
        forget_saves(sess)


def test_the_builds_tracks_are_the_song_at_their_tempos():
    """What the tones stand for: each track the build left beside `release`
    is as long as the song is at its tempo."""
    base = os.path.splitext(cartridge("release").rom)[0]
    there = tracks_of(base)
    seconds = {tempo: (os.path.getsize(there[number]) - TRACK_HEADER)
               / 4 / TRACK_RATE for tempo, number in tracks().items()}
    for tempo in seconds:
        assert seconds[tempo] * tempo == pytest.approx(seconds[100] * 100,
                                                       rel=1e-3), seconds
