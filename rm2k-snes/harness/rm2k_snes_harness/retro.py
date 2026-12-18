"""Drives a libretro core from Python. No X, no clock, no sleeps.

`retro_run()` advances exactly one frame, the D-pad goes in frame by frame and
the framebuffer comes out through the video callback. A case stops being "sleep
45 seconds and take a picture of the screen" and becomes "run N frames with
Right held and look at frame N". That fixes two things at once: the suite stops
waiting in real time, and stops depending on how many frames the machine
managed to emulate while we slept.

The three installed cores work —snes9x, bsnes and mesen-s— and all three draw
**the same frame at 15 bits**, which is the precision the tests compare at: 0
pixels of difference out of 57344, measured on map 7 at 180 frames. Three
independent emulators agreeing is what makes any of them credible as a
second opinion.

All three took a while to work because of bugs in this file, not in them, and
all three failed silently or in a way that did not point at the cause. It is
worth writing down what each one required, because the libretro contract does
not say it that clearly:

  * **The order of the calls.** The video, audio and input callbacks go AFTER
    `retro_init`, not before; only the environment one goes before. mesen-s
    keeps the pointer inside an object that `retro_init` creates, so calling
    it before writes into nothing: segfault in `retro_set_video_refresh`,
    without a message. It is the order RetroArch uses.
  * **`need_fullpath`.** bsnes declares it in `retro_get_system_info` and its
    `retro_load_game` **ignores `game->data` completely**: it does
    `program->superFamicom.location = string(game->path)` and opens the file
    itself. With `path` set to NULL it loaded "" and returned true anyway, so
    the ROM never got in: the screen stayed black, the audio played —the APU
    runs without a ROM— and nobody said anything. Here the path is always
    passed, and the data only to whoever does not ask for the file.
  * **The system directory.** mesen-s cuts `retro_load_game` short on the
    first line if `GET_SYSTEM_DIRECTORY` answers no. It returned false and
    that was it.
  * **Answering "no such variable" to `GET_VARIABLE` is not neutral.** The core
    keeps values nobody chose. Here the first value of each list is answered,
    which is the default by libretro convention, and on top of that go the
    ones in CORE_OPTIONS.

What is left out on purpose: `GET_LOG_INTERFACE` is answered no. The callback
is a variadic printf and ctypes does not build those; the three cores put up
with it and only diagnostic messages are lost.
"""
import _ctypes
import collections.abc
import contextlib
import ctypes
import os
import shutil
import sys
import tempfile
import weakref

from PIL import Image

# The suite's core. It is not the most accurate —bsnes is— but the fastest by
# far: 2747 frames per second against 121. The justfile chooses with CORE.
CORE = "/usr/lib/libretro/snes9x_libretro.so"

# The environment commands that are needed. The rest are answered no, which
# is legal: the core has to make do with its default values.
ENV_GET_OVERSCAN = 2
ENV_GET_CAN_DUPE = 3
ENV_GET_SYSTEM_DIRECTORY = 9
ENV_SET_PIXEL_FORMAT = 10
ENV_GET_VARIABLE = 15
ENV_SET_VARIABLES = 16
ENV_GET_SAVE_DIRECTORY = 31
# `47 | RETRO_ENVIRONMENT_EXPERIMENTAL`: snes9x asks it at the start of
# every frame, and with the video bit clear it emulates the frame without
# drawing it —`IPPU.RenderThisFrame`— and does not call the video callback.
# The audio bit it ignores on purpose, and only the hard-disable one, which
# is never answered here, would stop the DSP. bsnes does not ask. See
# `Console.run`.
ENV_GET_AUDIO_VIDEO_ENABLE = 47 | 0x10000
AV_ENABLE_VIDEO, AV_ENABLE_AUDIO = 1, 2
PIXEL_FORMATS = {0: "0RGB1555", 1: "XRGB8888", 2: "RGB565"}

# The cores whose power-on is kept as a savestate, so that the next console
# of the same ROM, with the same options and in the same process, starts
# from it instead of loading the ROM again: snes9x spends ~50 ms in
# `retro_init` and `retro_load_game` for an 8 MB cartridge, and the suites
# open thousands of consoles. **Not bsnes**: its power-on is meant to differ
# every time —`bsnes_entropy` fills the WRAM with garbage, which is what
# `test_cores.py` lives on—, and reusing one would give every console the
# same garbage. Its `library_name`.
POWER_ON_STATES = {"Snes9x"}

# The cores that are told not to draw the frames nobody is going to look
# at: see `Console.run`. Only the measured ones; another core that asks
# `ENV_GET_AUDIO_VIDEO_ENABLE` —mesen-s, Mesen2— is told to draw every
# frame until somebody measures that skipping changes nothing in it.
#
# bsnes asks only with `cores/bsnes-frame-skip.patch`, beside this package:
# drawing is some two fifths of a frame of its fast PPU. Its accurate PPU
# —the audited core's `ACCURATE`— draws every frame whatever it is told, and
# a bsnes without the patch never asks, so both keep drawing. What its fast
# PPU keeps only on drawn frames —the mosaic counter, and the sprites' range
# and time over flags of `$213E`— no game of ours reads.
SKIPS_DRAWING = {"Snes9x", "bsnes"}

# The cores that leave the process with their console: its game unloaded,
# the core deinitialised and its `.so` closed, the moment nobody holds the
# console any more. bsnes has some 160 MB a process —its bus' tables for
# the whole address space, 80, its fast PPU's statics, 40, and the ROM—, a
# suite's worker opens it for one test in several, and most of it stays
# after `retro_deinit`: only closing the `.so` gives it back. Opening it
# again costs 15 to 30 ms on the 210 to 250 a bsnes console takes anyway,
# since it keeps no power-on. Until 2026-12-17 each worker kept every core it had
# ever opened, plain bsnes and the audited one at once.
#
# Not snes9x, whose next console starts from the power-on it has loaded.
# And only the measured ones: closing a `.so` that left a thread running, as
# Mesen2's might, would crash.
CLOSED_WHEN_OVER = {"bsnes"}


