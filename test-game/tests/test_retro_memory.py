"""A console that is over goes, and takes its memory with it.

A suite opens thousands of consoles in a few processes, and each one has
its audio, its frame and its core, with the ROM inside. Until 2026-12-17
nothing freed the old ones but Python's cycle collector, whenever it passed
—a console held its ctypes callbacks, which were its own methods—; what it
freed stayed in glibc's heap; and bsnes, some 160 MB, stayed in every
process that had opened it once. A process of A Blurred Line's suite grew
to 1.8 GB, and the whole suite to some 5. See `_Tenant`, `CLOSED_WHEN_OVER`
and `M_MMAP_THRESHOLD` in `retro.py`.

What it does not cover: how much a live console holds —its core, and the
audio of all it ran—.
"""

import gc
import os
import subprocess
import sys
import tracemalloc
import weakref

import pytest
from PIL import Image

from rm2k_snes_harness import AUDIT, BSNES, cartridge, require, retro

HARNESS = os.path.dirname(os.path.dirname(os.path.abspath(retro.__file__)))


@pytest.fixture
def no_collector():
    gc.disable()
    yield
    gc.enable()


@pytest.mark.parametrize("fresh", [False, True], ids=["kept", "fresh"])
def test_a_console_nobody_holds_is_freed_with_no_collector(
        core, fresh, no_collector):
    """There and then, and the next one on its core —from the kept power-on,
    or loading its ROM again— runs."""
    first = retro.Console(cartridge().rom, core)
    first.run(3)
    left = weakref.ref(first)
    del first
    assert left() is None, "a console nobody holds is still alive"
    if fresh:
        retro._power_on.clear()
    second = retro.Console(cartridge().rom, core)
    second.run(3)
    second.image()


def test_a_console_still_held_keeps_what_it_ran(core, no_collector):
    """Its core goes to the next console, and its last frame, its audio and
    its counts stay with it. Its end, later, does not take the core from the
    one that has it now."""
    first = retro.Console(cartridge().rom, core)
    first.run(60)
    image, audio = first.image().tobytes(), bytes(first.audio)
    second = retro.Console(cartridge().rom, core)
    second.run(30)
    assert first.image().tobytes() == image
    assert audio and bytes(first.audio) == audio
    assert first.frame_count == 60
    with pytest.raises(RuntimeError, match="gave its core"):
        first.run()
    del first
    second.run(30)
    second.image()


def _open(core):
    with open("/proc/self/maps") as maps:
        return os.path.realpath(core) in maps.read()


@pytest.mark.parametrize("core", [BSNES, AUDIT], ids=["bsnes", "audit"])
def test_bsnes_leaves_the_process_with_its_console(core, no_collector):
    """bsnes keeps most of its memory after `retro_deinit`, so its `.so` is
    closed. It is still open here if it was built with symbols the linker
    marks unique (`nm -D`, a `u`): those are never closed."""
    console = retro.Console(cartridge().rom, require(core))
    console.run(3)
    assert _open(core)
    del console
    assert not _open(core), "%s is still in the process" % core


# In a process of its own: what is measured is the process. Each console
# gets 8 MB of audio, some minute of play.
GROWTH = """
import gc, sys
sys.path.insert(0, sys.argv[1])
from rm2k_snes_harness import retro

def megabytes():
    with open("/proc/self/smaps_rollup") as file:
        return next(int(line.split()[1]) for line in file
                    if line.startswith("Pss_Anon:")) / 1024

def console():
    it = retro.Console(sys.argv[2], core=sys.argv[3])
    it.run(3)
    it.audio += bytes(b"\\x01") * (8 << 20)

gc.disable()
for _ in range(3):
    console()
before = megabytes()
kept = []
for _ in range(12):
    console()
    # Something small that stays, after each one: what a heap cannot shrink
    # past.
    kept.append(bytearray(100_000))
print(megabytes() - before)
"""


def test_opening_consoles_in_a_row_does_not_grow(core):
    """Twelve more consoles, 96 MB of audio between them, and the process
    stays within two consoles' of where it was."""
    done = subprocess.run(
        [sys.executable, "-c", GROWTH, HARNESS, cartridge().rom, core],
        capture_output=True, text=True, timeout=120)
    assert done.returncode == 0, done.stderr
    grown = float(done.stdout.split()[-1])
    assert grown < 16, "twelve consoles grew the process by %.0f MB" % grown


def test_what_is_freed_goes_back_to_the_system():
    """What frees a ROM, or a console's audio, gives its pages back, even
    with something newer still in use: glibc's own threshold, risen by the
    first one freed, would leave them in the heap."""
    code = GROWTH.split("gc.disable()")[0].replace("def console", "def _") + """
blocks = [b"\\x01" * (16 << 20)]
blocks.clear()
before = megabytes()
for _ in range(8):
    blocks.append(b"\\x01" * (8 << 20))
newer = bytearray(b"\\x01" * 100_000)
blocks.clear()
print(megabytes() - before)
"""
    done = subprocess.run([sys.executable, "-c", code, HARNESS],
                          capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stderr
    left = float(done.stdout.split()[-1])
    assert left < 8, "%.0f MB freed and still in the process" % left


def test_a_screen_at_fifteen_bits_weighs_its_pixels():
    """A test that looks at a whole scene keeps hundreds of screens at 15
    bits: one is three bytes a pixel, and not an object for each."""
    # One before, for what PIL imports the first time.
    retro.fifteen_bits(Image.new("RGB", (256, 224)))
    tracemalloc.start()
    try:
        screen = retro.fifteen_bits(Image.new("RGB", (256, 224)))
        weighs = tracemalloc.get_traced_memory()[0]
    finally:
        tracemalloc.stop()
    assert len(screen) == 256 * 224
    assert weighs < 3 * 256 * 224 + 4096


def test_a_screen_at_fifteen_bits_is_its_pixels():
    """What the tests do with one: walk it, index it, slice it and compare
    it, with another and with a list; and the three low bits, which each
    core fills its own way, count for nothing."""
    image = Image.new("RGB", (4, 2), (66, 130, 255))
    image.putpixel((1, 1), (8, 0, 7))
    screen = retro.fifteen_bits(image)
    ground, dot = (8, 16, 31), (1, 0, 0)
    pixels = [ground] * 5 + [dot] + [ground] * 2
    assert list(screen) == pixels and screen == pixels
    assert screen[5] == dot and screen[-3] == dot
    assert screen[4:6] == [ground, dot]
    with pytest.raises(IndexError):
        screen[8]
    other = Image.new("RGB", (4, 2), (65, 135, 248))
    assert retro.fifteen_bits(other) != screen
    other.putpixel((1, 1), (15, 7, 0))
    assert retro.fifteen_bits(other) == screen
    assert retro.fifteen_bits(other) != pixels[:-1]
