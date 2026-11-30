"""A cartridge that needs MSU-1 does not boot without it: it shows a screen
that says so, and nothing else.

A game whose ROM is not enough carries in the `.msu` what does not fit
—`[rom] msu = "required"` in its project; see `pack_with_msu` in
rm2k-snes-cartridge—, and without the `.msu` it has nowhere to get it
from. So booting asks, before loading anything, whether there is MSU-1,
whether the `.msu` belongs to this cartridge —its signature— and whether
the region of what did not fit belongs to this build —its own—: see
`msu_required` in runtime/msu1.s. If something fails, the screen the
converter draws —`msu_missing.rs` in rm2k-snes-convert— and the console
stays there.

The test game fits in the ROM, so this runs on `test-msu`, which carries
everything in the `.msu` on purpose —see `advocate.toml`—. That what
travels there arrives right is `test_msu_load.py`'s; this looks at the
door. In snes9x and in bsnes, which implement the data port the same way,
against the same golden.

Until 2026-11-29 it was A Blurred Line's `test_msu_required.py`, in the
ports, on its own `test-msu`.
"""

import os
import shutil

from PIL import Image

from rm2k_snes_harness import cartridge, current, golden, retro

MSU = "test-msu"
# More than the boot: the screen comes up before counting `BOOT_FRAMES`, so
# on this frame, if it came up, it is still, and if not, the game is
# already on its map.
FRAMES = 240


def msu_of(name):
    """The `.msu` the build left beside the cartridge `name`, as bytes."""
    with open(os.path.splitext(cartridge(name).rom)[0] + ".msu", "rb") as f:
        return f.read()


def beside(tmp_path, name, msu):
    """The cartridge `name`'s ROM copied alone to a directory of its own,
    with `msu` —bytes, or None— beside it as its `.msu`: the path to hand
    the core with `msu=True`."""
    rom = cartridge(name).rom
    directory = os.path.join(tmp_path, name)
    os.makedirs(directory, exist_ok=True)
    sfc = os.path.join(directory, os.path.basename(rom))
    shutil.copyfile(rom, sfc)
    if msu is not None:
        with open(os.path.splitext(sfc)[0] + ".msu", "wb") as f:
            f.write(msu)
    return sfc


def _boot(tmp_path, core, msu):
    console = retro.Console(beside(tmp_path, MSU, msu), core, msu=True)
    console.run(FRAMES)
    return console, console.image()


def _booted(console):
    """Whether the game got through the door: the main loop already counted
    ticks. It only holds if it got through: `ticks` is zeroed after the
    door, and without getting through bsnes leaves there the garbage its
    WRAM starts with. That is why what says it did not get through is the
    golden."""
    low, high = console.ram(cartridge(MSU).symbols["ticks"] & 0xFFFF, 2)
    return low | high << 8


def test_without_the_msu_it_shows_it_is_missing_and_does_not_boot(tmp_path, core):
    console, image = _boot(tmp_path, core, None)
    golden("msu-missing", image, core)


def test_with_another_builds_msu_neither(tmp_path, core):
    """The region of what did not fit with another signature, and the
    `.msu`'s header intact: another build's `.msu`, with the same
    backgrounds and effects, and the ROM does not take it. What it cannot
    see is the region damaged with its signature intact: it cannot hash
    megabytes on booting."""
    msu = bytearray(msu_of(MSU))
    msu[cartridge(MSU).symbols["MSU_SPILL_AT"] * 256] ^= 0xFF
    console, image = _boot(tmp_path, core, bytes(msu))
    golden("msu-missing", image, core)


def test_with_its_msu_it_boots(tmp_path, core):
    console, image = _boot(tmp_path, core, msu_of(MSU))
    missing = os.path.join(current().goldens, "msu-missing.png")
    assert (retro.fifteen_bits(image)
            != retro.fifteen_bits(Image.open(missing))), (
        "with its .msu beside it, the ROM shows it is missing")
    assert _booted(console), (
        "with its .msu beside it, the game did not get through the door: "
        "`msu_required` does not take the .msu the packing wrote")