# The lines the project compares. Each core returns the height it wants
# —bsnes and snes9x 224, mesen-s 239— and the excess is cropped around the
# center, which is where the usual window falls: with mesen-s the crop comes to
# (239-224)/2 = 7 and it is exactly the one that makes the three cores agree
# at 0 pixels.
HEIGHT = 224

# What has to be forced on each core so that it draws the same as the others,
# and so that the test measures what we want. The key is the `library_name`
# the core declares, not the file name.
CORE_OPTIONS = {
    # The 150% gamma is a television's, and here the comparison is against a
    # Python reference that does not model it: with the default, bsnes differs
    # from snes9x in 56189 pixels out of 57344; with 100 it differs in 0.
    #
    # And the entropy goes to the maximum on purpose, which is the reason this
    # core is worth it: bsnes fills the WRAM with garbage at power-on, like
    # the real console, and snes9x leaves it at zero. Commenting out the two
    # lines that initialize `route_n`/`route_i` in the runtime —the bug taro
    # found while playing and the suite did not see— over 20 runs of map 7:
    # with "None" they differ in 0, with "Low" in 3 and with "High" in 11. With
    # the healthy ROM, 20 runs out of 20 give the same frame, so this does not
    # make the suite flaky: only a red that does not always repeat, and a red
    # like that is a real bug. To reproduce it, `bsnes_entropy=None`.
    "bsnes": {"bsnes_video_gamma": "100", "bsnes_entropy": "High"},
}

# A byte of eight bits per channel at the five the console has.
_FIVE_BITS = bytes(value >> 3 for value in range(256))


class FifteenBits(collections.abc.Sequence):
    """A screen at 15 bits: its pixels as `(r, g, b)`, row by row, of five
    bits each. A sequence like any other —it is indexed, sliced, walked and
    compared—, kept as its bytes: two screens are compared at once and not
    pixel by pixel in Python, and one weighs three bytes a pixel, which is
    what a test that looks at every frame of a scene keeps hundreds of. A
    list of tuples until 2026-12-18, which took a suite one second in
    seventeen."""

    __slots__ = ("_bytes",)

    def __init__(self, image):
        self._bytes = image.convert("RGB").tobytes().translate(_FIVE_BITS)

    def __len__(self):
        return len(self._bytes) // 3

    def __iter__(self):
        data = self._bytes
        return zip(data[0::3], data[1::3], data[2::3])

    def __getitem__(self, at):
        if isinstance(at, slice):
            return list(self)[at]
        at = range(len(self))[at] * 3
        return tuple(self._bytes[at:at + 3])

    def __eq__(self, other):
        if isinstance(other, FifteenBits):
            return self._bytes == other._bytes
        return list(self) == other

    def __hash__(self):
        return hash(self._bytes)


def fifteen_bits(image):
    """The image at 15 bits, which is what the console can show: each core
    expands the console's 5 bits per channel to 8 its own way —snes9x writes
    65 where bsnes writes 66—, and dropping the three low bits undoes exactly
    that expansion and nothing else. Comparing two cores, or a core against a
    capture taken with the other one, is only meaningful at this depth."""
    return FifteenBits(image)


# RETRO_DEVICE_JOYPAD, in the order libretro numbers them.
BUTTONS = {"b": 0, "y": 1, "select": 2, "start": 3, "up": 4, "down": 5,
           "left": 6, "right": 7, "a": 8, "x": 9, "l": 10, "r": 11}


class DisplayAccess(tuple):
    """What the PPU refused on one frame: how many VRAM writes it dropped,
    VRAM reads it gave 0 for, CGRAM writes it put on the entry being drawn
    and OAM writes on the sprite being evaluated, and the line and dot of
    the last of them. `frame` is the console's, counted in video frames."""
    __slots__ = ()
    FIELDS = ("frame", "vram_writes", "vram_reads", "cgram_writes",
              "oam_writes", "line", "dot")

    def __new__(cls, *values):
        return tuple.__new__(cls, values)

    def __getattr__(self, name):
        return self[self.FIELDS.index(name)]

    def __repr__(self):
        return ("frame %s: %d VRAM writes, %d VRAM reads, %d CGRAM, %d OAM; "
                "the last on line %d, dot %d" % self)


class DisplayAudit(ctypes.Structure):
    """The counters `bsnes-display-audit.patch` keeps in the core, in its
    order: see `DisplayAccessAudit` there."""
    _fields_ = [(name, ctypes.c_uint32) for name in DisplayAccess.FIELDS[1:]]

    def any(self):
        return bool(self.vram_writes or self.vram_reads or self.cgram_writes
                    or self.oam_writes)

    def seen(self, frame):
        return DisplayAccess(frame, *(getattr(self, name)
                                      for name, _ in self._fields_))


class MsuAccess(ctypes.Structure):
    """One access to the MSU-1 that `bsnes-msu-log.patch` logged: a write
    to `$2000 + reg` (`kind` WRITE), a read of `$2000` (READ), with the
    value written or read and the status `$2000` gave just before; or a run
    of reads of the data port, `$2001` (DATA), with how many in `value`, up
    to 255. And where the track was playing, in bytes of its `.pcm`. See
    `MSU1AccessLog` there."""
    _fields_ = [("kind", ctypes.c_uint8), ("reg", ctypes.c_uint8),
                ("value", ctypes.c_uint8), ("status", ctypes.c_uint8),
                ("play_offset", ctypes.c_uint32)]

    WRITE, READ, DATA = 0, 1, 2

    def __repr__(self):
        if self.kind == self.DATA:
            return "%d reads of $2001" % self.value
        return ("%s $%04X %s $%02X (status $%02X, track at %d)"
                % ("write" if self.kind == self.WRITE else "read",
                   0x2000 + self.reg, "<-" if self.kind == self.WRITE
                   else "->", self.value, self.status, self.play_offset))


