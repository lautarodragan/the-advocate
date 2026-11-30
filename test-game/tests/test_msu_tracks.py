"""The songs with MSU-1, listened to: what plays from a track and what a
`FadeOutBGM`, a second `PlayBGM` of the same song and its loop do to it.

With MSU-1 the ROM silences the SPC700 and plays the song's track, a PCM
file beside the cartridge: see runtime/msu1.s. The rest of the suite runs
without it —the harness hides what is beside the cartridge from the core—,
so the same commands on the SPC700 are `test_song_fade.py`'s and
`test_bandstand.py`'s; this plays them on `release` with its `.msu` and its
tracks beside it, `msu_card.py`. The track leaves nothing in RAM saying
where it is or how loud, so the core's audio is listened to.

The cases are the ones the SPC700's tests play:

* the tester's `effect-after-fade`, on the meadow, which plays nothing:
  `Decision2`, the musicians' theme `Rv540-1`, a fade of two seconds and
  `Decision2` during it and after it;
* on the bandstand, the singer, two `PlayBGM` of `Rv540-1` at 100 thirty
  ticks apart, and the fiddler's "Softer", the same with the second at 50;
* and the bandstand's own theme, `Estro4-2`, past its end.

Until 2026-11-30 these were A Blurred Line's `tests/abl/test_msu.py`, in
the ports, on test pages of its `release`: `effect-after-fade`,
`song-requested-two-times`, `song-that-low` and `song-hzstream`, on its
map 3, with `evilrhys` and `hzstream`.
"""

from array import array

import numpy

import audio
from msu_card import card, far, track_seconds
from play import boot, choose, go_to, playing
from test_bandstand import SOFTER, walk

BANDSTAND = 41
OWN, MUSICIANS = "Estro4-2", "Rv540-1"
# Below this a peak is rounding noise, not something playing.
AUDIBLE = 1000


def current(sess):
    """`song_current`: with a track playing `music_off` is 1 —the SPC700 is
    silent on purpose—, so `audio.playing` says None."""
    return sess.word("song_current")


def at_the_bandstand(tmp_path, core):
    sess = boot(core, rom=card(tmp_path / "card"), msu=True)
    assert far(sess, "MSU_HAS")[0], (
        "MSU-1 did not turn on: this test measures nothing")
    go_to(sess, "Bandstand")
    sess.until_control()
    assert sess.map_() == BANDSTAND
    return sess


# --- `FadeOutBGM` lowers the track and not the effects -----------------------
#
# `Rv540-1` has a track, so the fade lowers `MSU_VOLUME` and on reaching
# zero stops it, and the DSP's master volume is not touched. What is asked
# is that, and that the effect after the fade plays: with the track
# stopped, the only thing heard is it.


def test_the_fade_stops_the_track_and_the_effects_go_on(tmp_path, core):
    sess = playing(core, "effect-after-fade", rom=card(tmp_path / "card"),
                   msu=True)
    was_playing = False
    effects, current = [], None
    for _ in range(900):
        before = len(sess.console.audio)
        playing_now = far(sess, "MSU_PLAYING")[0]
        was_playing |= bool(playing_now)
        sess.run(1)
        busy = any(far(sess, v, 3) != b"\0\0\0"
                   for v in ("SE_FRAMES", "SE2_FRAMES"))
        if busy:
            if current is None:
                current = [before, playing_now, sess.byte("bgm_fade")]
                effects.append(current)
            current[3:] = [len(sess.console.audio)]
        else:
            current = None
            if len(effects) == 3:
                break
    assert was_playing, ("Rv540-1 did not play through its track: this test "
                         "measures nothing")
    assert len(effects) == 3, (
        "the case had to play three effects and %d were seen" % len(effects))
    start, playing_now, fading, end = effects[2]
    assert not playing_now and not fading, (
        "the third effect started with the track playing or the fade going: "
        "`FadeOutBGM` did not stop the MSU-1 track")
    samples = array("h", bytes(sess.console.audio[start:end]))
    peak = max(abs(m) for m in samples)
    assert peak >= AUDIBLE, (
        "with MSU-1, the effect after the fade peaked at %d: the track's fade "
        "also silenced the effects" % peak)


