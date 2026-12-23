"""A song named in `[music] balance_starts_over`, with the MSU-1: another
balance starts it over.

A song that plays keeps its track —`test_msu_balances.py`—, so one asked for
on another side stays where it was. A game may prefer it to start again on
the side it asks for, song by song: the test game names `Estro6-1`. It is
`starts_over`, inside `song_playing` in runtime/bgm_level.s.

In the listening room, map 840: below the landing a soundman plays the song
in the middle with two seconds of fade-in, on the left, on the left at
volume 50, or in the middle at tempo 60; on the right an usher leads to the
den, 841, whose own song it is, on the left.

Which track plays, and whether it started, is heard, with the card's tracks
turned into tones as `test_msu_tempos.py` does: the first second is the
same in all of them, and then each has its own. That another tempo alone
still starts nothing over is asked there too, of the same song.
"""

import json
import os

import pytest

import audio
from msu_card import card
from play import boot, choose, go_to
from rm2k_snes_harness import cartridge
from test_msu_tempos import (START, START_SECONDS, TRACK_RATE, WINDOW, heard,
                             is_near, talk, tone)
from test_shared_song import Watch

LISTENING_ROOM, DEN, LANDING = 840, 841, (10, 9)
SONG = "Estro6-1"
# The soundman's options, and the (tempo, balance) of each.
MIDDLE, LEFT, LOW_LEFT, SLOW = range(4)
ASKED = {MIDDLE: (100, 50), LEFT: (100, 10), LOW_LEFT: (100, 10),
         SLOW: (60, 50)}
# Each track's own tone, in Hz: far apart, and none a multiple of another.
TONES = {(100, 50): 700, (100, 10): 1100, (60, 50): 1700}


def card_of_tones(directory):
    with open(os.path.join(cartridge("release").directory,
                           "music.json")) as f:
        song = next(s for s in json.load(f)["songs"] if s["name"] == SONG)
    sfc = card(directory)
    for track in song["tracks"]:
        at = (track["tempo"], track["balance"])
        path = "%s-%d.pcm" % (os.path.splitext(sfc)[0], track["track"])
        os.unlink(path)
        with open(path, "wb") as f:
            # It loops past its first tone, so only a start plays it.
            f.write(b"MSU1")
            f.write((START_SECONDS * TRACK_RATE).to_bytes(4, "little"))
            f.write(tone(START_SECONDS, START) +
                    tone(20, TONES.get(at, 2300)))
    return sfc


def arrived(sess):
    go_to(sess, "Listening room")
    sess.until_control()
    assert (sess.map_(), sess.cell()) == (LISTENING_ROOM, LANDING)
    return sess


def ask(sess, option):
    talk(sess, "down")
    choose(sess, option)


def goes_on(sess):
    """The (tempo, balance) of the track that plays, past its start."""
    pitch = heard(sess)
    for at, hertz in TONES.items():
        if is_near(pitch, hertz):
            return at
    raise AssertionError("no track past its start: %s Hz" % pitch)


def starts(sess, limit=600):
    """Listens until the song starts, and returns which track it did."""
    for _ in range(limit // WINDOW):
        if is_near(heard(sess), START):
            break
    else:
        raise AssertionError("%s did not start in %d frames" % (SONG, limit))
    sess.console.run(START_SECONDS * 60)
    return goes_on(sess)


def keeps(sess, at):
    """The track `at` plays past its start for longer than its start lasts."""
    sess.until_control()
    for _ in range(2 * START_SECONDS * 60 // WINDOW):
        assert goes_on(sess) == at


@pytest.fixture
def playing_it(tmp_path, core):
    """`playing_it(option)`: in the listening room, with it asked for and past
    its start."""
    def do(option):
        sess = arrived(boot(core, rom=card_of_tones(tmp_path / "card"),
                            msu=True))
        ask(sess, option)
        assert starts(sess) == ASKED[option]
        sess.until_control()
        return sess
    return do


def test_another_balance_starts_the_song_over_on_its_side(playing_it):
    """To the left, and back to the middle with the fade-in asked for."""
    sess = playing_it(MIDDLE)
    ask(sess, LEFT)
    assert starts(sess) == ASKED[LEFT]
    assert audio.level(sess) == (128, 10, 256)
    sess.until_control()
    ask(sess, MIDDLE)
    sess.until("the fade-in", lambda: sess.byte("bgm_fade") == 2, 60)
    assert starts(sess) == ASKED[MIDDLE]


def test_another_volume_or_tempo_does_not(playing_it):
    """Only the balance: on the same side the track goes on, lower or, by
    what was asked, slower."""
    sess = playing_it(LEFT)
    ask(sess, LOW_LEFT)
    keeps(sess, ASKED[LEFT])
    ask(sess, SLOW)
    assert starts(sess) == ASKED[SLOW]
    sess.until_control()
    ask(sess, MIDDLE)
    keeps(sess, ASKED[SLOW])


def test_a_map_whose_song_it_is_on_another_side_starts_it_over(playing_it):
    sess = playing_it(MIDDLE)
    talk(sess, "right")
    sess.until("the den", lambda: sess.map_() == DEN, 300)
    assert starts(sess) == ASKED[LEFT]


def test_a_map_whose_song_it_is_on_the_same_side_does_not(playing_it):
    sess = playing_it(LEFT)
    talk(sess, "right")
    sess.until("the den", lambda: sess.map_() == DEN, 300)
    keeps(sess, ASKED[LEFT])


def test_without_the_msu_1_the_song_goes_on_and_moves(core):
    """The SPC700 moves a song that plays, as RM2k does: named or not."""
    sess = arrived(boot(core))
    ask(sess, MIDDLE)
    audio.until_it_plays(sess, SONG)
    sess.until_control()
    watch = Watch(sess, False)
    ask(sess, LEFT)
    sess.until_control()
    watch.went_on("the soundman's left")
    assert audio.level(sess) == (128, 10, 256)
