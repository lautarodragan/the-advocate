"""The sound effects with MSU-1: the `.msu`'s effects, and voices 0 to 5.

With MSU-1 each package's effects are uploaded from the `.msu`, if it is
this cartridge's, whole and at the rate that fits them; and with the
SPC700 without music —a track plays the song— an effect that does not fit
in voice 7 or 6 takes one of voices 0 to 5. See runtime/msu_effects.s and
`rm2k-snes-audio`. The rest of the suite runs without MSU-1 —the harness
hides the `.msu` from the core—, so that is covered by the usual tests;
this covers the other path, on `release` with its `.msu` and its tracks
beside it, `msu_card.py`.

The cases:

* the kiosk's speaker, map 55, which plays nothing: `Attack1`, which in
  the cartridge goes trimmed and looped, at 6 kHz, and in the `.msu`
  whole at 22 kHz: the kiosk's package fits it whole;
* the kiosk's jukebox: the musicians' theme on its track and then
  `Knock`, `Blow2` and `Decision2` on the same frame;
* and the tester's `sound-in-route`, the hero's route on the yard with
  `Knock` inside, whose test without MSU-1 is `test_sound_in_route.py`.

Until 2026-11-30 these were A Blurred Line's `tests/abl/test_msu_effects.py`,
in the ports, on test pages of its `release`: `effect-of-quality`,
`Success2` on its map 10; `three-effects`, `Glass`, `Flash3` and `Earth4`
on its map 3 with `evilrhys` playing; and `sound-in-route`, `Close1` on its
map 10. Its returning rain stays there, on its map 1's own content.
"""

import json
import os
from array import array

import numpy

from rm2k_snes_harness import cartridge

import audio
from audio import in_the_rom
from msu_card import (BLOCK_BYTES, card, effect_height, far, msu_entries,
                      release_msu, signed_msu, wav)
from play import (boot, forget_saves, go_to, playing, save_at_the_camp,
                  to_the_camp)

KIOSK, YARD = 55, 29
QUALITY = ("Attack1", 100, 100, 50)
# Below this a peak is rounding noise, not an effect that plays.
AUDIBLE = 1000


def at_the_kiosk(directory, core, msu=None):
    """The game booted from a card with `msu` beside it —`release`'s own if
    None— and the guide's "Kiosk": the hero in the middle, facing the
    jukebox, with the speaker to the left."""
    sess = boot(core, rom=card(directory, msu), msu=True)
    go_to(sess, "Kiosk")
    sess.until_control()
    assert sess.map_() == KIOSK
    return sess


def _rom(sess):
    with open(sess.cartridge.rom, "rb") as f:
        return f.read()


def _sounds(sess):
    """`Songs.sounds`, as the converter left them beside the cartridge."""
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as f:
        return [tuple(s) for s in json.load(f)["sounds"]]


def _effects_changed(msu, signature):
    """A copy of the `.msu` with the samples of all the effects negated —the
    headers of each BRR block stay as they were— and the header's signature
    as is, or recomputed if `signature`: with it, it is another build's
    `.msu`, which the ROM must not read. The entries before the effects
    are the battle backdrops', two each."""
    backdrops = 2 * cartridge("release").symbols["MSU_BACKDROPS_N"]
    where, entries = msu_entries(msu)
    entries = [bytearray(e) for e in entries]
    for entry in entries[backdrops:]:
        for i in range(len(entry)):
            if i % BLOCK_BYTES:
                entry[i] ^= 0xFF
    other = bytearray(msu)
    for (start, length), entry in zip(where[backdrops:], entries[backdrops:]):
        other[start:start + length] = entry
    return signed_msu(bytes(other)) if signature else bytes(other)


def _the_effect(sess, press=False, frames=400):
    """Ticks until voice 7's effect starts and ends, pressing A every other
    tick until a page runs if `press` —in front of the speaker—. Returns
    (the audio, mono and in float, the rate, and what was left in
    SE_NEW)."""
    start = new = None
    for k in range(frames):
        before = len(sess.console.audio)
        if press and start is None and not sess.running_a_page():
            sess.advance(*(["a"] if k % 2 == 0 else []))
        else:
            sess.run(1)
        state = far(sess, "SE_FRAMES", 12)
        sounds = state[0] or state[1]
        if start is None and sounds:
            start, new = before, bytes(state[5:12])
        elif start is not None and not sounds:
            break
    assert start is not None, "the case's effect did not start"
    samples = numpy.frombuffer(bytes(sess.console.audio[start:]),
                               dtype="<i2").astype(float)
    return samples[0::2] + samples[1::2], sess.console.sample_rate(), new


