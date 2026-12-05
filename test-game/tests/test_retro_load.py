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
import subprocess
import sys

import pytest

from rm2k_snes_harness import BSNES, cartridge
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
