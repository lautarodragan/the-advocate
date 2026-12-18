"""The libretro driver's two shortcuts change nothing a test sees.

`retro.Console.run` draws only the frames somebody is going to look at, and
a console of the same ROM as the previous one starts from the power-on
kept as a savestate instead of loading it again —see `POWER_ON_STATES`
there—. Both save a suite's CPU, and both are only worth it if the console
goes exactly the same way: the same screens where they are looked at, the
same WRAM and the same audio. Here the same play, with input and a write
to the WRAM halfway, goes four ways —drawing every frame or only the
looked-at ones, from a fresh load or from the kept power-on— and the four
have to agree byte for byte.

On snes9x the four ways; on bsnes, which skips since
`bsnes-frame-skip.patch` (2026-12-15), the two first, with `bsnes_entropy`
off so that two consoles start the same —the suites run it with garbage,
on purpose—. bsnes keeps no power-on.

And that a bsnes console's audio is its own: until
`bsnes-audio-queue.patch` (2026-12-15) the first batch a console handed
over carried the previous console's last samples, so its audio differed
from run to run in one process, and this file left it out.

What it does not cover: a savestate **in the middle** of a play. snes9x's
round trip —serialize and unserialize right away— is not exact: four bytes
of WRAM differ some hundred frames later, the stack where an interrupt
landed. That is why the frames are not drawn later by replaying them from
a state, which was measured and dropped, and why the kept power-on is only
taken before the first frame, where it is exact.
"""

import hashlib

import pytest

from rm2k_snes_harness import BSNES, SNES9X, cartridge, core_name, require
from rm2k_snes_harness import retro

FRAMES = 1500
LOOKED_AT = {1, 2, 40, 41, 233, 400, 401, 777, 1000, 1499, 1500}
WRITE_AT = 900
# bsnes with the WRAM at power-on the same every time.
BSNES_THE_SAME = {"bsnes_entropy": "None"}


def _buttons(n):
    if n % 97 == 0:
        return ("start",)
    if n % 31 == 0:
        return ("a",)
    if 300 < n < 600:
        return ("right",)
    if 600 <= n < 800:
        return ("down",)
    return ()


def _play(every_frame, fresh, core=SNES9X, options=None):
    """The play, drawing every frame or only the looked-at ones —in runs
    of several frames where the buttons do not change—, and what it
    leaves: the hashes of the looked-at screens, of the WRAM and of the
    audio, and how many frames it counted."""
    if fresh:
        retro._power_on.clear()
    console = retro.Console(cartridge().rom, core, options)
    screens = {}
    n = 0
    while n < FRAMES:
        n += 1
        console.hold(*_buttons(n))
        span = 1
        if not every_frame and n % 50 == 1:
            span = 7
            while span > 1 and (
                    any(m in LOOKED_AT or m == WRITE_AT
                        for m in range(n, n + span - 1))
                    or len({_buttons(m) for m in range(n, n + span)}) > 1):
                span -= 1
        last = n + span - 1
        console.run(span, draw=every_frame or last in LOOKED_AT)
        n = last
        if n in LOOKED_AT:
            screens[n] = hashlib.sha1(console.image().tobytes()).hexdigest()
        if n == WRITE_AT:
            console.write_ram(0x1F00, b"\x01")
    return (screens, hashlib.sha1(console.ram()).hexdigest(),
            hashlib.sha1(bytes(console.audio)).hexdigest(),
            console.frame_count)


@pytest.fixture(scope="module")
def reference():
    """Every frame drawn, from a fresh load: what the driver did before
    either shortcut."""
    require(SNES9X)
    return _play(every_frame=True, fresh=True)


@pytest.mark.parametrize("every_frame,fresh", [
    (False, True), (True, False), (False, False)],
    ids=["only-looked-at", "kept-power-on", "both"])
def test_the_shortcuts_leave_the_same_console(reference, every_frame, fresh):
    screens, wram, audio, frames = _play(every_frame, fresh)
    assert frames == reference[3]
    assert screens == reference[0], "a looked-at screen changed"
    assert wram == reference[1], "the WRAM went another way"
    assert audio == reference[2], "the audio went another way"