class MsuLog(ctypes.Structure):
    _fields_ = [("count", ctypes.c_uint32), ("entries", MsuAccess * 256)]


class SystemInfo(ctypes.Structure):
    _fields_ = [("library_name", ctypes.c_char_p),
                ("library_version", ctypes.c_char_p),
                ("valid_extensions", ctypes.c_char_p),
                ("need_fullpath", ctypes.c_bool),
                ("block_extract", ctypes.c_bool)]


class Variable(ctypes.Structure):
    _fields_ = [("key", ctypes.c_char_p), ("value", ctypes.c_char_p)]


class GameInfo(ctypes.Structure):
    _fields_ = [("path", ctypes.c_char_p), ("data", ctypes.c_void_p),
                ("size", ctypes.c_size_t), ("meta", ctypes.c_char_p)]


class AvInfo(ctypes.Structure):
    _fields_ = [("base_width", ctypes.c_uint), ("base_height", ctypes.c_uint),
                ("max_width", ctypes.c_uint), ("max_height", ctypes.c_uint),
                ("aspect_ratio", ctypes.c_float),
                ("fps", ctypes.c_double), ("sample_rate", ctypes.c_double)]


# **What is big goes back to the system when it is freed.** By default glibc
# gives an allocation pages of its own only above a threshold that rises, up
# to 32 MB, each time one of those is freed: after the first ROM, the rest
# —8 MB each—, the audio and bsnes's buffers come out of the heap, and what
# is freed in the middle of a heap stays in the process. Set by hand it
# stays where it is put. From here and not `MALLOC_MMAP_THRESHOLD_` in a
# recipe, which glibc reads when a process starts: this reaches every suite
# and every xdist worker, whoever launches them. It costs about a
# millisecond a console, the pages of a ROM read again. A libc without
# `mallopt` goes on as it was.
M_MMAP_THRESHOLD = -3                           # glibc's `malloc.h`
_libc = ctypes.CDLL(None)
if hasattr(_libc, "mallopt"):
    _libc.mallopt(M_MMAP_THRESHOLD, 1 << 20)


class _Scratch:
    """A directory of its own for a console's copy of the ROM, deleted when
    nobody holds it any more, or at exit: there is no `retro_deinit` marking
    the end. The power-on cache holds it too, because the core keeps the
    path it was loaded from."""

    def __init__(self):
        self.path = tempfile.mkdtemp(prefix="retro-")
        weakref.finalize(self, shutil.rmtree, self.path, True)


class _PowerOn:
    """A core's state right after loading a ROM, before its first frame:
    see `POWER_ON_STATES`. A single one per core, the last ROM loaded, which
    is what a suite's process opens again and again."""

    def __init__(self, data, forced, scratch, path, directory, pixel_format,
                 state):
        self.data = data
        self.forced = forced
        self.scratch = scratch
        self.path = path
        self.directory = directory
        self.pixel_format = pixel_format
        self.state = state


# By core path. A process has one copy of each `.so`, so a core is a single
# console at a time and its cache is a single power-on.
_power_on = {}

# By core path too, who has the core now: the last console created on it. **A
# new load first unloads the previous game and deinitialises the core**
# —`retro_unload_game` and `retro_deinit`, as a frontend does when it
# closes a game—, and the previous console, if somebody still holds it, is
# left as it was, with its frames and its audio, but without a core: see
# `Console._leave`. Until 2026-12-05 the next console called `retro_init`
# over a core that still had the previous game loaded, and bsnes, whose
# `retro_init` makes a new `Program` without deleting the old one and whose
# `retro_load_game` unloads whatever the console still has, did two things
# with it: it kept every console's `Program`, some 9 MB each, until the
# process ended; and it saved the previous game's SRAM as the `.srm` beside
# the new ROM —where the new console's environment says saves go— and loaded
# it, so every bsnes console started with the SRAM of the one before.
_tenant = {}


class _Tenant:
    """A console's hold of its core: what the core keeps pointers to, which
    has to outlive the console. The core has the six callbacks until
    another console puts its own in, and unloading a game asks the
    environment for the save directory, so they are here and not in the
    console.

    **It does not hold the console, and neither do its callbacks** —they
    reach it through a weak reference—, so a console, with its audio and
    its last frame, is freed the moment nobody holds it. Until 2026-12-17
    the callbacks were the console's own methods, kept on the console: a
    cycle, and the ROM and the audio of every console a process had opened
    stayed until Python's cycle collector happened to pass.
    `test_retro_memory.py` holds it, with the collector off."""

    def __init__(self, console, core, lib, scratch, directory, closes):
        self.console = console = weakref.ref(console)
        self.core = core
        self.lib = lib
        self.scratch = scratch
        self.closes = closes

        def on_env(cmd, data):
            # Before the console: unloading asks it once the console is gone.
            if (cmd in (ENV_GET_SYSTEM_DIRECTORY, ENV_GET_SAVE_DIRECTORY)
                    and data):
                ctypes.cast(data, ctypes.POINTER(ctypes.c_char_p))[0] = (
                    directory)
                return True
            alive = console()
            return alive is not None and alive._on_env(cmd, data)

        def on_video(*frame):
            alive = console()
            if alive is not None:
                alive._on_video(*frame)

        # These two whole here, with no method of the console's behind: the
        # core calls them a dozen times a frame between them, and a second
        # call each was 2% of snes9x's frame.
        def on_audio(data, frames):
            alive = console()
            if data and alive is not None:
                alive.audio += ctypes.string_at(data, frames * 4)  # 2 s16
            return frames

        def on_state(port, device, index, ident):
            alive = console()
            return 1 if (port == 0 and alive is not None
                         and ident in alive.held) else 0

        self.env = ctypes.CFUNCTYPE(ctypes.c_bool, ctypes.c_uint,
                                    ctypes.c_void_p)(on_env)
        self.video = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_uint,
                                      ctypes.c_uint, ctypes.c_size_t)(on_video)
        self.audio = ctypes.CFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p,
                                      ctypes.c_size_t)(on_audio)
        self.audio_one = ctypes.CFUNCTYPE(None, ctypes.c_int16,
                                          ctypes.c_int16)(lambda i, d: None)
        self.poll = ctypes.CFUNCTYPE(None)(lambda: None)
        self.state = ctypes.CFUNCTYPE(ctypes.c_int16, ctypes.c_uint,
                                      ctypes.c_uint, ctypes.c_uint,
                                      ctypes.c_uint)(on_state)

    def unload(self):
        self.lib.retro_unload_game()
        self.lib.retro_deinit()

    def over(self):
        """Nobody holds the console any more. If its core is one of
        `CLOSED_WHEN_OVER` and no newer console has it, it goes."""
        if self.closes and _tenant.get(self.core) is self:
            del _tenant[self.core]
            self.unload()
            _ctypes.dlclose(self.lib._handle)