def _from_the_speaker(directory, core, msu=None, package=None):
    """The kiosk's speaker's effect, as `_the_effect` returns it, and the
    game. `package` changes `PKG_MAP` before it plays."""
    sess = at_the_kiosk(directory, core, msu)
    sess.walk_until_blocked("left")
    if package is not None:
        # What package the map uploaded is not reached by playing: it is
        # the converter's, and this asks what the ROM does with one that
        # does not carry the effect.
        sess.console.write_ram(sess._ram("PKG_MAP"),
                               package.to_bytes(2, "little"))
    return _the_effect(sess, press=True) + (sess,)


def _envelope(samples, rate, step=0.02):
    n = int(rate * step)
    k = len(samples) // n
    return numpy.sqrt((samples[:k * n].reshape(k, n) ** 2).mean(1))


def _sounding(samples):
    """`samples` from the first one that sounds."""
    sounds = numpy.flatnonzero(samples)
    return samples[sounds[0]:] if sounds.size else samples


def _likeness_to_the_wav(name, samples, rate):
    """The correlation of the two envelopes, each from its first sample
    that sounds: the recording starts on the tick the effect starts, and
    where in it the voice starts moves with the console's power-on —in
    bsnes, from one run to the next, by up to two of the envelope's steps—.
    Measured from the tick, the steps fell across the attack differently
    each time, and a short effect's envelope correlated anywhere from 0.89
    to 1.00 with the same audio. The shifts of a whole step are for what is
    left: the decoder's first samples."""
    raw, source = wav(name)
    of_the_wav = _envelope(_sounding(numpy.array(raw, float)), source)
    recorded = _envelope(_sounding(samples), rate)
    n = min(len(recorded), len(of_the_wav)) - 5
    likeness = max(numpy.corrcoef(recorded[k:k + n], of_the_wav[:n])[0, 1]
                   for k in range(5))
    return likeness, recorded, of_the_wav


def test_with_msu_the_sound_effect_plays_whole_and_at_its_rate(tmp_path, core):
    """`Attack1` from the speaker: with the cartridge's `.msu`, the pitch
    is that of 22,050 Hz, it sounds like the WAV from end to end —the
    envelope follows it and ends silent, without the plateau the trimmed one
    repeats— and the bytes came from the `.msu`: the control, with the
    samples changed and the signature intact, sounds different."""
    msu = release_msu()
    samples, rate, new, sess = _from_the_speaker(tmp_path / "with", core)
    assert far(sess, "MSU_SE")[0] == 1, (
        "with MSU-1 and the cartridge's .msu, the ROM did not accept it for "
        "the effects: either it did not find the signature, or it did not "
        "look at it")
    assert not far(sess, "MSU_PLAYING")[0], (
        "on the kiosk no track was supposed to play: the effect's audio "
        "cannot be looked at alone")
    pitch = int.from_bytes(new[1:3], "little")
    expected = effect_height(22050, 100)
    assert pitch == expected, (
        "Attack1 started with pitch %d and that of 22,050 Hz is %d: the ROM "
        "did not take the .msu's, or the kiosk's package no longer fits at "
        "the WAV's rate" % (pitch, expected))

    likeness, recorded, of_the_wav = _likeness_to_the_wav(
        QUALITY[0], samples, rate)
    assert likeness > 0.92, (
        "Attack1's envelope with MSU-1 does not follow the WAV's (%.3f): it "
        "does not play whole, or not at its speed" % likeness)
    tail = recorded[-5:].mean() / recorded.max()
    tail_of_the_wav = of_the_wav[-5:].mean() / of_the_wav.max()
    assert tail < max(0.05, 2 * tail_of_the_wav), (
        "Attack1 with MSU-1 ends at %.0f%% of its peak and the WAV at "
        "%.0f%%: the trimmed one is playing, which repeats its last stretch "
        "until the end" % (100 * tail, 100 * tail_of_the_wav))

    changed, _rate, _new, control = _from_the_speaker(
        tmp_path / "control", core, _effects_changed(msu, signature=False))
    assert far(control, "MSU_SE")[0] == 1
    n = min(len(changed), len(samples))
    assert not numpy.array_equal(changed[:n], samples[:n]), (
        "with the .msu's samples changed Attack1 sounds the same: the ROM "
        "is not uploading it from there, and the above proves nothing")