# --- the song already playing does not restart the track ---------------------
#
# If the singer's second `PlayBGM` restarted the track, what plays after it
# would be what played after the first, sample by sample except for the
# resampling's rounding. When each runs is read off the RAM, on the frame
# its tick ran: the first, when `song_current` turns to the musicians'
# theme; the second, when `ev_waiting` jumps up with the `Wait 10` behind
# it.

# How much of what plays after each one is compared, in frames, and how far
# one window can shift from the other, in samples.
WINDOW = 20
SHIFT = 64

# The correlation above which the two windows are the same audio. Measured
# in A Blurred Line: 1.00 with the error in place and 0.12 without it.
EQUAL = 0.9


def _likeness(a, b):
    """The best correlation between `a` and `b` shifting one against the
    other."""
    n = len(a) - SHIFT
    a = numpy.asarray(a, float)
    b = numpy.asarray(b, float)
    best = 0.0
    for k in range(SHIFT):
        best = max(best, numpy.corrcoef(a[:n], b[k:k + n])[0, 1],
                   numpy.corrcoef(a[k:k + n], b[:n])[0, 1])
    return best


def _the_singers_two(sess):
    """Up to the musicians' row and right to the singer, pressing A a frame
    at a time with the audio recorded from before: where in the audio each
    `PlayBGM` ran."""
    walk(sess, "up", 3)
    sess.walk_until_blocked("right")
    song = audio.song_index(sess, MUSICIANS)
    sess.console.audio = bytearray()
    marks, before = [], sess.word("ev_waiting")
    for frame in range(900):
        # A held four frames and let go four, until the page starts: the
        # ROM reads the pad once a tick.
        pressing = not sess.running_a_page() and frame % 8 < 4
        sess.console.hold(*(["a"] if pressing else []))
        sess.console.run(1)
        wait = sess.word("ev_waiting")
        if not marks:
            if current(sess) == song:
                marks.append(len(sess.console.audio))
        elif wait > before:
            marks.append(len(sess.console.audio))
            break
        before = wait
    sess.console.hold()
    assert len(marks) == 2, (
        "in %d frames the singer's two `PlayBGM` were not seen: %s"
        % (frame, marks))
    return marks


