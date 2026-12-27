# The layout

Everything that runs outside the console: what reads the RPG Maker game, what
converts it, what builds the ROM, and what runs it in the tests. Nothing
loose: each thing lives in the folder of its responsibility.

## No Python but the tests

The converter is Rust since 2026-10-02 —`rm2k-snes/convert/`, below—, and
so is everything it runs. The only Python left is `tests/`, which looks at
this tree: see `tests/README.md`; the test game's tests, below; and the
games' test harness, `rm2k-snes/harness/`, below too.

**`rm2k-n64/` is the exception, and not for good**: what packs a game for
the Nintendo 64 is Python, as it was written, until it moves into `advocate`.

What the game's tests read of their game —a reader of the dump, the models
they predict the console with, the clients of the stages they ask— went to
their harness the same day: it is theirs. And on 2026-10-02 the game itself,
A Blurred Line, went to its own repo, with its tests and their harness, and
the libretro driver they run the ROM with, `emulator/`, went with them; it
came back on 2026-11-22 with the rest of that harness that is no game's,
`rm2k-snes/harness/`. What
they know about their project —its paths, the suite's, its settings,
its cartridges— they read in the `build/advocate.json` every `advocate
build` leaves, written with the same library every tool reads the project
file with: until that day they read it through a second reader in Python,
`common/`, and from then until 2026-11-25 they asked a binary,
`rm2k-snes-project`. What stayed here names the
game only in comments —limits measured against it, the case that explained
a rule—: a test uses invented names and a fixture invented content, and
`tests/test_no_game_names.py` fails if anything else does.

