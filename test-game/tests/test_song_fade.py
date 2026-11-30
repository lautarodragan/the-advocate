"""That a `FadeOutBGM` lowers the song and nothing else: the sound effects
that land during the fade and after it play whole. And that the effects
sound on a map with no music.

In RM2k the fade is the song's (`Game_System::BgmFade`), and a `PlaySound`
after it plays all the same. Until 2026-09-26 the ROM, without MSU-1,
lowered the DSP's master volume —which the effects hear too— and left it at
zero until the next song; the title screen did the same to silence its song
when the game started.

The tester's "Music" case `effect-after-fade`, on the meadow, which plays
nothing: `Decision2` before any song plays; then the musicians' theme,
faded over two seconds, `Decision2` when the fade has eighteen frames left
—the volume, at 15%— and again when it is over. The core's audio is
listened to: the first and the third have to sound, and the second, in
the frames in which the fade still goes, as loud as the third in the same
frames of its life. With the master volume at zero the first and the third
gave zero samples, and the second, faded, at most 15%.

Which frames belong to each effect the ROM says, not a copied number: an
effect voice is busy while `SE_FRAMES` —or its pending one— is not zero.

Until 2026-11-29 it was A Blurred Line's `test_song_fade.py`, in the ports,
on its map 3.
"""

from array import array

from play import playing

# Below this a peak is rounding noise, not an effect playing.
AUDIBLE = 1000

# How much of the peak of the effect after the one during has to have. The
# music, which goes on at 15% and falling, adds or takes a little; the
# faded master volume left it under 0.15.
RATIO = 0.6


def _busy(sess):
    busy = 0
    for base in ("SE_FRAMES", "SE2_FRAMES"):
        frames = sess.console.ram(sess._ram(base), 3)
        busy |= frames[0] | frames[1] | frames[2]   # and the pending one
    return bool(busy)


def _peak(audio):
    samples = array("h", bytes(audio))
    return max((abs(m) for m in samples), default=0)


def _stretches(ticks):
    """The runs of consecutive ticks with some effect voice busy."""
    current = []
    for tick in ticks:
        if tick[2]:
            current.append(tick)
        elif current:
            yield current
            current = []
    if current:
        yield current


def test_the_effects_sound_during_and_after_the_fade(core):
    sess = playing(core, "effect-after-fade")
    # Per tick: the stretch of audio it made, whether there was an effect,
    # and the fade and the silence when it started.
    ticks = []
    for _ in range(900):
        start = len(sess.console.audio)
        fading = sess.byte("bgm_fade")
        silent = sess.byte("music_off")
        sess.run(1)
        ticks.append((start, len(sess.console.audio), _busy(sess), fading,
                      silent))
        if not ticks[-1][2] and len(list(_stretches(ticks))) == 3:
            break

    effects = list(_stretches(ticks))
    assert len(effects) == 3, (
        "the case had to play three effects and %d were seen: the case "
        "changed or the effect lasts something else" % len(effects))
    before, during, after = effects
    assert before[0][4] and not before[0][3], (
        "the first effect did not land with the music silent: the case does "
        "not measure the map with no music")
    faded = [t for t in during if t[3]]
    assert len(faded) >= 5, (
        "the second effect did not land inside the fade (%d frames): the case "
        "does not measure what it says" % len(faded))
    assert after[0][4] and not after[0][3], (
        "the third effect started with the fade unfinished: the case does not "
        "measure the after")

    audio = sess.console.audio
    peak_before = _peak(audio[before[0][0]:before[-1][1]])
    assert peak_before >= AUDIBLE, (
        "the effect before the first song peaked at %d: on a map with no "
        "music, the effects are mute" % peak_before)
    peak_after = _peak(audio[after[0][0]:after[-1][1]])
    assert peak_after >= AUDIBLE, (
        "the effect after the fade peaked at %d: with the song faded, the "
        "effects were left mute" % peak_after)

    n = len(faded)
    peak_during = _peak(audio[during[0][0]:during[n - 1][1]])
    same_stretch = _peak(audio[after[0][0]:after[min(n, len(after)) - 1][1]])
    assert peak_during >= RATIO * same_stretch, (
        "in its first %d frames, with the fade going, the effect peaked at "
        "%d, and the same effect without a fade %d: the fade is lowering the "
        "effects and not only the song" % (n, peak_during, same_stretch))
