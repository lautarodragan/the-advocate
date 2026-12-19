"""Each package's own samples, from the `.msu`: `--msu-versions`.

`test-msu-versions` is a cartridge whose converter wrote, for each audio
package, its own version of its music's samples into the `.msu`, at the
rate the package's ARAM allows —`versions.rs` in rm2k-snes-audio, and
`runtime/msu_versions.s`—. The ROM takes them only with this cartridge's
`.msu` and no tracks; then each entry of the directory holds a version
instead of the bank's, and every pitch the music writes is the bank's times
that version's rate over the bank's.

The maps are the meadow, where it boots, and the bandstand's rooms, whose
packages are full: see `test_music_package.py`.

What is asked:

* with its `.msu` and no tracks, it takes them, and each pitch the music
  writes to a voice is the one the same ROM writes without the `.msu`
  times the factor of the version in ARAM: the shadow of the DSP's
  registers, `MUS_SHADOW`, frame by frame;
* the music sounds the same, and comes from the `.msu`: its level and
  its notes against the same ROM's without the `.msu`, and the control is
  the `.msu` with the versions' bytes at zero, as `test_msu_twins.py`
  does;
* through a door to a package with other versions, the hall, every
  sample of its song is in ARAM, at the version the package says;
* with another cartridge's `.msu`, or the probe's track on the card, it
  does not: the bank, as always.

The pitch and the door on both cores: `FAR_VID` and the switch live in
far RAM, which bsnes starts with garbage.
"""

import os

import numpy

from rm2k_snes_harness import SNES9X, cartridge

import audio
from play import boot, go_to
from test_bandstand import HALL, through_the_door
from test_msu_required import beside, msu_of

NAME = "test-msu-versions"
# The `FAR_MUSIC` gap the versions live in: see runtime/msu_versions.s.
VID, ON = 0x100, 0x98
FRAMES = 600
RECORD = 600


def _boot(tmp_path, msu, tracks=(), core=SNES9X):
    sfc = beside(tmp_path, NAME, msu)
    for number in tracks:
        with open("%s-%d.pcm" % (os.path.splitext(sfc)[0], number), "wb") as f:
            f.write(b"MSU1" + bytes(4) + bytes(4 * 32040))
    return boot(core, on=NAME, msu=True, rom=sfc)


def _far(sess, offset, length=1):
    return sess.console.ram(sess._ram("FAR_MUSIC") + offset, length)


def _rom(name):
    with open(cartridge(name).rom, "rb") as f:
        return f.read()


def _factor(entry, vid):
    """The factor of `entry`'s version `vid` over the bank's rate, in
    4096ths, as the ROM has it: `msv_first` and `msv_factor`."""
    if not vid:
        return 4096
    s = cartridge(NAME).symbols
    rom = _rom(NAME)
    first = int.from_bytes(
        rom[audio.in_the_rom(s["msv_first"]) + 2 * entry:][:2], "little")
    at = audio.in_the_rom(s["msv_factor"]) + 2 * (first + vid - 1
                                                  - s["MSV_ROW0"])
    return int.from_bytes(rom[at:at + 2], "little")


def _table_pitches():
    """For each SRCN, every pitch the music's tables have for it: the
    bank's pitch of every note any song can play with that sample. Up to the
    next symbol, which is where `music_pitches` ends."""
    s = cartridge(NAME).symbols
    start = s["music_pitches"]
    end = min(v for v in s.values() if v > start and v >> 16 == start >> 16)
    rom = _rom(NAME)
    pitches = audio.in_the_rom(start)
    samples = audio.in_the_rom(s["music_samples"])
    seen = {}
    for k in range(0, end - start - 1, 2):
        seen.setdefault(rom[samples + k], set()).add(
            rom[pitches + k] | rom[pitches + k + 1] << 8)
    return seen


def _pitches(sess, frames=FRAMES):
    """For each SRCN on a voice, the pitches it was written with.

    Only the voices that have had a note in this song, `MUS_VIEWS`: the
    shadow of one that has not is whatever the WRAM held —on purpose: its
    first note writes without looking at it, see `mus_write`—, and bsnes
    starts the WRAM with garbage. Read without that, a silent voice whose
    garbage SRCN was a sample the bandstand plays failed the case with a
    pitch past 14 bits, and the bank's garbage widened what was
    expected."""
    seen = {}
    for _ in range(frames):
        sess.console.run(1)
        shadow = sess.console.ram(sess._ram("MUS_SHADOW"), 0x80)
        views = sess.byte("MUS_VIEWS")
        for v in range(8):
            if not views & (1 << v):
                continue
            srcn = shadow[16 * v + 4]
            seen.setdefault(srcn, set()).add(
                shadow[16 * v + 2] | shadow[16 * v + 3] << 8)
    return seen


def _at_the_bandstand(sess):
    go_to(sess, "Bandstand")
    sess.until("the bandstand loaded", lambda: not sess.byte("fade_kind"), 400)


def _scaled(pitch, factor):
    value = (pitch * factor + 2048) >> 12
    while value > 0x3FFF:
        value >>= 1
    return value