And the Rust projects, which are not layers of the port but separate tools,
in English and without a single mention of this game (see AGENTS.md). They
have layers of their own, one folder each:

    snes/        the console's formats, knowing nothing of RPG Maker
      adeleine/  Adeleine, a library: which colors a picture loses and how
                 the ones left are grouped into palettes
      fxpak/     talks usb2snes to an FX Pak over its USB serial port:
                 its memory, its SD card, booting a ROM
      gunter/    Gunter, a library: BRR codec and SoundFont reader
      goombario/ Goombario: static checks for 65816 code built with ca65
                 and ld65, for what assembles fine and is wrong
      voodoo/    Voodoo, a library: from an image to tiles, palettes and
                 tilemap
      lz2/       a library: Nintendo's LC_LZ2, with an optimal parser
      spc-dsp/   a library: the S-DSP, the console's sound chip, on its
                 own —ARAM in, register writes, samples out—, blargg's
                 `SPC_DSP` from snes_spc 0.9.0, vendored in C++ under the
                 LGPL, behind a small Rust wrapper; its README says where
                 the sources come from and what was checked of them

    rm2k/        RPG Maker 2000's, knowing nothing of the console
      ditto/     a library: reads and writes its formats, and the one
                 place in Rust that reads a dump, with the schema's types
      rules/     `rm2k-rules`, the library of what the format means:
                 passability, which layer covers which, the page a new
                 game starts on and what it draws, the experience curve,
                 what a map inherits from the tree, which switches anything
                 can turn on
      rm2k-render/  a library: a map's tile layers, its CharSets, what its
                 battles are drawn with —animation cells, backdrops,
                 enemies—, and the faces, windows and pictures of the
                 screens, as pictures, the way RM2k draws them
      xyz/       `rm2k-xyz`, a library: RPG Maker's own image format,
                 `.xyz`, into the PNG with its palette and its indices.
                 `advocate import` is the only one that uses it, through
                 `rm2k-project`

    rm2k-snes/   what joins the two: an RPG Maker game made into a cartridge
      project/   `rm2k-project`, the library: which game, its settings, the
                 machine's flags and the disk cache's key; and all that
                 as JSON, which `advocate build` leaves for whoever is not
                 a tool
      bytecode/  `rm2k-snes-bytecode`, the library that declares the two
                 bytecodes a cartridge reads —the events one and the music
                 stream—, once: the Rust side takes its constants with a
                 `use`, and `advocate build` writes the 65816 side's
                 equates at every build
      cartridge/ `rm2k-snes-cartridge`, a library: which cartridges there
                 are and building them, the bank packing and ca65 + ld65,
                 and the space left
      patches/   `rm2k-snes-patches`, a library: what the converter decided
                 to lose —a map's colors, an animation's size, a battler's
                 palette—, written as TOML next to each ROM, copied to the
                 project and checked against every cartridge by `advocate
                 build`; the converter hands it the decisions in a request
      rm2k-snes-audio/  a game's music for the SPC700: the shared sample
                 bank, a stream per song, an audio package per map, and
                 the `.msu` with the data the MSU-1 serves; the converter
                 calls it as a stage, `cartridge`, and it uses `gunter` as
                 a library, and `spc-dsp` to measure each song's volume
                 ceiling while it compiles it. The MSU-1 tracks, which
                 `advocate build` asks it for, are not a stage
      battle/    `rm2k-snes-battle`: the battle's tables —experience and
                 level per actor, each map's random encounters—, and its
                 model and text screen; the converter calls it as a stage,
                 and its README says what shape a stage has
      events/    `rm2k-snes-events`: the event compiler —a game's event
                 pages to the bytecode the ROM runs—; the converter calls
                 it twice
      wally/     Wally, `wally`: a whole map —its layers, the events baked
                 into them, its objects, its blocks—; the converter calls it
                 once per map. Its two halves are modules that do not know
                 each other: `background`, the two background layers in the
                 lower half of colour memory and the 16x16 blocks, and
                 `sprites`, the characters as objects —the palette split,
                 the VRAM bank and the pose bank— and the extras at the end
                 of the bank
      text/      `rm2k-snes-text`, a library: easyrpg-player's fonts, a line
                 of text drawn over the System, and a message box reflowed
                 for a narrower window
      screens/   `rm2k-snes-screens`: the screens —the message window and
                 its font, the title's menu, the save slots and the pause
                 menu, the text screens with their windows, End Game—, the
                 geometry they are drawn with, and every message box
                 reflowed; the converter calls it once per cartridge
      images/    `rm2k-snes-images`: the pictures —the title and the Game
                 Over, the picture of a `ShowPicture`, the battle's
                 backdrops, battlers and animations—, scaled with the
                 `image` crate, toned and brought down to their palettes
                 with Adeleine; the converter calls it, and it has no
                 binary
      mapdata/   `rm2k-snes-mapdata`: the emission —the cartridge's data
                 `.inc`, written from what every other stage answered—,
                 the LZ2 streams of what the console decompresses, and the
                 VRAM layouts, which it publishes for the maps and the
                 screens; the converter calls it, and reads the layouts
                 from it too
      movies/    `rm2k-snes-movies`, a library: a game's movies for the
                 console —each decoded with `ffmpeg` at the console's
                 rate, its pictures brought down to a palette each with
                 Adeleine, laid out as the stream the ROM plays from the
                 MSU-1's data port—, and the arithmetic of what size and
                 rate fit; only a project with `[movie]` gets there, and
                 only it needs `ffmpeg`
      convert/   `rm2k-snes-convert`, the converter: it asks each stage
                 above, in order, what the cartridge needs and hands each
                 what the others answered; what it decides itself is what
                 joins them —which maps and test pages, who can lead the
                 party, which items, pictures, backdrops and battlers go
                 in, the checks of the compiled pages—. A library
      advocate/  `advocate`, the one command that builds a game: its
                 cartridges, their MSU-1 tracks and `build/advocate.json`,
                 what a game's tests and recipes read, calling the
                 converter and the cartridges as libraries; and `import`,
                 an RPG Maker game into its dump, and `export`, back