def test_with_msu_a_routes_sound_effect_plays_whole(tmp_path, core):
    """A forced route's effect goes down the same path as a `PlaySound`'s
    —`sound_play`—, so with the cartridge's `.msu` it sounds the same:
    `Knock` on the yard, at the pitch of 22,050 Hz, with the WAV's
    envelope."""
    sess = playing(core, "sound-in-route", rom=card(tmp_path / "card"),
                   msu=True)
    sess.until("on the yard", lambda: sess.map_() == YARD, 600)
    samples, rate, new = _the_effect(sess)
    assert far(sess, "MSU_SE")[0] == 1, (
        "with MSU-1 and the cartridge's .msu, the ROM did not accept it for "
        "the effects")
    pitch = int.from_bytes(new[1:3], "little")
    expected = effect_height(22050, 100)
    assert pitch == expected, (
        "Knock started with pitch %d and that of 22,050 Hz is %d" % (
            pitch, expected))
    likeness, _recorded, _of_the_wav = _likeness_to_the_wav(
        "Knock", samples, rate)
    assert likeness > 0.92, (
        "Knock's envelope with MSU-1 does not follow the WAV's (%.3f)"
        % likeness)


def test_with_another_builds_msu_the_effects_come_from_the_rom(tmp_path, core):
    """A `.msu` that is not this cartridge's —well formed, with its
    signature, and other effects— is not read: Attack1 sounds as with an
    empty `.msu`, which is the ROM's, with its pitch."""
    msu = release_msu()
    other = _effects_changed(msu, signature=True)
    signature = cartridge("release").symbols["MSU_SIGNATURE_SIZE"]
    assert other[:signature] != msu[:signature]
    recordings = {}
    for name, file in (("empty", b""), ("other", other)):
        samples, _rate, new, sess = _from_the_speaker(tmp_path / name, core,
                                                      file)
        assert far(sess, "MSU_HAS")[0], "the MSU-1 did not turn on"
        assert far(sess, "MSU_SE")[0] == 2, (
            "with the %s .msu the ROM accepted it for the effects: it is not "
            "looking at the signature" % name)
        recordings[name] = (samples, new)
    (empty, new_empty), (from_other, new_other) = (recordings["empty"],
                                                   recordings["other"])
    assert new_other == new_empty
    # From the first sample that sounds: bsnes powers on with garbage in
    # the WRAM, and the frame the effect starts on moves with it. The voice
    # does too, by less than a sample or two of the recording, and then the
    # core's resampling gives other values for the same sound. So what is
    # asked is not the same samples but the same sound no further away than
    # **the recording is from itself one sample later**, the finest step it
    # can tell; another effect's samples are not that near.
    empty, from_other = _sounding(empty), _sounding(from_other)
    step = numpy.abs(numpy.diff(empty)).max()
    n = min(len(empty), len(from_other))
    apart = numpy.abs(from_other[:n] - empty[:n]).max()
    assert apart <= step, (
        "with another build's .msu Attack1 does not sound as with an empty "
        "one, %d away where a sample of delay is %d: the ROM uploaded "
        "something from there" % (apart, step))
    cartridge_bytes = _rom(sess)
    row = (in_the_rom(sess.symbol("sound_table"))
           + 7 * _sounds(sess).index(QUALITY))
    assert new_empty == cartridge_bytes[row:row + 7], (
        "without the .msu, Attack1 did not start with its `sound_table` "
        "row")