def test_the_pitch_is_the_bank_s_times_the_version_s_factor(tmp_path, core):
    bank = _boot(tmp_path / "bank", None, core=core)
    assert bank.byte("MSU_HAS") == 0
    _at_the_bandstand(bank)
    expected = _pitches(bank)
    for srcn, pitches in _table_pitches().items():
        expected.setdefault(srcn, set()).update(pitches)

    sess = _boot(tmp_path / "versions", msu_of(NAME), core=core)
    assert _far(sess, ON)[0] == 1, (
        "with its .msu and no tracks test-msu-versions did not take the "
        "versions")
    _at_the_bandstand(sess)
    got = _pitches(sess)
    vid = _far(sess, VID, cartridge(NAME).symbols["SE_FIRST"])
    scaled = 0
    for srcn, pitches in got.items():
        if srcn >= len(vid) or srcn not in expected:
            continue
        f = _factor(srcn, vid[srcn])
        want = {_scaled(p, f) for p in expected[srcn]}
        assert pitches <= want, (
            "entry %d, version %d (factor %d/4096): pitches %s that are not "
            "the bank's %s times it"
            % (srcn, vid[srcn], f, sorted(pitches - want)[:4],
               sorted(expected[srcn])[:4]))
        scaled += f != 4096
    assert scaled, "no entry the bandstand played had a version of its own"


def _record(sess):
    """What the bandstand sounds like, in mono, and at what rate: snes9x
    mixes at 44100 with MSU-1 and at 32040 without, and the bank's boot has
    no `.msu`."""
    _at_the_bandstand(sess)
    sess.console.audio = bytearray()
    sess.console.run(RECORD)
    samples = numpy.frombuffer(bytes(sess.console.audio),
                               dtype="<i2").astype(float)
    return (samples[: len(samples) // 2 * 2].reshape(-1, 2).mean(1),
            sess.console.sample_rate())


def _notes(mono, rate):
    """How much of what sounds falls on each of the twelve pitch classes,
    80 Hz to 4 kHz, over the whole recording.

    Not the envelope, as `test_msu_twins.py` compares: there the bytes are
    the same, and here each sample is at another rate, which changes its
    attacks —the bandstand's envelopes resembled each other by 0.65, and
    their notes by 0.998—. What has to hold is that the same notes sound,
    in tune, and this is what a wrong pitch or a wrong sample moves."""
    size = 4096
    hop = size // 2
    k = (len(mono) - size) // hop
    frames = numpy.stack([mono[i * hop:i * hop + size] for i in range(k)])
    power = numpy.abs(numpy.fft.rfft(frames * numpy.hanning(size))) ** 2
    hz = numpy.fft.rfftfreq(size, 1 / rate)
    heard = (hz > 80) & (hz < 4000)
    pc = numpy.round(12 * numpy.log2(hz[heard] / 440)).astype(int) % 12
    total = power[:, heard].sum(0)
    return numpy.array([total[pc == c].sum() for c in range(12)])


def test_the_music_sounds_the_same_and_comes_from_the_msu(tmp_path):
    bank, bank_rate = _record(_boot(tmp_path / "bank", None))
    ver, ver_rate = _record(_boot(tmp_path / "versions", msu_of(NAME)))
    level = numpy.sqrt((ver ** 2).mean() / (bank ** 2).mean())
    assert 0.7 < level < 1.4, (
        "the bandstand with the versions sounds %.2f times the bank's" % level)
    alike = numpy.corrcoef(_notes(ver, ver_rate), _notes(bank, bank_rate))[0, 1]
    assert alike > 0.99, (
        "the bandstand's notes with the versions resemble the bank's by %.3f"
        % alike)
    # The control: every package's run at zero, the signature intact. Every
    # entry the bandstand plays has a version, so it is silence.
    s = cartridge(NAME).symbols
    rom_bytes = _rom(NAME)
    at = audio.in_the_rom(s["msv_pkg"])
    starts = [int.from_bytes(rom_bytes[at + 6 * p + 2:][:4], "little")
              for p in range(s["PACKAGES_N"])]
    changed = bytearray(msu_of(NAME))
    start = min(x for x in starts if x)
    changed[start:] = bytes(len(changed) - start)
    zero, _ = _record(_boot(tmp_path / "zero", bytes(changed)))
    assert numpy.sqrt((zero ** 2).mean() / (bank ** 2).mean()) < 0.3, (
        "with the versions' bytes at zero the bandstand still sounds: its "
        "music does not come from the .msu")


def test_a_door_to_another_package_brings_its_versions(tmp_path, core):
    sess = _boot(tmp_path, msu_of(NAME), core=core)
    _at_the_bandstand(sess)
    through_the_door(sess, "up")
    assert sess.map_() == HALL
    sess.console.run(120)
    index = sess.cartridge.maps.index(HALL)
    songs, _ = audio.package_samples(sess, index)
    wanted = {e for song in songs for e in audio.song_samples(sess, song)}
    missing = sorted(wanted - audio.samples_in_aram(sess))
    assert not missing, "the hall's samples %s are not in ARAM" % missing
    vid = _far(sess, VID, cartridge(NAME).symbols["SE_FIRST"])
    assert any(vid[e] for e in wanted), (
        "none of the hall's samples is a version of its own")


def test_another_msu_or_the_tracks_keep_the_bank(tmp_path):
    other = bytearray(msu_of(NAME))
    other[0] ^= 0xFF                       # another cartridge's signature
    sess = _boot(tmp_path / "other", bytes(other))
    _at_the_bandstand(sess)
    assert _far(sess, ON)[0] == 2
    assert not any(_far(sess, VID, cartridge(NAME).symbols["SE_FIRST"]))
    probe = cartridge(NAME).symbols["MSV_PROBE"]
    if probe:
        sess = _boot(tmp_path / "tracks", msu_of(NAME), tracks=[probe])
        _at_the_bandstand(sess)
        assert _far(sess, ON)[0] == 2, (
            "with the probe's track on the card the versions were taken")