**A few of them are commands, and the rest are libraries under them.**
The commands a person runs, from a game's recipes or by hand: `advocate`,
which builds a game and imports one, `goombario` and `fxpak`. **The pipeline runs no command of ours**: `advocate build`
calls the converter, the assembling and the MSU-1 tracks as libraries.
Until 2026-11-25 it was `rm2k-snes-cartridges`, which ran
`rm2k-snes-convert` and `rm2k-snes-audio msu` as processes and had
`assemble` and `space` subcommands, and a game's tests asked it and
`rm2k-snes-project` what they read in `build/advocate.json` now; and the
versioned patches were `rm2k-snes-patches`. **The stages are libraries the
converter is compiled with** —`wally`, `rm2k-snes-events`,
`rm2k-snes-screens`, `rm2k-snes-images`, `rm2k-snes-battle`,
`rm2k-snes-mapdata`, `rm2k-snes-patches` and `rm2k-snes-audio`—, each
called through its `stage` module —their binaries went on 2026-11-27,
when no test or recipe asked them any more: `rm2k-snes-images`,
`rm2k-snes-screens`, `rm2k-snes-mapdata`, `rm2k-snes-battle`, `wally`,
`rm2k-snes-events` and the converter's; and `rm2k-snes-audio`'s on
2026-11-28, with its last subcommand, `volume-ceilings`, when each song's
ceiling came to be measured while the music compiles—; and the converter
is a library `advocate` is compiled with. So a change to a stage reaches a
ROM only through `advocate`: install `advocate` with it. Until 2026-11-24
the converter ran each one as a process, and the conversion cache keyed
every answer by the binary that gave it; then, until 2026-12-18, by the one
running the conversion, `advocate`, so any change to any stage, or to the
builder, expired every stage's answers. Now each answer is keyed by the
sources of its stage's crate and of every one it is compiled with, which
`convert/build.rs` hashes (`key` in `convert/src/stage.rs`). Everything else is a library, compiled into the commands that use it: Adeleine, Voodoo,
LZ2, Gunter, `spc-dsp`, `rm2k-rules`, `rm2k-render`, `rm2k-xyz`, `rm2k-project`,
`rm2k-snes-bytecode`, `rm2k-snes-text`, and Ditto. Until 2026-11-23
Adeleine, Voodoo, LZ2, Gunter and `rm2k-render` were commands too, from when
the converter was Python and could only reach Rust through a process; and
`assemble`, `space`, `msu` and `volume-ceilings` were commands of their own,
`rm2k-snes-assemble`, `rm2k-snes-space`, `rm2k-snes-msu` and
`rm2k-snes-volume-ceilings`. And `rm2k-sketch`, in `rm2k/`, made the
test game's maps out of a grid of characters until 2026-11-27, when they
became the `.tiles` it wrote: its legend never chose an autotile's
variant, which is what is hard in writing a map. And Ditto had a
binary, `ditto`, until that same day: what a game's `just dump` asked it
is `advocate import`, and what the test game's `just game` asked it,
`advocate export` and `import`.

`rm2k-snes/` may depend on the other two; `snes/` and `rm2k/` on nothing
outside themselves —not on each other, and not on `rm2k-snes/`—. So either
can go on its own, to a game that is not for the console or a console game
that is not from RPG Maker. `tests/test_layers.py` enforces it, from `cargo
metadata`; and since a crate can also know the layer above without
depending on it, by reading its files, it also fails if anything in
`snes/` or `rm2k/` names `advocate.toml`, the project file.

They are one Cargo workspace, `Cargo.toml` here: one `Cargo.lock` and one
`target/`, so what they share is compiled once and at one version. The
build profiles are the workspace's too, because Cargo ignores a member's.
They are still
separate projects, installed and tested one by one:

    just install advocate one, with `cargo install --locked
                                          --path`, from the workspace's lock

    rm2k-n64/    the same, for the Nintendo 64: an engine of its own, in C on
                 libdragon, that plays a game by RPG Maker 2000's rules. It
                 shares `rm2k/` and the games' projects with `rm2k-snes/`,
                 and no runtime. Its README says what it needs
      src/       the engine
      tools/     what packs a game's data and builds the ROM
      tiles/     `rm2k-n64-tiles`, a program: the drawings of a ChipSet a
                 game's maps ask for, for the packer
      tests/     what tries a whole game on an emulated console. CI does
                 not run them: they need a game, libdragon and the emulator
      patches/   what libdragon and the emulator need
    just crate-test lz2   one project's tests
    just rust-test        all of them, `cargo test --workspace`

Installing a library installs nothing: it goes into the commands that are
compiled with it, so a change to one is installed by reinstalling those.
The commands are used from the PATH: nothing here builds them or looks for
them in `target/`.

## The test game

    test-game/   a game of our own, written as text, with free assets: where
                 the engine's ROM tests are going to live instead of in A
                 Blurred Line. Its `README.md` says what is in it, how it is
                 built and how it is tested