# The answers to `GET_VARIABLE`, by their text: the core keeps the pointer
# it is given, for as long as it wants —the game of a kept power-on is
# still loaded when the console that loaded it is gone—, so each answer is
# made once and stays for the whole process, as the core does.
_answers = {}


class Console:

    def __init__(self, rom, core=CORE, options=None, msu=False):
        # One `CDLL` for as long as the core is open, so closing it once
        # closes it: see `_Tenant.over`.
        # From here on the previous console's end does not close it: the
        # collector could end that one at any line below.
        previous = _tenant.get(core)
        if previous is not None:
            previous.closes = False
        self.lib = ctypes.CDLL(core) if previous is None else previous.lib
        self._forced = dict(options or {})
        self.pixel_format = 0
        # The options the core declares, with their default value. Answering
        # "no such variable" is not the same as having no opinions: bsnes
        # leaves the luminance at zero and returns a black screen with the
        # audio playing anyway. A real frontend answers the first value of the
        # list, which is the default by libretro convention.
        self.options = {}
        self.frame = None           # (bytes, width, height, pitch) of the last one
        # Frames run, counted by `run` and not by the video callback, which
        # a frame run without drawing does not call.
        self.frame_count = 0
        # And the frames the core drew: what tells a core that skips from
        # one that was told to and drew anyway.
        self.frames_drawn = 0
        # Inside `unseen`: nothing is drawn, whatever `run` is told.
        self._unseen = False
        self.held = set()
        self.audio = bytearray()
        # Whether the frame that starts is drawn, and whether the last one
        # run was: see `run`.
        self._draw = True
        # Whether the next frame is the first since the power-on or a reset:
        # see `run`.
        self._first = True
        self._drawn = True
        # Where the core left the last frame drawn, until somebody reads
        # it: see `frame`.
        self._shown = None
        for name, restype in (("retro_serialize_size", ctypes.c_size_t),
                              ("retro_serialize", ctypes.c_bool),
                              ("retro_unserialize", ctypes.c_bool)):
            getattr(self.lib, name).restype = restype

        info = SystemInfo()
        self.lib.retro_get_system_info(ctypes.byref(info))
        self.name = "%s %s" % (info.library_name.decode(),
                               info.library_version.decode())
        # bsnes opens the file itself and does not even look at `data`. See
        # the docstring.
        wants_path = info.need_fullpath
        self._forced = dict(CORE_OPTIONS.get(info.library_name.decode(), {}),
                            **self._forced)

        data = open(rom, "rb").read()
        # **Whoever creates the console decides the MSU-1, not the
        # directory.** The cores look for `<rom>.msu` and `<rom>-N.pcm` next to
        # the path they are given —bsnes in `program.cpp`, with the path's
        # `Location::notsuffix`—, and none has a libretro option not to. Since
        # `release/` carries the tracks, loading its `abl.sfc` as is made the
        # suite run with the SPC700 silenced or not depending on whether they
        # were built: with them, 1200 frames of the title screen give different
        # audio in snes9x and in bsnes. So by default the core receives a
        # **copy** in a directory of its own, empty. A copy and not a symlink:
        # snes9x and bsnes do not follow the link —measured—, but the copy does
        # not depend on what each core does and comes for free, because the
        # bytes are already read.
        #
        # And the system and save directory —mesen-s does not load without
        # it— is that same one: if it were the ROM's, a core looking there
        # would also find the tracks.
        # A console of the same ROM as the previous one starts from its
        # power-on, which is kept: see `POWER_ON_STATES`. The MSU-1 never,
        # because then the core opens the tracks next to the ROM when
        # loading it.
        library = info.library_name.decode()
        # See `SKIPS_DRAWING`.
        self._skips = library in SKIPS_DRAWING
        cached = _power_on.get(core)
        if (msu or library not in POWER_ON_STATES or cached is None
                or cached.data != data or cached.forced != self._forced):
            cached = None
        scratch = None
        if msu:
            path = os.path.abspath(rom)
        elif cached is not None:
            path = cached.path
            scratch = cached.scratch
        else:
            # Each console has its own, so two at once do not step on each
            # other.
            scratch = _Scratch()
            path = os.path.join(scratch.path, os.path.basename(rom))
            with open(path, "wb") as handle:
                handle.write(data)
        directory = (cached.directory if cached is not None else
                     ctypes.c_char_p(os.path.dirname(path).encode()))
        self._gone = False

        # The previous console of this core gives it up before any callback
        # of this one goes in: its unload asks its own environment where its
        # saves go. From a kept power-on the game stays loaded —it is the
        # same ROM's, and `retro_unserialize` puts it back— so there is
        # nothing to unload. See `_tenant`.
        if previous is not None:
            console = previous.console()
            if console is not None:
                console._leave()
                del console
            if cached is None:
                previous.unload()
        tenant = _Tenant(self, core, self.lib, scratch, directory,
                         library in CLOSED_WHEN_OVER)

        # The environment one before retro_init, the rest after: it is
        # RetroArch's order, and the only one mesen-s does not crash with. See
        # the docstring. From a kept power-on there is no `retro_init`: it
        # would throw away the loaded ROM.
        self.lib.retro_set_environment(tenant.env)
        if cached is None:
            self.lib.retro_init()
        self.lib.retro_set_video_refresh(tenant.video)
        self.lib.retro_set_audio_sample(tenant.audio_one)
        self.lib.retro_set_audio_sample_batch(tenant.audio)
        self.lib.retro_set_input_poll(tenant.poll)
        self.lib.retro_set_input_state(tenant.state)
        # Only now does the core hold none of the previous tenant's, which
        # goes here. At exit nothing is unloaded, as ever.
        _tenant[core] = tenant
        weakref.finalize(self, tenant.over).atexit = False

        if cached is not None:
            self.pixel_format = cached.pixel_format
            if not self.lib.retro_unserialize(
                    cached.state, ctypes.c_size_t(len(cached.state))):
                raise RuntimeError("the core did not take back its power-on")
        else:
            # Whatever is kept is not what the core has loaded any more.
            _power_on.pop(core, None)
            self._load(rom, path, data, wants_path)
            if not msu and library in POWER_ON_STATES:
                size = self.lib.retro_serialize_size()
                state = ctypes.create_string_buffer(size)
                if self.lib.retro_serialize(state, ctypes.c_size_t(size)):
                    _power_on[core] = _PowerOn(
                        data, dict(self._forced), scratch, path,
                        directory, self.pixel_format, state)

        # The display-access audit, if the core has one: see
        # `watch_the_display`. It is zeroed here because it lives in the
        # `.so`, which the previous console may have left open: without
        # this, a console would inherit its counts.
        # A core that does not know the id answers null, or a size that is
        # not the audit's.
        self.lib.retro_get_memory_data.restype = ctypes.c_void_p
        self.lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = self.lib.retro_get_memory_data(self.MEMORY_DISPLAY_AUDIT)
        size = self.lib.retro_get_memory_size(self.MEMORY_DISPLAY_AUDIT)
        self._audit = (DisplayAudit.from_address(base)
                       if base and size == ctypes.sizeof(DisplayAudit) else None)
        if self._audit is not None:
            ctypes.memset(base, 0, ctypes.sizeof(DisplayAudit))
        self._watching = False
        self.display_accesses = []
        # And the MSU-1's accesses, from `bsnes-msu-log.patch`, which the
        # same core carries: zeroed for the same reason.
        base = self.lib.retro_get_memory_data(self.MEMORY_MSU_LOG)
        size = self.lib.retro_get_memory_size(self.MEMORY_MSU_LOG)
        self._msu_log = (MsuLog.from_address(base)
                         if base and size == ctypes.sizeof(MsuLog) else None)
        if self._msu_log is not None:
            ctypes.memset(base, 0, ctypes.sizeof(MsuLog))

    def _leave(self):
        """Gives the core to the next console: what this one already ran
        stays —its last frame, copied now, its audio, its counts— for
        whoever still holds it, and what would ask the core raises."""
        if self._shown is not None:
            data, w, h, pitch = self._shown
            self._frame = (ctypes.string_at(data, pitch * h), w, h, pitch)
            self._shown = None
        # Both live in the core: the next console's, from now on.
        self._audit = self._msu_log = None
        self._gone = True

    def _core(self):
        """The core, if this console still has it; see `_tenant`."""
        if self._gone:
            raise RuntimeError(
                "this console gave its core to a newer one on the same core "
                "—a libretro core is a single console per process—: what "
                "it ran is still here, but it cannot run or be asked any "
                "more")
        return self.lib

    def _load(self, rom, path, data, wants_path):
        """`retro_load_game`, with the ROM from scratch."""
        # The bytes themselves and not a copy, and nobody keeps them for the
        # core: libretro promises them only during `retro_load_game`, and
        # the cores copy what they want of them.
        game = GameInfo(path.encode(),
                        None if wants_path
                        else ctypes.cast(ctypes.c_char_p(data),
                                         ctypes.c_void_p),
                        len(data), None)
        # snes9x writes "Map_LoROMMap" to standard output when loading. It is a
        # printf from the core, not from Python, so silencing it requires
        # moving the descriptor and not redirecting sys.stdout. It would
        # clutter the log of every case in the suite. And libc's buffer has to
        # be flushed before restoring the descriptor: the printf does not write
        # right away, it stays in the buffer and only comes out when the
        # process ends, that is, when the redirection is no longer there.
        saved = os.dup(1)
        devnull = os.open(os.devnull, os.O_WRONLY)
        sys.stdout.flush()
        os.dup2(devnull, 1)
        try:
            loaded = self.lib.retro_load_game(ctypes.byref(game))
        finally:
            _libc.fflush(None)
            os.dup2(saved, 1)
            os.close(devnull)
            os.close(saved)
        if not loaded:
            raise SystemExit("the core could not load %s" % rom)
        # **The timings are asked right after loading, before any frame**,
        # as a frontend does, and not only when somebody wants the sample
        # rate. bsnes's libretro target keeps its audio in a static buffer
        # that it hands over when the index reaches `audio_buffer_max`
        # —`audio_queue`, in `target-libretro/libretro.cpp`—, a static
        # that starts at 1920 values and that `retro_get_system_av_info`
        # lowers to 1600 for an NTSC game. Asked for the first time with
        # more than 1600 values already in the buffer, the index never
        # equals it again: it writes past the buffer's end, over
        # `Emulator::platform`, and the next sample segfaults in
        # `Emulator::Audio::process`. The index is not reset by a load
        # —only by an unload, and only with `cores/bsnes-audio-queue.patch`,
        # which a core built elsewhere may lack—, and the length stays
        # lowered for as long as the `.so` is open, so asking
        # at every load keeps the first one before any frame. Until
        # 2026-12-05 only `sample_rate` asked, and the first test in a
        # process to want it on bsnes —the test game's
        # `test_msu_effects.py`— crashed one time in six, depending on
        # how much audio the consoles before it had left in the buffer.
        self.lib.retro_get_system_av_info(ctypes.byref(AvInfo()))

    def _on_env(self, cmd, data):
        if cmd == ENV_SET_VARIABLES and data:
            arr = ctypes.cast(data, ctypes.POINTER(Variable))
            i = 0
            while arr[i].key:
                text = arr[i].value.decode()
                # "Description; one|two|three" -> the default is the first.
                default = text.split(";", 1)[-1].strip().split("|")[0].strip()
                self.options[arr[i].key.decode()] = default
                i += 1
            self.options.update(self._forced)
            return True
        if cmd == ENV_GET_VARIABLE and data:
            var = ctypes.cast(data, ctypes.POINTER(Variable))
            key = var[0].key.decode() if var[0].key else ""
            if key not in self.options:
                return False
            # The core keeps the pointer: see `_answers`.
            answer = self.options[key]
            var[0].value = _answers.setdefault(answer, answer.encode())
            return True
        if cmd == ENV_SET_PIXEL_FORMAT:
            self.pixel_format = ctypes.cast(
                data, ctypes.POINTER(ctypes.c_int))[0]
            return self.pixel_format in PIXEL_FORMATS
        if cmd == ENV_GET_OVERSCAN:
            # No cropping: we want the whole framebuffer, which is what the
            # console captures, not what a television would let through.
            ctypes.cast(data, ctypes.POINTER(ctypes.c_bool))[0] = True
            return True
        if cmd == ENV_GET_CAN_DUPE:
            # Yes: a repeated frame arrives with data set to NULL and
            # `_on_video` keeps the previous one, which is exactly what the
            # console shows.
            ctypes.cast(data, ctypes.POINTER(ctypes.c_bool))[0] = True
            return True
        if cmd == ENV_GET_AUDIO_VIDEO_ENABLE and self._skips:
            # Whether to draw the frame that starts: see `run`. The audio is
            # always wanted. Any other core gets the no it always got.
            if data:
                ctypes.cast(data, ctypes.POINTER(ctypes.c_int))[0] = (
                    AV_ENABLE_AUDIO | (AV_ENABLE_VIDEO if self._draw else 0))
            return True
        return False

    def _on_video(self, data, w, h, pitch):
        # snes9x's and bsnes's are not copied here: almost no frame is read,
        # and copying every one was 2% of a suite. snes9x draws into
        # `GFX.Screen` and bsnes's libretro target into its `videoOut`, which
        # stay as they are until the next frame drawn, so `frame` copies it
        # then. The rest are copied now, because nobody measured where they
        # leave it. A repeated frame arrives with data set to NULL, and the
        # previous one holds.
        if data:
            self.frames_drawn += 1
        if data and self._skips:
            self._shown = (data, w, h, pitch)
        elif data:
            self._frame = (ctypes.string_at(data, pitch * h), w, h, pitch)
            self._shown = None

    @property
    def frame(self):
        """`(bytes, width, height, pitch)` of the last frame drawn. If the
        last frame run was not drawn —`run` with `draw=False`—, there is
        nothing to show, and it says so."""
        if not self._drawn:
            raise RuntimeError(
                "the last frame was run without drawing it (`run` with "
                "draw=False), so there is no screen to look at: whoever "
                "runs the frames has to draw the one that is looked at")
        if self._shown is not None:
            data, w, h, pitch = self._shown
            self._frame = (ctypes.string_at(data, pitch * h), w, h, pitch)
            self._shown = None
        return self._frame

    @frame.setter
    def frame(self, value):
        self._frame = value
        self._shown = None

    def hold(self, *names):
        """Which buttons are held from now on."""
        self.held = {BUTTONS[n] for n in names}

    @contextlib.contextmanager
    def unseen(self):
        """Inside it no frame is drawn, whatever `run` is told: for a way to
        somewhere —a title passed, a menu gone through— made of loops that
        end on a condition of the RAM, which cannot know which frame is
        their last, when whoever calls them knows that nobody looks at any.
        `frame` refuses after it until another frame is drawn, as after any
        `run` with `draw=False`."""
        before, self._unseen = self._unseen, True
        try:
            yield
        finally:
            self._unseen = before

    @contextlib.contextmanager
    def seen(self):
        """Inside it `run` draws as it is told, even inside an `unseen`: for
        a photo taken on the way."""
        before, self._unseen = self._unseen, False
        try:
            yield
        finally:
            self._unseen = before

    def run(self, frames=1, draw=True):
        """Advances `frames` frames, drawing them, or **without drawing
        them** if `draw` is false.

        Drawing is a quarter of what a frame costs in snes9x —measured on
        the nine games, 25% to 30%—, and almost no frame of a suite is
        looked at: ABL's, the other games' boots and the test game run some
        two million and capture fewer than fifteen thousand. snes9x lets the
        frontend say, frame by frame, whether to draw
        —`ENV_GET_AUDIO_VIDEO_ENABLE`—, and what a frame does to the console
        does not depend on whether it is drawn: `test_retro.py` holds it, and
        the goldens too; bsnes asks too, with `bsnes-frame-skip.patch`. A
        core that does not ask draws every frame, as always, and then `draw`
        changes nothing.

        `draw=False` is for whoever knows nobody is going to look at these
        frames —a clock that is still not on the tick it was asked for—;
        if somebody does, `frame` and `image` refuse instead of showing an
        old frame. **It is not the default, not even for all but the last of
        several frames**, because what is on the screen is not always the
        last frame's: after an `stp` snes9x stops emulating and shows the
        last frame it drew, so the title's End, run sixty frames drawing
        only the last, showed the menu from before the fade instead of
        black. Only a loop whose clock advances to the end knows that its
        last frame was emulated and drawn."""
        lib = self._core()
        draw = draw and not self._unseen
        audit = self._audit if self._watching else None
        for _ in range(frames):
            if audit is not None:
                ctypes.memset(ctypes.addressof(audit), 0,
                              ctypes.sizeof(audit))
            # The first frame since the power-on or a reset is drawn whatever
            # it is told: bsnes's fast PPU, on the first one it draws after
            # either, clears the lines of its output outside the visible ones
            # —`PPU::refresh`, in its `ppu-fast/ppu.cpp`—, and counts the
            # last visible one among them, so that frame has it black.
            # Somebody may look at the next one drawn.
            self._draw = draw or self._first
            self._first = False
            lib.retro_run()
            self.frame_count += 1
            if audit is not None and audit.any():
                self.display_accesses.append(audit.seen(self.frame_count))
        if frames:
            # Even a core that draws everything counts as not drawn when
            # it was asked not to: a test that looks there is wrong in
            # every core, not only in the one that skips.
            self._drawn = draw

    # A custom id, not libretro's: the counters of
    # `bsnes-display-audit.patch`, in `cores/` beside this package.
    MEMORY_DISPLAY_AUDIT = 0x8000

    def watch_the_display(self):
        """From here on, every frame on which the PPU lost or misplaced a
        VRAM, CGRAM or OAM access because the screen was being drawn goes
        to `display_accesses`, one `DisplayAccess` per frame. What happened
        between loading the ROM and this call goes in as a single one, with
        `frame` None.

        It is what the console does and no golden sees until the screen
        breaks: see A Blurred Line's `tests/rpgmaker/test_display_accesses.py`,
        in the ports, and the test game's `test_terrace.py`. Only bsnes
        with the audit counts it —`just audit-core`— and only with its
        accurate PPU, `bsnes_ppu_fast` at `OFF`: the fast one does not
        count. Without the audit, this raises.
        """
        self._core()
        if self._audit is None:
            raise RuntimeError("this core has no display-access audit: "
                               "`just audit-core` builds the one that does")
        if self._audit.any():
            self.display_accesses.append(self._audit.seen(None))
        self._watching = True

    # Another: `bsnes-msu-log.patch`'s log of the MSU-1's accesses.
    MEMORY_MSU_LOG = 0x8001

    def msu_accesses(self):
        """The MSU-1's accesses since the last call —every write to
        `$2000-$2007`, every read of `$2000` and each run of reads of
        `$2001`, in order, as `MsuAccess`—,
        and the log starts over. Only bsnes with the audit carries the log
        —`just audit-core`—; without it, this raises, and so does a log that
        overflowed its 256 entries, which would hide the end."""
        self._core()
        log = self._msu_log
        if log is None:
            raise RuntimeError("this core has no MSU-1 log: `just "
                               "audit-core` builds the one that does")
        count = log.count
        if count > len(log.entries):
            raise RuntimeError("%d MSU-1 accesses, more than the log's %d: "
                               "ask more often" % (count, len(log.entries)))
        accesses = [MsuAccess.from_buffer_copy(log.entries[i])
                    for i in range(count)]
        log.count = 0
        return accesses

    def forget_msu_accesses(self):
        """Starts the MSU-1's log over, whatever it held."""
        self._core()
        if self._msu_log is None:
            raise RuntimeError("this core has no MSU-1 log: `just "
                               "audit-core` builds the one that does")
        self._msu_log.count = 0

    def sample_rate(self):
        """At how many samples per second the core delivers the audio.

        It is not a constant of the console but of each core and each load:
        bsnes gives 48000, and snes9x gives 32040 without MSU-1 and **44100
        with it**, because then it mixes at the tracks' rate. Whoever writes
        `audio` to a wav has to ask for it, or the sound drifts from the video.
        """
        info = AvInfo()
        self._core().retro_get_system_av_info(ctypes.byref(info))
        return info.sample_rate

    # The emulator's WRAM, which is the only way to look inside without a
    # debugger. libretro exposes it with `retro_get_memory_data(2)`, which is
    # RETRO_MEMORY_SYSTEM_RAM; the three cores implement it.
    #
    # It is not part of any test: it is for debugging, and it showed up while
    # building the text compositor, when the screen said "something is wrong"
    # and not where.
    #
    # **Upstream bsnes does not expose it**: `retro_get_memory_data` returns
    # null for every id —`bsnes/target-libretro/libretro.cpp:1039`— even
    # though the rest of the interface works. This used to say the three cores
    # implemented it and that is not true; the tick clock uncovered it, since
    # it reads it to know which tick the ROM is on. The core installed in this
    # container is a custom build with that fixed; see `/extras/bsnes-wram/`.
    # Without that fix the clock falls back to counting frames, which still
    # works.
    MEMORY_SYSTEM_RAM = 2
    # And the cartridge's SRAM, which is what a frontend saves to disk and what
    # the EverDrive keeps with a battery. `RETRO_MEMORY_SAVE_RAM` is 0. Upstream
    # bsnes returns this one as null too: `cores/bsnes-sram.patch` exposes it,
    # in the plain core and not in the audited one.
    MEMORY_SAVE_RAM = 0
    NO_SRAM = ("this core does not expose the cartridge's SRAM, or the cartridge "
               "has none: bsnes needs `cores/bsnes-sram.patch`, see `README.md` "
               "beside this package")
    # And the PPU's VRAM, `RETRO_MEMORY_VIDEO_RAM`: 64 KB. snes9x exposes it,
    # which is the suite's core; upstream bsnes returns it as null just like
    # the WRAM.
    MEMORY_VIDEO_RAM = 3

    def sram(self, address=0, length=None):
        """Bytes of the cartridge's SRAM.

        It is what lets "persisting to disk" be tested without a disk: the
        frontend dumps this very thing to a `.srm`, so what is here is what
        survives turning the console off.
        """
        lib = self._core()
        lib.retro_get_memory_data.restype = ctypes.c_void_p
        lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = lib.retro_get_memory_data(self.MEMORY_SAVE_RAM)
        total = lib.retro_get_memory_size(self.MEMORY_SAVE_RAM)
        if not base or not total:
            raise RuntimeError(self.NO_SRAM)
        if length is None:
            length = total - address
        return ctypes.string_at(base + address, length)

    def write_sram(self, address, data):
        """Writes bytes into the cartridge's SRAM: it is putting another
        `.srm` into the cartridge, like the one a previous build left. It
        exists to test that the ROM rejects a save file that is not in its
        format."""
        lib = self._core()
        lib.retro_get_memory_data.restype = ctypes.c_void_p
        lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = lib.retro_get_memory_data(self.MEMORY_SAVE_RAM)
        total = lib.retro_get_memory_size(self.MEMORY_SAVE_RAM)
        if not base or not total:
            raise RuntimeError(self.NO_SRAM)
        data = bytes(data)
        if address + len(data) > total:
            raise ValueError("writing %d bytes at %d goes past the SRAM (%d)"
                             % (len(data), address, total))
        ctypes.memmove(base + address, data, len(data))

    def reset(self):
        """The console's reset button: the SRAM survives and the WRAM does not.

        It is how a saved game is tested to really load: save, reset, and look
        at where the hero starts.
        """
        self._core().retro_reset()
        self._drawn = True
        self._first = True
        self.frame = None

    def ram(self, address=0, length=None):
        """Bytes of the WRAM from `address`, which is the one in bank $7E."""
        lib = self._core()
        lib.retro_get_memory_data.restype = ctypes.c_void_p
        lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = lib.retro_get_memory_data(self.MEMORY_SYSTEM_RAM)
        total = lib.retro_get_memory_size(self.MEMORY_SYSTEM_RAM)
        if not base or not total:
            raise RuntimeError("this core does not expose the WRAM")
        if length is None:
            length = total - address
        return ctypes.string_at(base + address, length)

    def vram(self, word=0, words=None):
        """Words of the VRAM, from the PPU's **word address**.

        It is asked for in words and not in bytes because that is how the 65816
        talks to the PPU: `VMADDL` is a word address, and the runtime's
        symbols —`VRAM_ABOVE_MAP`, `M_VRAM_MAP`— are written in those
        units. Asking for it in bytes would force everyone to remember the
        times two.

        It is the only thing that lets the tilemap be checked without looking
        at the screen: the map window is a torus and a PNG does not tell which
        cell ended up in which slot. `RETRO_MEMORY_VIDEO_RAM` is id 3.
        """
        lib = self._core()
        lib.retro_get_memory_data.restype = ctypes.c_void_p
        lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = lib.retro_get_memory_data(self.MEMORY_VIDEO_RAM)
        total = lib.retro_get_memory_size(self.MEMORY_VIDEO_RAM)
        if not base or not total:
            raise RuntimeError("this core does not expose the VRAM")
        if words is None:
            words = total // 2 - word
        raw = ctypes.string_at(base + word * 2, words * 2)
        return [raw[i] | (raw[i + 1] << 8) for i in range(0, len(raw), 2)]

    def write_ram(self, address, data):
        """Writes bytes into the WRAM, at the bank $7E address.

        The pointer `retro_get_memory_data` returns is the core's memory, not a
        copy, so writing to it is writing to the console.

        It exists for the state tests, which put the world in a situation the
        game reaches later —a switch turned on, for example— without having to
        build a different ROM for each one. **The pixel suite does not use it
        and must not use it**: there the comparison is against a reference that
        models the real path, and skipping that path would be comparing two
        things that did not go through the same thing.
        """
        lib = self._core()
        lib.retro_get_memory_data.restype = ctypes.c_void_p
        lib.retro_get_memory_size.restype = ctypes.c_size_t
        base = lib.retro_get_memory_data(self.MEMORY_SYSTEM_RAM)
        total = lib.retro_get_memory_size(self.MEMORY_SYSTEM_RAM)
        if not base or not total:
            raise RuntimeError("this core does not expose the WRAM")
        data = bytes(data)
        if address + len(data) > total:
            raise ValueError("writing %d bytes at %d goes past the WRAM (%d)"
                             % (len(data), address, total))
        ctypes.memmove(base + address, data, len(data))

    def image(self):
        """The last frame as PIL, at 8 bits per channel and cropped to
        HEIGHT."""
        data, w, h, pitch = self.frame
        if self.pixel_format == 1:                      # XRGB8888
            img = Image.frombuffer("RGBX", (pitch // 4, h), data,
                                   "raw", "BGRX", 0, 1)
            img = img.convert("RGB")
        else:
            mode = "BGR;16" if self.pixel_format == 2 else "BGR;15"
            img = Image.frombuffer("RGB", (pitch // 2, h), data, "raw", mode,
                                   0, 1)
        top = max(0, (h - HEIGHT) // 2)
        return img.crop((0, top, w, top + min(h, HEIGHT)))
