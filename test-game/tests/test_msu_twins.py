"""What travels in the `.msu` looks and sounds the same as from the ROM.

`test-msu` carries in the `.msu` everything that can travel there —see
`pack_with_msu` in rm2k-snes-cartridge— and `test-msu-rom`, its twin,
carries it in the ROM: the same cartridge but for where it reads from.
What is loaded with a map is `test_msu_load.py`'s, byte for byte against
what the converter left; this looks at what that does not see, against the
twin:

* **booting**, on the meadow with its package's samples: the picture has
  to be the same frame by frame, because booting lasts `BOOT_FRAMES` even
  if loading from the `.msu` takes longer —but for the frames the screen
  comes on in, which that longer load moves—;
* **a battle**, with the battler from the `.msu`: the tester's
  `revived-conditions`, the Thorn, once open and still;
* **a map's music**, the bandstand's, whose samples go up as it loads. The
  sound is not compared sample by sample: the song starts when the load
  ends, and the `.msu`'s takes longer —see `lz2_msu`—, so the two
  recordings are shifted and the SPC700 does not align them to the frame.
  Their envelopes are compared, and the control is the same `.msu` with
  the samples at zero: if it sounded the same, the music would not be
  coming from there.

Both run with their `.msu` beside them.

Until 2026-11-29 it was A Blurred Line's `test_msu_twins.py`, in the
ports, on its own `test-msu` pair.
"""

import re

import numpy

from rm2k_snes_harness import SNES9X, cartridge, retro

from play import boot, go_to, run_case
from test_msu_required import beside, msu_of

MSU = "test-msu"
ROM = "test-msu-rom"

RECORD = 400            # frames, after loading
WINDOW = 512            # samples per point of the envelope
AUDIBLE = 1000


def _boot(tmp_path, core, name, msu=None):
    return boot(core, on=name, msu=True,
                rom=beside(tmp_path, name, msu_of(name) if msu is None else msu))


def test_the_boot_looks_the_same(tmp_path, core):
    assert cartridge(MSU).symbols["MSU_SPILLED"] > 0, (
        "test-msu carries nothing in the .msu")
    images = {}
    for name in (MSU, ROM):
        console = retro.Console(beside(tmp_path, name, msu_of(name)), core,
                                msu=True)
        images[name] = []
        for _ in range(120):
            console.run(1)
            images[name].append(retro.fifteen_bits(console.image()))
    # The frames the screen comes on in: the boot turns it on when the map is
    # loaded, mid-frame —the task `the-boot-turns-the-screen-on-mid-frame`,
    # in the-advocate-work—, and the `.msu`'s load ends later, by most of a
    # frame —lz2_msu reads byte by byte, and more travels there than in the
    # ROM's DMA—. So whether both come on in the same frame or the `.msu`'s
    # in the next one depends on where in its frame the ROM's load ends,
    # which moves with whatever the boot loads: both have happened. Those
    # frames are not compared; the rest are, because the boot lasts
    # BOOT_FRAMES on both.
    on = {name: next(k for k, image in enumerate(images[name])
                     if any(map(any, image)))
          for name in (MSU, ROM)}
    assert on[MSU] >= on[ROM], (
        "test-msu's screen comes on at frame %d, before its twin's at %d: "
        "the load from the .msu cannot be the faster one"
        % (on[MSU], on[ROM]))
    distinct = [k for k in range(120)
                if not on[ROM] <= k <= on[MSU]
                and images[MSU][k] != images[ROM][k]]
    assert not distinct, (
        "after booting, test-msu looks different from its twin in %d of 120 "
        "frames, the first one %d" % (len(distinct), distinct[0]))


def test_a_battle_looks_the_same(tmp_path, core):
    images = {}
    for name in (MSU, ROM):
        sess = _boot(tmp_path, core, name)
        run_case(sess, "revived-conditions")
        for _ in range(600):
            if sess.byte("menu_open"):
                break
            sess.console.run(1)
        else:
            raise AssertionError("the battle did not open in %s" % name)
        sess.console.run(120)
        images[name] = retro.fifteen_bits(sess.image())
    assert images[MSU] == images[ROM], (
        "test-msu's battle, with the battler from the .msu, does not look like "
        "its twin's")


def _envelope(sess):
    """The envelope of what sounds on reaching the bandstand, from when it
    sounds."""
    go_to(sess, "Bandstand")
    sess.until("the bandstand loaded", lambda: not sess.byte("fade_kind"), 400)
    sess.console.audio = bytearray()
    sess.console.run(RECORD)
    samples = numpy.frombuffer(bytes(sess.console.audio), dtype="<i2").astype(float)
    mono = samples[: len(samples) // 2 * 2].reshape(-1, 2).mean(1)
    audible = numpy.flatnonzero(numpy.abs(mono) > AUDIBLE)
    if not len(audible):
        return None
    mono = mono[audible[0]:]
    k = len(mono) // WINDOW
    return numpy.sqrt((mono[: k * WINDOW].reshape(k, WINDOW) ** 2).mean(1))


def _similarity(a, b):
    """The correlation of two envelopes, with the best shift of up to twenty
    windows: see above why they are not aligned."""
    n = min(len(a), len(b)) - 20
    return max(numpy.corrcoef(a[d:d + n], b[:n])[0, 1] for d in range(20))


def test_the_music_sounds_the_same(tmp_path):
    """On snes9x alone: the envelope is the SPC700's, which both cores
    emulate the same, and it is the suite's slowest of the three."""
    core = SNES9X
    msu = _envelope(_boot(tmp_path, core, MSU))
    rom = _envelope(_boot(tmp_path, core, ROM))
    assert rom is not None, "the bandstand does not sound in test-msu-rom"
    assert msu is not None, (
        "the bandstand does not sound with the samples from the .msu")
    similarity = max(_similarity(msu, rom), _similarity(rom, msu))
    assert similarity > 0.98, (
        "the bandstand's music with the samples from the .msu resembles the "
        "ROM's by %.3f" % similarity)

    # The control: the samples at zero, and the region's signature intact.
    # Each piece of the `.msu` goes from its unit to the next one's: the
    # labels that moved out are constants with the bank `MSU_SPILL_BANK`.
    s = cartridge(MSU).symbols
    changed = bytearray(msu_of(MSU))
    base = s["MSU_SPILL_AT"] * 256
    spilled = sorted((v & 0xFFFF, n) for n, v in s.items()
                     if v >> 16 == s["MSU_SPILL_BANK"])
    samples = 0
    for k, (unit, name) in enumerate(spilled):
        if re.fullmatch(r"sample_\d+", name):
            until = spilled[k + 1][0] if k + 1 < len(spilled) else None
            end = base + until * 256 if until else len(changed)
            changed[base + unit * 256:end] = bytes(end - base - unit * 256)
            samples += 1
    assert samples, "test-msu carries no sample in the .msu"
    silent = _envelope(_boot(tmp_path, core, MSU, bytes(changed)))
    assert silent is None or _similarity(silent, rom) < similarity - 0.1, (
        "with the .msu's samples at zero the music sounds the same: it does "
        "not come from there")