It is a project like a port's —its `advocate.toml`, its `justfile`—, and
it builds with the installed tools, like any game. Its tests run the
cartridge in an emulator, so they are not in `tests/` and `just test` does
not run them: `just test-game` does.

## The games' test harness

    rm2k-snes/harness/
                 the generic part of a game's test harness, in Python: the
                 libretro driver, the cartridge as the builder answers for
                 it, the tick clock, the goldens at 15 bits and RPG Maker
                 2000's rules the tests compute with, as the package
                 `rm2k_snes_harness`; and `cores/`, the bsnes patches and
                 Mesen2's shim. Its `README.md` says what each piece is

The test game's tests use it as it is, and a port's harness puts its own on
top. It is not a Rust project, so it is not in the workspace; it lives in
`rm2k-snes/` because it knows both sides —RPG Maker's rules and the
runtime's symbols—. `just install` links it beside the tools' `bin/`,
as `lib/advocate/harness`, and puts it on Python's import path, so a
game's tests `import` it from the checkout the tools were installed from,
like the runtime; a release's archive carries it at the same place. Until
2026-11-25 the tests asked `rm2k-snes-project --harness` where it was.
Until 2026-11-22 it was A Blurred Line's, in the ports, and the test game
had a copy of the driver and a small harness of its own.

## The ones that run

`just install` installs the Rust binaries, and a game's `justfile` calls
them by name and does not know where they are. Until 2026-10-02 there were
Python scripts too, installed as symlinks next to them: the last ones were
`abl-entregar`, which went to A Blurred Line's repo with the game, and
`rm2k-snes-python-path`, which told a game's tests where to import
`common/` and `emulator/` from, and went with them.

The binary of `rm2k-snes/` is `advocate`, from `rm2k-snes/advocate/`,
which builds a game and finds the runtime through the checkout it was
installed from; the other two are `goombario` and `fxpak`, in `snes/`.
Until 2026-11-25 there were also `rm2k-snes-cartridges`,
`rm2k-snes-patches` and `rm2k-snes-project`, until 2026-11-27
`rm2k-snes-images`, `rm2k-snes-convert`, `rm2k-snes-mapdata`,
`rm2k-snes-screens`, `rm2k-snes-battle`, `rm2k-snes-events` and `wally`,
and until 2026-11-28 `rm2k-snes-audio`:
`just install` does not remove a binary that stopped existing, and the
`justfile` says what does.

The reason for the names is in `justfile`. **Where everything is** is
answered by `rm2k-project`, the library in `rm2k-snes/project/`: what
belongs to the suite —the root, the runtime— from the checkout it was built
from; what belongs to the game, from its project file: see "How they find
the game".

A worktree that modifies the tools uses its own with `just -f
justfile install-local <destination>`, which builds a `bin/` of its
own wherever whoever will use it says: the game's `justfile` looks for its
own in a directory of its own, and this one, in `.local-tools/`.
Each puts it first on the PATH of its recipes: see the recipe, and
"Sub-agents" in AGENTS.md.

## What the game decides: the project file

**What belongs to a game is not written in the tools**: which maps and which
cases each cartridge carries, what the ROM is called, the title in its
header and the signatures of its save files, which sound effects go whole,
which songs go separately, which CharSet weighs most when splitting
palettes. The game declares it at its root, in `advocate.toml`, and it is
read by one reader, `rm2k-project`: `project.int(&["maps", "below"])`.
Whoever is not a tool reads it in the `build/advocate.json` a build
leaves, instead of reading the file.

* **A missing key is an error**, with its name, and not a default value: a
  default in a tool would be ABL's value, and another game would be built
  with it without a warning. The library's tests enforce it, and on
  ABL's side `test_perillas_repetidas.py`, which fails if a `.py` here
  —since 2026-10-02 only `tests/`— writes a value from the file again.
  **Except what is "none" when it is missing**: a list or a table whose
  absence means nothing to do —the maps a cartridge leaves out, the CharSets
  drawn opaque, the sound effects that go whole— and a knob at rest. Until
  2026-12-20 every project wrote each of those, mostly empty.
