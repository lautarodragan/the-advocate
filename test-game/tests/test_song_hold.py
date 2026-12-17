"""A map's song waits on its first note until the map's events have run in
the black, with an `irq_music` at every point of its start where one can
land: none of it may be heard before, and nothing of it lost after.

RM2k asks for the map's song and for the one its event plays in the same
frame, and only the last is heard. Here the pass in the black takes some
frames, so `song_hold` holds whatever starts. Until 2026-12-17 it was called
after the start: an IRQ between the two keyed the song's first notes on, and
they rang through the whole pass; with the MSU-1 the track played until it
was paused. Coming from the title the IRQ was waiting if the start had
uploaded samples, for that goes with interrupts off. Here it is forced at
each call of the way in —`forced_irq.py`—.

The maps are the overture, 160, whose song is `Estro4-2` and whose parallel
page plays `Estro5-1` at once, and the bandstand, 41, whose `Estro4-2`
nobody changes and has to be heard whole. See `test_pass_in_the_black.py`.
"""

import json
import os
from array import array

import numpy
import pytest

import audio
from forced_irq import Forced, forced_copy
from msu_card import TRACK_HEADER, TRACK_RATE, card, far
from play import CONTINUE, boot, forget_saves, go_to, pass_title, tap
from test_pass_in_the_black import OVERTURE, THE_EVENTS, THE_MAPS, dark

BANDSTAND = 41
# The way into a map from another, and from the title.
FROM_A_MAP = ("load_requested::on", "load_requested::ready")
FROM_THE_TITLE = (("title_loop::the_chosen", "title_loop::ready_music"),
                  ("title_arrival", "tail_now"))
# What a silent core's audio may peak at.
SILENT = 2
# What each forced IRQ leaves said.
READS = ("music_off", "MSU_PLAYING", "SONG_HELD", "MSU_STATE")

with_and_without = pytest.mark.parametrize("msu", (False, True),
                                           ids=("spc700", "msu1"))


def forced(tmp_path, msu, *stretches):
    if msu:
        return Forced(card(tmp_path / "card"), *stretches, reads=READS)
    return forced_copy(tmp_path / "copy", *stretches, reads=READS)


def nothing_gets_out(copy, sess, msu, the_pass):
    """That every IRQ forced up to the call to `the_pass` which found a song
    on found it held, and the track not playing; and that one did."""
    on = 0
    seen = copy.seen(sess)
    for name, times, music_off, msu_playing, held, state in seen:
        if times and (msu_playing if msu else not music_off):
            on += 1
            assert held, (
                "the IRQ at the call to %s found the song on and not held: "
                "its first notes are out. %r" % (name, seen))
            assert not msu or not state & sess.symbol("MSU_AUDIO_PLAYING"), (
                "at the call to %s the song is held and its track plays: %r"
                % (name, seen))
        if name == the_pass:
            break
    assert on, "no IRQ was forced with the song on: %r" % seen


@with_and_without
def test_from_another_map(tmp_path, core, msu):
    copy = forced(tmp_path, msu, FROM_A_MAP)
    sess = boot(core, rom=copy.rom, msu=msu)
    copy.arm(sess)
    go_to(sess, "Overture")
    maps_song = audio.song_index(sess, THE_MAPS)
    start = audio.stream_start(sess, maps_song)
    waited = 0
    for _ in range(600):
        if sess.map_() == OVERTURE and not dark(sess):
            break
        sess.console.run(1)
        # Without a track the event's song takes frames to upload, and the
        # map's is there to be looked at meanwhile.
        if audio.playing(sess) == maps_song:
            waited += 1
            assert audio.stream_advance(sess) == start, (
                "the map's song starts at $%06X and is at $%06X while its "
                "events run" % (start, audio.stream_advance(sess)))
    else:
        raise AssertionError("the overture never showed")
    assert msu or waited, "the map's song was not seen waiting"
    nothing_gets_out(copy, sess, msu, "black_pass")
    assert sess.word("song_current") == audio.song_index(sess, THE_EVENTS)
    assert not far(sess, "SONG_HELD")[0], "the map shows and its song is held"


@with_and_without
def test_from_the_title(tmp_path, core, msu):
    """A game saved on the overture, loaded: the save's song is the
    event's, which starts over and is held the same."""
    copy = forced(tmp_path, msu, *FROM_THE_TITLE)
    sess = boot(core, rom=copy.rom, msu=msu)
    go_to(sess, "Overture")
    sess.until_control()
    while not sess.byte("fade"):
        sess.advance("up")
    sess.until_control()
    for _ in range(20):
        tap(sess, "a")
        if sess.byte("menu_open"):
            break
    sess.screen_up()
    try:
        tap(sess, "a")
        sess.until_control()
        sess.reset()
        copy.arm(sess)
        pass_title(sess, CONTINUE, 0)
        assert sess.map_() == OVERTURE
        nothing_gets_out(copy, sess, msu, "arrival_pass")
        assert sess.word("song_current") == audio.song_index(sess, THE_EVENTS)
        assert not far(sess, "SONG_HELD")[0], "in the game, and its song held"
    finally:
        forget_saves(sess)


def test_a_maps_own_track_is_heard_from_its_first_sample(tmp_path, core):
    """The bandstand's, which no event changes: let go, the track plays from
    its start and goes on. What is heard from its first sound on is compared
    with the `.pcm`'s, the loudness aside."""
    copy = forced(tmp_path, True, FROM_A_MAP)
    sess = boot(core, rom=copy.rom, msu=True)
    copy.arm(sess)
    go_to(sess, "Bandstand")
    sess.console.audio = bytearray()
    for _ in range(600):
        sess.console.run(1)
        if sess.map_() == BANDSTAND and not far(sess, "SONG_HELD")[0] \
                and sess.byte("music_off") and far(sess, "MSU_PLAYING")[0]:
            break
    else:
        raise AssertionError("the bandstand's track never played")
    sess.console.run(90)
    heard = numpy.asarray(array("h", bytes(sess.console.audio)), float)[::2]
    first = numpy.flatnonzero(numpy.abs(heard) > SILENT)[0]
    rate = sess.console.sample_rate()
    with open(track(sess, THE_MAPS), "rb") as f:
        f.seek(TRACK_HEADER)
        pcm = numpy.frombuffer(f.read(4 * 2 * TRACK_RATE), "<i2")[::2]
    pcm = pcm.astype(float)
    own = numpy.interp(numpy.arange(int(rate * 1.5)) * TRACK_RATE / rate,
                       numpy.arange(len(pcm)), pcm)
    begins = numpy.flatnonzero(numpy.abs(own) > SILENT)[0]
    length = int(rate)
    best, shift = max(
        (float(numpy.corrcoef(heard[first + k:first + k + length],
                              own[begins:begins + length])[0, 1]), k)
        for k in range(-64, 65) if first + k >= 0)
    assert best > 0.98, (
        "a second from the first sound on is not the track's own start: the "
        "best correlation is %.3f, %d samples away" % (best, shift))


def track(sess, name):
    """The `.pcm` of song `name` beside the cartridge."""
    with open(os.path.join(sess.cartridge.directory, "music.json")) as f:
        number = next(s["track"] for s in json.load(f)["songs"]
                      if s["name"] == name)
    return "%s-%d.pcm" % (os.path.splitext(sess.cartridge.rom)[0], number)
