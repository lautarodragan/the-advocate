"""The libretro cores the tests run a cartridge on, and where they are.

Two, always: snes9x is the one the goldens are taken with, and bsnes the one
that powers on with WRAM full of garbage, like the console, so a difference
between the two is uninitialised memory. bsnes needs the patch that exposes
its WRAM, `cores/bsnes-wram.patch` beside this package —`README.md` there
says how it is built—, and without it the tick clock cannot read the ROM's
tick.

Where they are belongs to the machine: these are the libretro packages'
paths, and a variable moves each one.
"""

import os

SNES9X = os.environ.get("SNES9X_CORE", "/usr/lib/libretro/snes9x_libretro.so")
BSNES = os.environ.get("BSNES_CORE", "/usr/lib/libretro/bsnes_libretro.so")

# And bsnes with the display-access audit, a third core: the same bsnes with
# `cores/bsnes-display-audit.patch` on top of the WRAM one. With its accurate
# PPU it counts every VRAM, CGRAM and OAM access the console would lose
# because the screen was being drawn: see `retro.Console.watch_the_display`.
# This is where A Blurred Line's `just audit-core`, in the ports, installs
# it by default, and where the-advocate's CI workflow puts it.
AUDIT = os.environ.get("AUDIT_CORE",
                       "/usr/local/lib/libretro/bsnes_audit_libretro.so")
# Its accurate PPU: the core's default is the fast one, which does not
# count.
ACCURATE = {"bsnes_ppu_fast": "OFF"}


# How each core is got, for the failure of a test that does not find it.
_HOW = {
    "SNES9X_CORE": "snes9x's libretro core, `make -C libretro` in "
                   "https://github.com/libretro/snes9x",
    "BSNES_CORE": "bsnes-libretro with `cores/bsnes-wram.patch`, "
                  "`cores/bsnes-frame-skip.patch`, "
                  "`cores/bsnes-audio-queue.patch` and "
                  "`cores/bsnes-sram.patch`: see `README.md` beside "
                  "this package",
    "AUDIT_CORE": "bsnes-libretro with `cores/bsnes-wram.patch`, "
                  "`bsnes-display-audit.patch`, `bsnes-msu-log.patch` and "
                  "`bsnes-audio-queue.patch`: see `README.md` beside this "
                  "package",
}


def require(core):
    """`core`, or the test fails saying where it was looked for and how it is
    got. A missing core is not a skip (taro's, 2026-12-05): a test that
    did not run would look, in the summary, the same as one that passed
    unless someone read the skips."""
    if not os.path.exists(core):
        import pytest
        var = {SNES9X: "SNES9X_CORE", BSNES: "BSNES_CORE",
               AUDIT: "AUDIT_CORE"}.get(core)
        how = (" (%s); %s points at another" % (_HOW[var], var)) if var else ""
        pytest.fail("no libretro core at %s%s" % (core, how), pytrace=False)
    return core


def core_name(core):
    """`snes9x`, `bsnes`… out of a core's path."""
    return os.path.basename(core).split("_")[0]