* **What the runtime needs** —the title, the SRAM signature— reaches it as a
  `.define` in the `mapdata.inc` the converter emits: the runtime does not
  read TOML.
* **The keys are in English**, because they are the tools' interface; the
  comments, in the game's language.
* **What does not go there**: where the game is on the machine —that belongs
  to the environment, and arrives by flags: see below— and the engine limits
  that were measured on ABL, which stay in the code with a comment that says
  so.

## How they find the game

**The tools do not know where any game lives: they find it**, the way cargo
finds its `Cargo.toml`. They look for `advocate.toml` from the current
directory upwards, or receive it through `--project <directory>`; if they do
not find it, they stop and say where they searched from.

**How the game is laid out inside is fixed**, beside the file, the way
Cargo's `target/` is: the dump in `data/` —the game's data and images,
with what the port edited in them—, what the converter decided in
`patches/`, the suite's cases, in a project that has any, in `cases/`, and
what gets built in `build/`. So whoever reads what a build left finds it
without reading the file. Until 2026-11-25 `[paths] build` said where the
build went, and until 2026-12-20 `[paths]` the rest, which every project
wrote the same. What goes inside —`auto/` in the decided part, one
directory per cartridge and `advocate.json` in the built part— is the shape
the tools give it. Until 2026-12-12 the decided part also held `manual/`,
what a person changed in the game; it is edited in the dump now. What only the game's tests read —their
goldens, what they leave to look at— does not go there: they know it by
their location.

**What belongs to the machine arrives by flags**: `--game-dir`, `--rtp-dir`,
`--soundfont`, `--cache`, `--test-cartridges` and `--shared`, where a game
delivers its builds. Each executable adds the ones it uses with
`environment::arguments` and reads them back with `Environment`, both in
`rm2k-project`. **None has a default value**, except the cache and the test
cartridges, which have their place in the project's `build/`: a machine's
value belongs to the caller. A Blurred Line's `justfile`, in its repo,
translates its variables into flags. That nothing here reads one of its
`ABL_*` variables is part of what `tests/test_no_game_names.py` checks.

**Which build a ROM is comes in two halves** —see `build_id` in
rm2k-snes-mapdata—: the game's, its commit, in `advocate build
--game-commit`, which the game's `justfile` fills from its own `git`; and
the tools', which `advocate` takes from the checkout its runtime comes
from, the one `git` it runs. Without the flag the game's half is
`unknown`. A project whose ROMs must not change on every commit —the test
game, whose goldens would— fixes both with `[rom] fixed_build_id`. It may be
missing, and then nothing is fixed. So may `[rom] msu`, which is `"optional"`
unless it says `"required"`, for a game whose ROM does not hold it; and `[rom]
poses_in_msu`, which is off unless it says `true`, and then the characters'
poses travel in that `.msu` and are read into WRAM with each map: only with the
MSU-1 required, or the build stops. What each does, in the book's
`internals/the-msu-file.md`.

## `justfile`

The tools' recipes —running their tests, installing— live in `justfile`,
at the root, and A Blurred Line's in its own repo. They are run with
`just <recipe>` and run standing in the root. Until 2026-10-02 a root
`justfile` imported ABL's and this one lived in `tools/`; until 2026-10-10
the tools themselves did, and it was `just -f tools/justfile <recipe>`.

## The bsnes patch

The patch for bsnes-libretro that exposes the WRAM, and how to build it,
are in `rm2k-snes/harness/cores/` and its `README.md`. They went with the
libretro driver to A Blurred Line's repo on 2026-10-02, a copy came back
for the test game's CI on 2026-10-18, and on 2026-11-22 they came back
whole, with the harness, and the copy went.

## CI

    .github/workflows/ci.yml
                 what GitHub Actions runs on every push to `main`: rustfmt
                 and clippy, the Rust workspace and its tests, `just test`, and the test game
                 with the tools installed from the commit, in both cores,
                 Goombario over its cartridge among its tests
    requirements.txt
                 what the Python tests import that is not the standard
                 library, pinned: the workflow installs it

cc65 and the two libretro cores are built by the workflow from pinned
commits, cached, and not installed from Ubuntu's packages: why, at the top
of the workflow.