def test_a_frame_run_without_drawing_is_not_shown(reference):
    """Whoever runs a frame with `draw=False` and then looks at it gets a
    refusal, not the previous frame passed off as this one."""
    console = retro.Console(cartridge().rom, SNES9X)
    console.run(10)
    console.image()
    console.run(1, draw=False)
    with pytest.raises(RuntimeError, match="without drawing"):
        console.image()
    console.run(3)
    console.image()


@pytest.fixture(scope="module")
def bsnes_reference():
    """bsnes drawing every frame, from the same WRAM as any other."""
    require(BSNES)
    return _play(True, True, BSNES, BSNES_THE_SAME)


def test_bsnes_skipping_leaves_the_same_console(bsnes_reference):
    screens, wram, audio, frames = _play(False, True, BSNES, BSNES_THE_SAME)
    assert frames == bsnes_reference[3]
    assert screens == bsnes_reference[0], "a looked-at screen changed"
    assert wram == bsnes_reference[1], "the WRAM went another way"
    assert audio == bsnes_reference[2], "the audio went another way"


@pytest.mark.parametrize("core", [SNES9X, BSNES], ids=["snes9x", "bsnes"])
def test_the_first_frame_looked_at_after_a_reset_is_whole(core):
    """The way to a screen can go undrawn from the reset on —a saved game
    loaded, `play.load`—, and bsnes leaves the last line of the first frame
    it draws after one black: see `Console.run`."""
    screens = []
    for draw in (True, False):
        console = retro.Console(cartridge().rom, require(core), BSNES_THE_SAME
                                if core == BSNES else None)
        console.run(200)
        console.reset()
        console.run(200, draw=draw)
        console.run(1)
        screens.append(retro.fifteen_bits(console.image()))
    assert any(any(pixel) for pixel in screens[0][-256:]), (
        "the title's last line is black: this looks at nothing")
    assert screens[0] == screens[1]


def test_a_bsnes_console_hears_only_its_own_audio():
    """bsnes's libretro target queues its samples in a static buffer and
    hands them over when it fills, every 800 stereo frames —`audio_queue`
    in `target-libretro/libretro.cpp`—, and a frame makes some 799 of them
    at 48 kHz. Nothing emptied the buffer between games, so a console's
    first batch carried up to 799 frames of the previous console's last
    samples: what ran before in the process shifted what a test heard.
    `bsnes-audio-queue.patch` empties it when a game is unloaded, which
    `retro.Console` does before the next one loads.

    So a console's first frame hands over nothing yet, whatever the console
    before it stopped at. Without the patch, the next console's first
    frame hands a whole batch unless the previous console left fewer than
    two stereo frames queued, so of the four the chance that all are empty
    is negligible. Its sound is not looked at: the test game's first
    seconds are silence, and what the leftover changes is how much of it
    there is."""
    require(BSNES)
    heard = {}
    for before in (1, 2, 3, 7):
        retro.Console(cartridge().rom, BSNES, BSNES_THE_SAME).run(before)
        console = retro.Console(cartridge().rom, BSNES, BSNES_THE_SAME)
        console.run(1)
        heard[before] = len(console.audio)
    assert heard == {before: 0 for before in heard}, (
        "bytes of audio a console's first frame handed over, after one that "
        "ran so many frames: the previous console's samples, from a bsnes "
        "built without `bsnes-audio-queue.patch`?")


@pytest.mark.parametrize("core", [SNES9X, BSNES], ids=["snes9x", "bsnes"])
def test_a_frame_nobody_looks_at_is_not_drawn(core):
    """The core does skip: a bsnes built without `bsnes-frame-skip.patch`
    draws every frame anyway, and the suites pay for it without any test
    going red but this one."""
    console = retro.Console(cartridge().rom, require(core))
    console.run(5)
    drawn = console.frames_drawn
    console.run(20, draw=False)
    assert console.frames_drawn == drawn, (
        "%s drew %d of 20 frames it was told nobody would look at"
        % (core_name(core), console.frames_drawn - drawn))
    console.run(1)
    assert console.frames_drawn == drawn + 1
