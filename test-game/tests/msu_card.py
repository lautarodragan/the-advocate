"""What the MSU-1 audio tests share: `release` on a card of its own, with
its `.msu` and its tracks beside it, and the few rules of the `.msu` and of
the effects they compute with.

The tests' console does not let the core see what is beside the cartridge
—`retro.Console` hands it a copy of the ROM in an empty directory—, so the
rest of the suite listens to the SPC700. These hand it a directory of
their own, as a card is: the ROM copied, and the `.msu` and the tracks the
build left beside `release`. `advocate build` renders the tracks from the
game's MIDIs with the SoundFont it is given, as `justfile`'s `cartridges`
says.

Until 2026-11-30 this was A Blurred Line's, in the ports: `_with_tracks`
and `_game` of its `tests/abl/test_msu.py` and `test_msu_effects.py`, and
`tests/harness/music.py` and `msu.py`.
"""

import glob
import hashlib
import json
import math
import os
import shutil
import wave

from rm2k_snes_harness import cartridge

# The test game's folder, where `Sound/` is.
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RELEASE = "release"
# A BRR block: its header and eight bytes of samples.
BLOCK_BYTES = 9
# A track's header: "MSU1" and the loop point, in samples. Its audio is
# 16-bit stereo at 44.1 kHz. A property of the MSU-1's format.
TRACK_HEADER = 8
TRACK_RATE = 44100


def tracks_of(base):
    """{number: path} of the `<base>-N.pcm` files next to the ROM."""
    return {int(path[len(base) + 1:-len(".pcm")]): path
            for path in glob.glob(glob.escape(base) + "-*.pcm")
            if path[len(base) + 1:-len(".pcm")].isdigit()}


def release_msu():
    """The bytes of the `.msu` the build left beside `release`."""
    with open(os.path.splitext(cartridge(RELEASE).rom)[0] + ".msu", "rb") as f:
        return f.read()


def card(directory, msu=None):
    """`release` copied to `directory`, with `msu` —the bytes of a `.msu`;
    `release`'s own if None— and links to every track beside it. Returns
    the path to hand the core with `msu=True`."""
    rom = cartridge(RELEASE).rom
    base = os.path.splitext(rom)[0]
    tracks = tracks_of(base)
    assert tracks, (
        "%s has no MSU-1 tracks beside it, so these tests listen to nothing: "
        "`just cartridges` renders them" % rom)
    os.makedirs(directory)
    sfc = os.path.join(directory, os.path.basename(rom))
    shutil.copyfile(rom, sfc)
    other = os.path.splitext(sfc)[0]
    with open(other + ".msu", "wb") as f:
        f.write(release_msu() if msu is None else msu)
    for number, path in tracks.items():
        os.symlink(path, "%s-%d.pcm" % (other, number))
    return str(sfc)


def track_seconds(sess, name):
    """How long song `name`'s track is, in seconds, by the size of its
    `.pcm`: the build cuts it where RPG_RT loops, at the MIDI's end."""
    with open(os.path.join(sess.cartridge.directory, "music.json")) as f:
        number = next(s["track"] for s in json.load(f)["songs"]
                      if s["name"] == name)
    base = os.path.splitext(sess.cartridge.rom)[0]
    size = os.path.getsize("%s-%d.pcm" % (base, number))
    return (size - TRACK_HEADER) / 4 / TRACK_RATE


def far(sess, name, length=1):
    """`length` bytes of RAM from symbol `name`, far RAM ones too."""
    return sess.console.ram(sess._ram(name), length)


def msu_entries(msu):
    """The bytes of each entry of `msu` —`release`'s `.msu` or a copy of
    it—, by the index its build left beside it, `msu-index.json`."""
    with open(os.path.join(cartridge(RELEASE).directory,
                           "msu-index.json")) as f:
        index = [tuple(e) for e in json.load(f)]
    return index, [msu[where:where + length] for where, length in index]


def msu_header(msu, signature):
    """The index a `.msu` carries in its own header, `(where, length)` per
    entry: after the signature, the game's four bytes, the version and the
    count, eight bytes per entry. See "The `.msu` file" in the book."""
    count = int.from_bytes(msu[signature + 6:signature + 8], "little")
    return [(int.from_bytes(msu[at:at + 4], "little"),
             int.from_bytes(msu[at + 4:at + 8], "little"))
            for at in range(16, 16 + 8 * count, 8)]


def signed_msu(msu):
    """The same `.msu` with its signature recomputed by the format's rule
    —the first bytes of the sha256 of everything after it, up to the end of
    the last entry its header names—: with other bytes inside, it is the
    well-formed `.msu` of another build."""
    signature = cartridge(RELEASE).symbols["MSU_SIGNATURE_SIZE"]
    entries = msu_header(msu, signature)
    end = max([16 + 8 * len(entries)]
              + [where + length for where, length in entries])
    return (hashlib.sha256(msu[signature:end]).digest()[:signature]
            + msu[signature:])


def wav(name):
    """(the samples, the rate) of an effect's WAV in `Sound/`, as the
    compiler reads it (`read_wav_bytes` in `effects.rs` of
    `rm2k-snes-audio`): in mono —the channels averaged, truncating— and in
    sixteen-bit integers —an eight-bit one centred and shifted up—."""
    path = os.path.join(ROOT, "Sound", name + ".wav")
    with wave.open(path, "rb") as file:
        channels, width = file.getnchannels(), file.getsampwidth()
        rate, data = file.getframerate(), file.readframes(file.getnframes())
    if width == 1:
        raw = [(b - 128) << 8 for b in data]
    else:
        assert width == 2, "%s: %d-byte samples" % (path, width)
        raw = [int.from_bytes(data[i:i + 2], "little", signed=True)
               for i in range(0, len(data) - 1, 2)]
    if channels > 1:
        # Rust's division, towards zero, and not Python's floor.
        raw = [math.trunc(sum(raw[i:i + channels]) / channels)
               for i in range(0, len(raw) - channels + 1, channels)]
    return raw, rate


def effect_height(rate, tempo):
    """The DSP pitch register of an effect at that rate and that tempo: 4096
    is 32 kHz, the DSP's own rate, and RM2k's tempo, from 50 to 150,
    stretches it; the register has fourteen bits. Rounded half away from
    zero, as the compiler does."""
    return min(math.floor(rate * 4096 / 32000 * tempo / 100 + 0.5), 0x3FFF)