def test_with_msu_three_effects_play_at_once(tmp_path, core):
    """The jukebox, with the musicians' theme on the track and three
    effects on the same frame: voice 7, voice 6 and one of voices 0 to 5,
    with the three samples different. And the third one is heard: the same
    run with voices 0 to 5 turned off just before —`MSU_HAS` at zero, which
    is what `ex_allowed` looks at— sounds different, and the difference is
    audible."""
    recordings = []
    for turn_off in (False, True):
        sess = at_the_kiosk(tmp_path / ("three-%d" % turn_off), core)
        theme = audio.song_index(sess, "Rv540-1")
        sess.walk_until_blocked("up")
        state = None
        for k in range(600):
            before = len(sess.console.audio)
            if turn_off and sess.word("song_current") == theme:
                # Not reached by playing: this is the control, the same
                # frames without voices 0 to 5 for the effects.
                sess.console.write_ram(sess._ram("MSU_HAS"), [0])
            if not sess.running_a_page():
                sess.advance(*(["a"] if k % 2 == 0 else []))
            else:
                sess.run(1)
            seven = far(sess, "SE_FRAMES", 12)
            if seven[0] or seven[1]:
                state = (seven, far(sess, "SE2_FRAMES", 12),
                         far(sess, "EX_FRAMES", 26))
                break
        assert state is not None, "the jukebox's effects did not start"
        sess.run(60)
        recordings.append(array("h", bytes(sess.console.audio[before:])))
        if turn_off:
            continue
        assert far(sess, "MSU_PLAYING")[0] and sess.byte("music_off"), (
            "Rv540-1 did not play on the track: the SPC700 had the music and "
            "voices 0 to 5 do not belong to the effects")
        seven, six, extras = state
        busy = extras[25]               # EX_BUSY, behind EX_FRAMES and EX_IDX
        assert six[0] or six[1], "the second effect did not take voice 6"
        assert busy, (
            "with MSU-1 and the track playing, the third effect took none of "
            "voices 0 to 5")
        voice = (busy & -busy).bit_length() - 1
        idx = int.from_bytes(extras[12 + 2 * voice:14 + 2 * voice], "little")
        third = _rom(sess)[in_the_rom(sess.symbol("sound_table")) + 7 * idx]
        samples = {seven[5], six[5], third}
        assert len(samples) == 3, (
            "the three voices play samples %s: they are not the three effects"
            % sorted(samples))
    with_, without = recordings
    n = min(len(with_), len(without))
    difference = max(abs(a - b) for a, b in zip(with_[:n], without[:n]))
    assert difference >= AUDIBLE, (
        "with the third effect on one of voices 0 to 5 the audio differs by "
        "%d from the run without them: the third one is not heard"
        % difference)


def test_with_msu_a_sound_outside_the_package_goes_with_its_pitch_from_the_rom(
        tmp_path, core):
    """The other exit of `msu_pitch`: the sound is not in the package's
    list, and the pitch stays `sound_table`'s. It is the speaker with
    `PKG_MAP` changed, once on the kiosk, to a package whose list does not
    have Attack1 and does have some sound of a higher index —so the search
    stops by going past it and not only at $FFFF—: the ROM does not store
    which version it uploaded, so the list is the only thing it looks at."""
    one = cartridge("release")
    with open(one.rom, "rb") as f:
        rom = f.read()
    with open(os.path.join(one.directory, "effects.json")) as f:
        k = [tuple(s) for s in json.load(f)["sounds"]].index(QUALITY)

    def word(where):
        return int.from_bytes(rom[where:where + 2], "little")
    pkg = in_the_rom(one.symbols["se_msu_pitch_pkg"])
    pitches = in_the_rom(one.symbols["se_msu_sounds"])
    chosen = None
    for p in range(one.symbols["PACKAGES_N"]):
        where, indices = pitches + word(pkg + 2 * p), []
        while word(where) != 0xFFFF:
            indices.append(word(where))
            where += 2
        if k not in indices and any(i > k for i in indices):
            chosen = p
            if any(i < k for i in indices):
                break
    assert chosen is not None, "no package works for the test"

    _samples, _rate, new, sess = _from_the_speaker(tmp_path / "card", core,
                                                   package=chosen)
    assert far(sess, "MSU_SE")[0] == 1
    row = in_the_rom(one.symbols["sound_table"]) + 7 * k
    assert new[1:3] == rom[row + 1:row + 3], (
        "Attack1 with package %d, which does not carry it, started with "
        "pitch %d and sound_table's is %d" % (
            chosen, int.from_bytes(new[1:3], "little"), word(row + 1)))


def test_a_save_says_the_stream_is_no_longer_where_the_effects_left_it(
        tmp_path, core):
    """After a save the ROM seeks to the `.msu`'s start, so that the FX Pak
    writes its card. `MSU_SE_NEXT` is where the effects left the stream: an
    effect that starts right there is read without a seek, so the save has to
    make it nowhere, `$FFFFFF`. Until 2026-12-24 only a cartridge with several
    versions of a song did —`msu_data_seek`—, and an effect uploaded between
    a save and the next seek could have been read from the header. The place is
    poked: on the camp the map's own streams already made it nowhere."""
    sess = boot(core, rom=card(tmp_path / "card"), msu=True)
    to_the_camp(sess)
    assert far(sess, "MSU_SE")[0] == 1, "the effects do not come from the .msu"
    sess.console.write_ram(sess._ram("MSU_SE_NEXT"), [0x34, 0x12, 0x00])
    save_at_the_camp(sess)
    forget_saves(sess)
    assert far(sess, "MSU_SE_NEXT", 3) == b"\xff\xff\xff"