def test_the_song_asked_twice_does_not_restart_the_track(tmp_path, core):
    sess = at_the_bandstand(tmp_path, core)
    jumps = _the_singers_two(sess)
    assert far(sess, "MSU_PLAYING")[0], (
        "Rv540-1 is not playing through the track: this test measures "
        "nothing")
    sess.console.run(WINDOW + 2)
    samples = array("h", bytes(sess.console.audio))
    # Bytes per frame: the core's audio is two 16-bit channels.
    length = int(sess.console.sample_rate() * WINDOW / 60) * 2
    first, second = (samples[s // 2:s // 2 + length:2] for s in jumps)
    assert max(abs(m) for m in first) >= AUDIBLE, (
        "after the first `PlayBGM` nothing plays: it compares nothing")
    likeness = _likeness(first, second)
    assert likeness < EQUAL, (
        "what plays after Rv540-1's second `PlayBGM` is the same as after "
        "the first (correlation %.2f): the track started over, and in RM2k "
        "the same song keeps playing" % likeness)


# --- a `PlayBGM`'s volume is the track's -------------------------------------
#
# The singer against the fiddler's "Softer": both run the same until the
# second `PlayBGM`, the singer's at 100 and the fiddler's at 50, and after
# it the track goes on at the same place in both —it does not restart—, so
# what plays is the same audio at two volumes. With MSU-1 the volume is its
# register, `MSU_VOLUME`, which cannot be read: it is listened to. At 50
# the amplitude is a quarter —CC7 scaled, squared, as without MSU-1—, so
# the window's energy has to be a quarter of the other's, with margin for
# the resampling.

# Between what and what the lowered song's amplitude can end up.
A_QUARTER = (0.18, 0.32)


def _after_the_second(sess):
    """What plays in the WINDOW frames after the second `PlayBGM`: the next
    time `ev_waiting` jumps up once the theme plays, which is the `Wait 10`
    behind it —the `Wait 30` is set on the tick of the first, so it is
    already up when the theme is seen playing—."""
    song = audio.song_index(sess, MUSICIANS)
    sess.until("the musicians' theme", lambda: current(sess) == song, 300)
    before = sess.word("ev_waiting")
    for _ in range(900):
        sess.console.run(1)
        wait = sess.word("ev_waiting")
        if wait > before:
            break
        before = wait
    else:
        raise AssertionError("the second `PlayBGM` did not run")
    assert far(sess, "MSU_PLAYING")[0], (
        "the song is not playing through the track: this test measures "
        "nothing")
    sess.console.run(2)
    sess.console.audio = bytearray()
    sess.console.run(WINDOW)
    return numpy.asarray(array("h", bytes(sess.console.audio)), float)


def test_the_volume_of_a_song_that_goes_on_lowers_the_track(tmp_path, core):
    sess = at_the_bandstand(tmp_path / "singer", core)
    walk(sess, "up", 3)
    sess.walk_until_blocked("right")
    sess.press("a")
    full = _after_the_second(sess)

    sess = at_the_bandstand(tmp_path / "fiddler", core)
    walk(sess, "up", 3)
    sess.walk_until_blocked("left")
    sess.press("a")
    choose(sess, SOFTER)
    low = _after_the_second(sess)

    rms = lambda a: float(numpy.sqrt(numpy.mean(a * a)))
    assert rms(full) >= AUDIBLE / 4, (
        "with the song at 100 nothing plays: it compares nothing")
    ratio = rms(low) / rms(full)
    assert A_QUARTER[0] <= ratio <= A_QUARTER[1], (
        "the `PlayBGM` at volume 50 left the track at %.2f of the amplitude "
        "of the same at 100: it had to end up at a quarter" % ratio)


# --- the track loops like RPG_RT ---------------------------------------------
#
# RPG_RT goes back to the song's start with no gap, at the end of the
# MIDI's track. Until 2026-11-14 the track was fluidsynth's whole render,
# which goes on two seconds after the end, and every loop carried one bar
# of silence. See `rm2k_cut` in rm2k-snes-audio's `tracks.rs`.
#
# Listened to past the end of the first pass of the bandstand's theme: the
# longest silence in it has to be shorter than a beat, and `Estro4-2` has
# none that long of its own.

# Below this a sample is silence; one bar of it was the bug.
QUIET = 64
LONGEST_SILENCE = 0.25


def _longest_silence(audio_bytes, rate):
    """The longest run of silent stereo frames, in seconds."""
    frames = numpy.abs(numpy.asarray(array("h", audio_bytes), int)).reshape(
        -1, 2)
    loud = numpy.flatnonzero(frames.max(axis=1) >= QUIET)
    if len(loud) == 0:
        return len(frames) / rate
    gaps = numpy.concatenate(([loud[0]], numpy.diff(loud) - 1,
                              [len(frames) - 1 - loud[-1]]))
    return float(gaps.max()) / rate


def test_the_track_loops_without_a_gap(tmp_path, core):
    sess = at_the_bandstand(tmp_path, core)
    own = audio.song_index(sess, OWN)
    for _ in range(300):
        if current(sess) == own and far(sess, "MSU_PLAYING")[0]:
            break
        sess.console.run(1)
    else:
        raise AssertionError("Estro4-2 is not playing through its track: "
                             "this test measures nothing")
    # A second into the song, so that the start of the track does not count
    # as a silence.
    sess.console.run(60)
    sess.console.audio = bytearray()
    # Up to two seconds past the end: the old gap was two.
    sess.console.run(int((track_seconds(sess, OWN) + 2) * 60.1))
    longest = _longest_silence(bytes(sess.console.audio),
                               sess.console.sample_rate())
    assert longest < LONGEST_SILENCE, (
        "Estro4-2's track goes silent for %.2f s: at the loop RPG_RT goes "
        "back to the start with no gap" % longest)
