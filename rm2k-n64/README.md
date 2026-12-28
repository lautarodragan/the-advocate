# RPG Maker 2000 games on the Nintendo 64

A second console, with an engine of its own: a program in C, on
[libdragon](https://github.com/DragonMinded/libdragon), that reads a game's
maps, events and database and plays them by RPG Maker 2000's rules, as
EasyRPG has them. It takes the same project as the SNES cartridge —the folder
of an `advocate.toml`, with its `data/`— and shares nothing with
`rm2k-snes/`'s runtime: the limits that one is made around, the palettes, the
sprites per line, the banks, are not this console's.

    src/       the engine
    tools/     what packs a game's data and builds the ROM
    tiles/     `rm2k-n64-tiles`, the drawings of a ChipSet a game asks for
    tests/     what tries a whole game on an emulated console
    patches/   what libdragon and the emulator need

**It began as one game's**, A Blurred Line, on 2026-12-26. Ib came the day
after, and is played on it from its beginning to each of its endings; and
Vampires Dawn, whose chapters are played each from its own beginning; and
then Desert Nightmare, Sunset over Imdahl, LISA: The First, El Dorado, The
Longing Ribbon, Unterwegs in Düsterburg, The Way, The Frozen World, The Book
of Three and Dooms 2. The commands it does not know it says once, in
the log of a ROM built with `-DLOG`, and goes on. A game with more variables,
items or people than there is room for is refused by `pack.py`, which says
where the room is made.

## What it needs

* **libdragon**, `trunk` at `e356bf3f5`, with `patches/libdragon.patch`, and
  its toolchain, installed where `N64_INST` says. The patch wakes the RSP
  again if it went to sleep as it was being called: without it the console
  may wait for it forever. `-DSTRESS` builds a ROM that provokes it.
  And its mixer draws a line from each sample to the next instead of holding
  it: held, every instrument and every recording crackled.
  A sum of channels past the top stays at the top, where it went round to the
  bottom, and `mixer_ch_at_once` starts a channel at its volume.
* **For the tests**, the test runner of
  [ares-64](https://github.com/HailToDodongo/ares-64) at `b4ead632f`, with
  `patches/ares64.patch`, where `N64_TEST_RUNNER` says. The patch adds a
  console with 4 MB, `N64_4MB=1`; reading and writing its memory, `peek` and
  `poke`; reading a line from stdin; and `N64_WATCH`, `N64_BREAK` and
  `N64_LOST`, to find who writes somewhere, who calls something, and what is
  read from memory while the CPU still has it in its cache.
* Python with `numpy` and `Pillow`, `ffmpeg`, and Rust for `tiles/`.

The packer is Python because it was written in a day; its place is
`advocate`, in Rust, as the SNES converter's.

## How a ROM is made

    export N64_INST=… GAME_DIR=… RTP_DIR=… SOUNDFONT=…
    tools/pack.sh  <project>            # its data, in <project>/build/n64/fs
    tools/build.sh <project>            # build/n64/bld-final/<name>.z64
    tests/save.sh  <project>            # it saves, quits and loads

`GAME_DIR` and `RTP_DIR` are folders or `.zip`; `N64_OUT` puts what is made
somewhere else than `build/n64`. From the project it reads `[rom] name` and
`title`, `[text] exfont` and `[maps] debug_start`, which gives the title a
"[Debug]" that starts there. What is otherwise only on this console is in an
`n64.toml` beside it, which may say `play_from`, a quiet place the tests are
sent from, `walker`, the actor who walks when one goes
to a map with nobody in the party, `data = "original"`, for a game whose edits
in `data/` are only there because of the SNES —it is then imported again from
`GAME_DIR`, with `advocate`, and `data/` is not read—, `original`, the same for
a list of files of `data/` alone, `newer`, for a game of
RPG Maker 2000 from its version 1.50, which draws its battle animations over the
pictures —one of 2003 is taken for newer—, and `[words]`, what a text says in another
way here: the name of a button.

**A game of RPG Maker 2003** has its own menu, the comparisons of its pages, its
second timer and its boats, and if its fights are of gauges, they are fought
so: `src/gauge.h`. Those of its other two kinds, "traditional" and
"alternative", are fought as RPG Maker 2000's, and `pack.sh` says so. Neither
the rows of a fight, its ambushes, the weapons in hand and thrown, the
trail of a jump, the airship nor the teleport skill are there.

**A saved game** is what RM2k's is: the scene halfway, whoever runs beside it,
the pictures, and where everybody stands. It goes in parts, each with its
number and its length: `src/box.h`. A new thing the engine keeps in memory goes
at the end of its part, or in one of its own, in `src/save.c`, or it is lost on
loading; a game saved before it loads with it as a new game has it. What points
at the game's data is dropped when the data is not the one it was saved with;
the rest loads. Three go in 32 KB because most of one is zeros.

**The cartridge has 64 MB.** The pictures go in it compressed, without losing
anything, and of the SoundFont the instruments the songs play. The recorded
songs, and a movie's sound, take what is left: in ADPCM, as many samples a
second as fit, up to the 32,000 that are heard. If they do not fit at 22,050
the movies are left out, and then the longest songs; `pack.sh` says so.

**The ROM for playing** is built with `-DRELEASE`: START opens Settings on the
title, on the map and over a message, and there is no debug menu, no numbers on
Z and no walking through walls. Without it START is the debug menu, which has
Settings too. In both the game's own menu has Settings, L and R change the
game's speed and C down is A's auto-fire.

`build.sh <project> <name> "<defines>"` builds others beside it: `-DLOG`,
with a log; `-DCHECK`, with libdragon's validator; `-DHOG=<bytes>`, with less
memory; `-DMAP -DMAP_X -DMAP_Y`, starting on a map, and `-DSCENE=<switches>`;
`-DDUEL=<troop>`, on a fight; `-DHEAPS`, looking the C library's memory over
at each step, which `tools/heap.py` and `tools/frees.py` read; `-DPLAY`, to be
played by a program that writes in its memory. `-DSOUND_RAM`, with the
instruments and each map's noises in the memory of a console with 8 MB, and
`-DSOUND_AHEAD=<25ths of a second>`, with more sound ready than the four of
always, and so with its noises later: for a noise heard on a console.

## The tests

    tests/tour.sh   <project>           # every map, with 4 MB
    tests/fights.sh <project>           # every fight, with 4 MB
    tests/rules.sh  <project> <troop>   # every skill, thing and weapon
    tests/sound.sh  <project> [song]    # a recorded song, against its file
    tests/pops.sh   <project>           # songs cut off for others, without a pop
    tests/release.sh <project>          # bld-release: START is Settings, and no debug

They need a game and the emulator, so CI does not run them. An emulator says
the console hangs where it would, and that is why these are run; what it
looks and sounds like on a television is for a real one.
