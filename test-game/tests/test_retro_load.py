"""What one console leaves in a libretro core does not reach the next.

ctypes loads each core's `.so` once per process, so every `retro.Console`
of a suite on the same core runs in the same library, with its statics: a
console that does not leave the core as a frontend does, or a load the
core does not expect at that moment, shows up in a later test, which is
where it cannot be looked for.

Each case runs in a process of its own when what it shows is a crash, or
a static the first load of a process sets: in the suite's process both
were set by whatever ran before.
"""

import os
import shutil
import subprocess
import sys

import pytest

from rm2k_snes_harness import BSNES, SNES9X, cartridge
from rm2k_snes_harness import retro

HARNESS = os.path.dirname(os.path.dirname(os.path.abspath(retro.__file__)))

# A console booted, `k` frames run, the sample rate asked —the first time in
# the process— and another second run.
ASKED_LATE = """
import sys
sys.path.insert(0, sys.argv[1])
from rm2k_snes_harness import retro
console = retro.Console(sys.argv[2], core=sys.argv[3])
console.run(int(sys.argv[4]))
console.sample_rate()
console.run(60)
"""


def test_asking_the_sample_rate_after_some_frames_does_not_crash_bsnes():
    """bsnes's libretro target lowers its audio buffer's length when the
    timings are asked, and if the buffer already held more than the new
    length it writes past its end and segfaults: see `_load` in
    `retro.py`. Where the buffer is after `k` frames moves about a sixth
    of its length per frame, so twelve consoles go through every place at
    least once; before the fix, the sixth and the twelfth crashed."""
    if not os.path.exists(BSNES):
        pytest.skip("no libretro core at %s" % BSNES)
    crashed = []
    for k in range(1, 13):
        done = subprocess.run(
            [sys.executable, "-c", ASKED_LATE, HARNESS, cartridge().rom,
             BSNES, str(k)], capture_output=True, text=True)
        if done.returncode:
            crashed.append((k, done.returncode, done.stderr[-300:]))
    assert not crashed, (
        "asking bsnes for its timings after k frames ended the process "
        "(k, code, its end): %r" % crashed)


def _copy(tmp_path, name):
    """The cartridge alone in a directory of its own, loaded from there:
    `msu=True` is what makes a console load the ROM where it is."""
    directory = tmp_path / name
    directory.mkdir()
    rom = directory / os.path.basename(cartridge().rom)
    shutil.copyfile(cartridge().rom, rom)
    return str(rom)


def test_a_bsnes_console_does_not_start_with_the_previous_one_s_save(
        tmp_path):
    """bsnes saves the SRAM when a game is unloaded, as the `.srm` in the
    save directory the environment gives. Unloaded by the next console's
    load, it went beside the next ROM, which loaded it: every bsnes console
    started with the SRAM of the one before. Unloaded with the previous
    console's environment, it goes beside the previous ROM."""
    if not os.path.exists(BSNES):
        pytest.skip("no libretro core at %s" % BSNES)
    first, second = _copy(tmp_path, "first"), _copy(tmp_path, "second")
    retro.Console(first, BSNES, msu=True).run(2)
    retro.Console(second, BSNES, msu=True)
    beside = sorted(os.listdir(os.path.dirname(second)))
    assert beside == [os.path.basename(second)], (
        "the second bsnes console found %s beside its ROM when loading it: "
        "the first one's SRAM, which it starts with" % beside)
    assert any(name.endswith(".srm")
               for name in os.listdir(os.path.dirname(first))), (
        "the first console's SRAM was not saved beside its own ROM")


def test_a_console_that_gave_its_core_away_keeps_what_it_ran(tmp_path):
    """The console before keeps its last frame, which snes9x leaves in its
    own memory until somebody reads it —see `_on_video`— and which the
    next load frees or draws over; and it refuses to run, instead of
    running the newer console's game. The frame it should keep is a
    twin's: the same ROM, the same 150 frames, read at once."""
    reference = retro.Console(cartridge().rom, SNES9X)
    reference.run(150)
    shown = reference.image().tobytes()
    first = retro.Console(cartridge().rom, SNES9X)
    first.run(150)
    second = retro.Console(_copy(tmp_path, "second"), SNES9X, msu=True)
    second.run(2)
    assert second.image().tobytes() != shown, (
        "the second console's second frame is the first one's 150th: this "
        "case shows nothing")
    assert first.image().tobytes() == shown, (
        "the first console's last frame, read after the second one ran, "
        "is not the one it drew")
    with pytest.raises(RuntimeError, match="gave its core"):
        first.run(1)
