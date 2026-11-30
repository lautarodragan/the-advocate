# The test game

A game of our own, written as text and with free assets, for the engine's
ROM tests to live in. Until it exists they live in A Blurred Line, whose
suite tests what RPG Maker 2000 does using that game as a stage; this is
where they come back to, one by one. Why, and the plan, are in the book:
the research "The test game" and the page on the test game under "Project
progress".

Today it is a skeleton: the meadow —the Exterior ChipSet, the hero, an
elder with People1's CharSet, and a signpost and a board that lead to
everything else, see "Playing it"—, a test that boots the cartridge, walks up
to the elder and reads what he says, the first engine test brought back
from A Blurred Line —switches past 1023— and the first born here: a chain
of nested calls that returns. And two more maps with the same ChipSet,
the garden and the showcase, where the console loses colours: a little,
and too much. They are the book's examples of the lossy optimizations,
next to RM2k's drawing of the same. And a fourth, the clearing, with no
events at all, and two big ones: the plain, 200x200, and the vast, too big
for the console's WRAM, whose grid stays in the cartridge. And the ring, which loops on both
axes, with two walkers that go round it. And the terrace, a slab of grass
in a night sky that scrolls on its own, where three walkers go round
under a transparent box in the middle of the screen, and then in the
rain, which an event starts when talked to. And the grove, a pond under
a canopy of crowns, where six boxes without their window go over the
crowns and the water under a sepia tint: the heaviest vblank a message
window has given us. And the lookout, whose
night sky a parallel page swaps for a dawn, and whose dispatcher sends the
hero on when its switch is on. And the doors, two rooms of one map crossed
by teleports to itself, with a door that opens, a hatch to stand on and
an awning that, opened, goes above the hero;
and the patchwork, 60x60 of stripes no two neighbouring rows draw alike,
for the camera. And the erasure, a bare field where a statue and a
pacer erase themselves, and a loop leads back to the same map. And the
anvil, where a battle animation falls on a crate and a slab drawn with a
ChipSet tile, and flashes them. And the frost, a field with a hedge down
the middle whose events swap its ChipSet for a winter's and for one that
lets the hero through the hedge, and back. And the forest, 30x22: 2x2
trees whose crowns the hero walks behind and whose trunks block, a pond with deep water in the middle and a dirt path, on
its own ChipSet entry, the Exterior with those trunks and the water not
walkable. And the bridge, on the forest's ChipSet, 72x20 and written by a
script: two ponds with a bridge of planks across, whose rotten ones drop
the hero into the water and onto the shore, and a road home on its east
edge, 146 events where the console's RAM holds 120. And the mill, the
anvil's bare field with a switch panel drawn into the background, whose
two pages start and stop the millstone, a parallel common event that
counts its turns, and a miller who says how many. And the bandstand, with a theme of its own —Vivaldi, the
Mutopia Project's—, a fiddler and a singer who play another, and three
rooms, a lawn, a shed and a hall, each a way a map's music goes. And the yard, 100x100 of grass with a lattice of flowers, where
the routes walk: a walker, a ghost with no graphic, a keeper in a pen of
bushes for the diagonals, a row of bushes and a short hedge, a mat that
says so when stepped on, a chest and some petals, a talker, a cart drawn
facing one way, and a hopper on a bush. And the gallery, the same grass
with no character but the hero, so that its sprite palettes are for the
pictures its director shows. And the workshop, 40x30 of the meadow's grass, where the
tester's event and command cases happen: a Mover and his Twin, a Still who says two
boxes, a chest that shows by a variable and opens with the Key, and a
Director with no graphic whose autostart pages, chosen by variable 2210, are
what a case asks the map to do once it is there. The showcase's ChipSet gives its first four tiles a
terrain each. And the crossing, four cells
with two events standing on each, where every one whose trigger matches
fires. And a common event that shows a box with escapes the console
cannot show, which it drops and the build lists, one that changes the
map's ChipSet, which it drops too, and one with letters outside ASCII,
which it draws or shows plain. And a case that puts six small pictures
up on the meadow at once and slides two of them, one that fades a
curtain over the whole screen out without waiting for it, one that puts
a drape over the curtain and takes it down to show the curtain again, and
one that types boxes in the System's colours and at three speeds. The database has three
actors —the Hero, Alda and Bram, who is in no party— and one item, the
Sword, for the cases that read an actor's stats; and Zoë Peña, the Poción
Ácida and the Avispón, an actor, an item and the one enemy of the first
troop, whose names carry letters outside ASCII for the text screens.
And Ivo and Una, a Poison, the Phoenix and the Thorn, whose one skill
stings the whole party, for the case where a poisoned actor falls in
battle and is raised. And Fen, who wears the Sword and knows Spark and
not Ember, and the Key, for the branches on what is carried, worn and
known.
And the arena, where battles are fought: its team —Kael, Mira and
Tobb— is the party on arriving, a drummer changes how often beasts come,
and below its fence the field, an area of the tree whose Wasps come every
eight steps or so; and the strip, a field where they come on every step.
The arena's fighters, each a battle when talked to: the Sentry, the
Runner, the Brawler and his Champion, the Swarm, the Quartermaster and the
Squire, who brings Pell; the Nurse, the Medic, the Alchemist, the
Herbalist and the Mechanic, who hand out items; the Scholar, who teaches
Kael every skill; the Reaper and the Mourner, who fell the team before
their battle, and the Hexer, who fells it and sends it to the field; the
Smith, who arms the team with weapons of an attribute against the Golem;
the Warden, who leaves Kael alone with Heat Barrier against the Drake's
Flame Field; the Tinker, with special items; the Mason, whose Bulwark no
attack gets through; the Herald, who teaches a switch skill for the map
and one for battle; the Armorer, with a weapon past the 255th item; and
the Lamplighter, whose Wisp has 1 HP; the Bard, who plays a song before
his battle, the Piper, who gives the battle another, and the Drainer, who
leaves Kael short with no battle at all; the Oracle, whose Aura troop
has pages by switch and by variable; the Beekeeper, whose Queen calls her
hidden guards by her HP; the Skipper, whose Skiff casts off on turn 1; and
the Sculptor, whose Statues taunt every three turns. And the annex, the
arena's second row, whose fighters' Trial has the pages that change the
party: a summon, undone by a common event after the battle, Life for
Strength, the Sacrifice and a radio; and the Carver, the Captain and the
Tamer, whose pages flash, tint, end the battle and put conditions on the
enemies; the Assessor, the Mentor, the Looter and the Hoarder, whose
victories level up, teach and drop; and the Undertaker, the Sage, the
Healer and the Elder, who move the team's experience with RM2k's own
commands; and the Pyro, whose Huddle is three Wasps that cover each
other. The battle plays the database's
song, Vivaldi's RV 540, and the RTP's sound effects the database names.
Each test names the column its fighter stands in.
And the thicket, whose terrain hides a character's feet in a bush, on a
map whose folk take sprite palettes past the third.
And the reading room, whose notice board, low sign, clerk and grove sign
put the message window in every place, with and without its background,
with its arrow, a choice's bar, a face beside it and the layer above under
it; the dressing room, whose wardrobe changes the System for dusk's and
saves with it; and the library, whose long book runs the cartridge's text
past a bank.
And a title, a dusk too busy for the console's 8-bit title, so its 4bpp
path is the game's own; and the camp, where a save point keeps the game
and Wren and Bartholomew, actors with faces, join the party; a barrel of
stores, a pedlar and a junk dealer whose items go past the cartridge's
255th.

    src/                the game, as text: what to edit
      ditto.json, maps.json, db/, maps/MapNNNN.json
                        a Ditto exact dump, written by hand: liblcf's
                        names, enums by name, and every field that holds its
                        default left out. `rm2k/ditto/README.md` says the
                        format
      maps/MapNNNN.tiles each map's two tile layers, in Ditto's text: one
                        id per cell, aligned, under a comment that says
                        what the map is for
      RPG_RT.ini        the game's title, for RPG Maker and EasyRPG
    Battle/, ChipSet/, CharSet/, FaceSet/, System/, Sound/
                        the pictures and the sounds, from EasyRPG's RTP,
                        and two pictures drawn from them: `Winter.png`
                        and `Dusk.png`
    Music/              Vivaldi's MIDIs, the Mutopia Project's sequences
                        in the public domain, one of them with its
                        instruments changed
    Picture/, Panorama/, Backdrop/, Title/, GameOver/
                        the pictures that are ours, drawn by scripts
    AUTHORS.md          whose each picture is, its license and its link;
                        `tests/test_test_game_assets.py`, at the root,
                        fails if a picture has no line there
    LICENSE-CC-BY-4.0.txt
                        the license most of them are under
    advocate.toml       its cartridges, like a port's: `release`, with its
                        title, `test-vblank` with the vblank's probe,
                        `no-speed-keys` without L and R, `test-msu`
                        with everything in the `.msu` and `test-msu-rom`,
                        its twin, `no-ink` with the reading room alone,
                        whose boxes type no colour, and `lint` with every
                        flag the runtime assembles code on, for the root's
                        `just lint`
    menus/              the custom menus `advocate.toml`'s `[menus]` names:
                        the camp's journal
    hub.toml            the meadow's hub: the guide's maps and the
                        tester's menus, which `python3 tests/hub.py`
                        writes into `src/maps/Map0001.json`
    tester/             the cases the tester runs, one JSON each, in a
                        case's format: the commands of a page
    cases/              the test pages the harness still injects, like a
                        port's: `nothing`, the game as it boots, and the
                        probe cartridge's `terrace`
    justfile            making it, building it, testing it, delivering it
    tests/              its tests, in pytest, and their goldens
    build/              what is made: not versioned

## Playing it

Everything the tests reach is reached by playing, from the title's "New
Game" —or "Continue", to load— and then the meadow, where the game starts:

* **the guide**, the signpost to the left of the hero: a teleport to each
  map —the lookout twice, once with its dispatcher on—, landing where its
  tests land;
* **the tester**, the board right below the hero, who faces it on boot: the
  cases, grouped —boxes, variables, events, maps, hero and keys,
  letters, battle, commands— four options a menu, the last one "More" when there are more.
  A case runs there, with the hero on the start cell, as the harness ran
  it at boot: the board calls its page on the shelf, an event with no
  graphic in the top left corner's bush;
  `branch-switched` is `branch` with its switch on;
* **the Way Home**, an item both hand out, which brings the hero back to
  the meadow from anywhere: the pause menu, then the items;
* on the erasure, **the keeper** in the corner wakes the statue's other
  page or starts the pacer.

A case leaves behind what it changes —a picture, a tint, the party—, as a
page of a game does: a reset starts clean.

A new case is a file in `tester/` and its name in a group of `hub.toml`,
and then `python3 tests/hub.py`, standing in `test-game/`; a new map, its line in `hub.toml`'s guide.
`tests/test_hub.py` is red until the meadow says what those two say.

`just deliver "<what to look at>"`, with `SHARED`, leaves the build where
taro plays it; see the recipe.

## Making it, building it

    SOUNDFONT=<a .sf2> just test     # makes it, builds it and tests it
    just game                        # only makes it: build/game/, build/data/

From the repository's root, `just test-game` is the same `test`. The tools
come from the PATH, like for any game, and a worktree's `.local-tools/`
first.

`just game` makes the RM2k files out of `src/` into `build/game/` with
`advocate export` —with the pictures beside them: that folder opens in RPG
Maker 2000 or in EasyRPG Player— and imports them back into `build/data/`
with `advocate import`, which is what the converter reads, the same path as
a port's dump, and checks they come back byte for byte. The editor can be
used to draw: what it saves, `advocate import --game-dir build/game` turns
back into an exact dump in `build/exact/`, which is copied into
`src/` by hand —and a map's `.tiles` loses the comment that says what it
is for, which the editor does not keep—.

**The SoundFont** belongs to the machine and comes in `SOUNDFONT`, with no
default. Its samples go into the cartridge, so for the cartridge to be ours
to give away it has to be a free one: CI builds with FluidR3_GM, MIT. The
music tests ask that what they look at does not fit in the ARAM, and how
much each sample takes is the SoundFont's: with another one a case can
fit, and its test says so instead of passing —see
`tests/test_music_package.py`—.

**No RTP**: the cartridge is built with an empty `--rtp-dir`. Everything the
game uses is in this folder, so a missing picture is an error and not one
quietly found in somebody's RTP.

## Its tests

They boot the cartridge in a libretro core —snes9x, and bsnes, which starts
with garbage in WRAM— and compare what it draws against goldens, at 15 bits.
The harness is the tools' generic one, `rm2k-snes/harness/` at the
repository's root, and what is the test game's —where it is, the flags it
is built with, where its goldens are— is said once, in `tests/conftest.py`.
bsnes needs a patch to expose its WRAM, `rm2k-snes/harness/cores/bsnes-wram.patch`;
the CI workflow builds both cores, and its steps are how to build them by
hand.

They play it: each boots the game and reaches what it tests through the
hub, as a player does —`play.py`—, and only pokes the RAM where playing it
cannot be done or would take absurdly long, which it says on that line.

    hub.py, play.py     the hub written from `hub.toml`, and playing it:
                        the guide, the tester's menus, the Way Home
    test_hub.py         the meadow says what `hub.toml` says, every case
                        and every map is offered, and each map is reached
                        and left with the Way Home
    test_meadow.py      the meadow as it is reached, and the elder's message
    test_switches_past_1023.py
                        a switch past 1023 set, branched on and asked for
                        by a page —the meadow's invisible event at (1,1)—
    test_leader_name.py `\N[0]` before and after the party is reordered, a
                        renamed actor's `\N[n]` and the menu with its new
                        name, and the rename through a save and a reset
    test_nested_calls.py
                        a chain of six CallEvents —the invisible events at
                        column 18, and common event 1— that returns to each
                        caller and goes on, with a parallel page running
    test_lossy_colours.py
                        the garden and the showcase as they are reached:
                        what the console draws where it merges colours a
                        little and where it merges too much
    test_faces.py       `ChangeFaceGraphic`: a box with Actor1's face on
                        the left, one on the right and mirrored, one that
                        keeps it, one with another face, and one after it
                        is cleared
    test_empty_map.py   the clearing, a map with no events, reached by a
                        Teleport: it arrives and draws
    test_key_long_form.py
                        `KeyInputProc` with RM2k 1.50's ten parameters,
                        the four directions one by one: the action key,
                        cancel and down read into a variable
    test_actor_stats.py `ControlVars` from an actor: the Hero's level,
                        experience, attack and defense with the Sword and
                        his weapon and shield; Bram's level, who never
                        fights; and the experience saturating at the word
    test_big_maps.py    the plain, 200x200, whose grid goes one byte a
                        cell and past the first 32 KB: two walks across
                        where it changes bank; and the vast, 330x200,
                        which fits no way and is left out, so its Teleport
                        is the box
    test_terrace.py     a transparent box in the middle over the terrace's
                        scrolling panorama, with walkers under its lines:
                        on which vblank line each line goes up, on the
                        `test-vblank` cartridge's probe; that nothing
                        reaches the screen while it is drawn, on bsnes's
                        accurate PPU with the display-access audit
                        (`AUDIT_CORE`); and what it looks like
    test_grove.py       boxes without their window over the grove's layer
                        above and animated water, under a sepia tint: that
                        the window's writes end three lines before the
                        vblank's last, on the `test-vblank` cartridge's
                        probe; that with the vblank full a box goes up
                        under forced blank past the ceiling, and every
                        write lands on the audit core; and what it looks
                        like
    test_panorama_swap.py
                        the lookout's `ChangePBG` from its night sky to a
                        dawn while a page carried from another map waits:
                        the picture before and after, and that the carried
                        bytecode comes through the swap byte for byte
    test_message_window.py
                        `MessageOptions` on the reading room: the notice
                        board's six places, the low sign's box moving out
                        of the hero's way, and the choice and the number
                        that follow the window
    test_arrow_and_bar.py
                        the arrow of a box waiting for a key, and its
                        blink; a choice's bar, without the window and
                        wrapping; and the bar beside a face on each side
    test_message_layer_above.py
                        the grove sign's boxes without the window over the
                        layer above, untinted and under a sepia
    test_change_system.py
                        the wardrobe's `ChangeSystemGraphics`: the window,
                        its bar and its arrow with dusk's System, on both
                        cores, and the System through a save and a reset
    test_variable_in_text.py
                        `\V[n]` in a box and in a choice against the number
                        written, and `\\` drawn
    test_long_book.py   the library's page that crosses a bank of the text
                        block, and the one past it, drawn as the first;
                        which they are is read from the cartridge, through
                        `text_block.py`
    test_compositor.py  a line length that cannot be, made up in RAM: the
                        compositor cuts the line and writes nothing past
                        its buffer
    test_screen_letters.py
                        Latin-1 on the text screens: Zoë's name in a box,
                        `\N[0]`, and on the menu; the Poción Ácida on the
                        items screen, in a shop and in the battle's item
                        list, against the Avispón

And the first ten that came from A Blurred Line's `tests/rpgmaker/` on
2026-11-22, with their cases rewritten on these maps —phase 2 of the
research—. They ask the ROM's RAM, not the screen, so they have no goldens:

    test_variables.py   `ControlVars`: the operations, the random numbers
                        against the xorshift, the branch by variable both
                        ways, a character's place on RM2k's screen, the
                        word's ceiling, an item's count, and the
                        variables through a save and a reset
    test_conditional.py `ConditionalBranch`: the branch that runs with its
                        switch turned on before the page, and the ones
                        skipped, after which the page goes on
    test_labels.py      `Label` and `JumpToLabel`: backwards, forwards, to
                        one that is not there and inside an `else`
    test_key.py         `KeyInputProc`: the number of each key, the edge
                        and not the button held, and cancel winning
    test_speed.py       the pad walks at the speed a route left, to the
                        pixel, and the speed travels in the save
    test_jumps.py       the budget of chained teleports comes back with
                        control; the lookout's dispatcher sends the hero on
    test_terrain.py     `StoreTerrainID` on the showcase's first four
                        tiles, which its ChipSet gives four terrains
    test_same_door.py   the doors' door to the same map keeps what moved
                        when it opened, there and back
    test_own_action.py  the action key looks at the hero's own cell for an
                        event above them, and not at the one in front
    test_camera.py      the patchwork's window in the VRAM against the
                        camera, two rows or columns a tick

And on the same day, for what no test of A Blurred Line looked at:

    test_erase_event.py `EraseEvent` on the erasure: a statue on the
                        hero's layer that erases itself is not drawn and
                        lets the hero through its cell, its foreground
                        page goes on, it stays erased over a jump to the
                        same map and comes back when the map is loaded
                        again; and a parallel page that erases its walking
                        event stops there, does not start again and leaves
                        it still and not drawn
    test_animation_flash.py
                        a battle animation on the anvil's still events
                        drawn with a ChipSet tile —one on itself, one
                        named by id— flashes them and not the hero

And on 2026-11-29, the music, from A Blurred Line's `tests/rpgmaker/`, on
the bandstand, map 41, and its lawn, shed and hall —42, 44 and 45—; and
the MSU-1 path of a game that needs it, on the `test-msu` pair:

    test_bandstand.py   a map's song as it is entered, with its samples and
                        at the volume of its properties, the same song into
                        the next map and into one that leaves the music to
                        an event, not started over, another at its own
                        volume, and the level through a save; the
                        fiddler's `PlayBGM` at half volume, faster, softer
                        without restarting and fading in, and the singer's
                        same song twice
    test_song_fade.py   a `FadeOutBGM` lowers the song and not the sound
                        effects, and a sound effect on the meadow, with no
                        music, is heard: the core's audio
    test_music_package.py
                        how a map's audio package goes up beside what
                        plays: whole after jumps with the music silenced,
                        completed by the next `PlayBGM`, an exit song and
                        an apart one uploaded alone, and the sound effects'
                        shared places
    test_msu_required.py
                        `test-msu` without its `.msu`, or with another
                        build's, shows that it is missing and does not
                        boot; with its own, it boots
    test_msu_twins.py   `test-msu` against `test-msu-rom`: the boot, a
                        battle and the bandstand's music
    test_msu_load.py    every map of `test-msu`, loaded from the `.msu`,
                        byte for byte against what the converter left in
                        `raw/`

And on 2026-11-29, the title, saving and the empty party, from A Blurred
Line's `tests/rpgmaker/`, where the 4bpp title and the empty party had
cartridges of their own, and the Game Over picture and a custom menu,
which only that game had:

    test_title.py       the title: its picture at 4 bits, "New Game" on the
                        meadow with the clock stopped until then,
                        "Continue" greyed without a save and lit with one,
                        each of the four slots loading its own, the slot
                        screen with the party's faces, the way back from it
                        in mode 1, the map after it in mode 3, and
                        "Shutdown" black for good
    test_save.py        the camp's save point: the slot chosen and no
                        other, cancel, the switches and a locked hero
                        through a reset, the four slots in the SRAM, the
                        slot screen's goldens, and down held there
    test_save_slots.py  a torn slot, and a save from another build, on the
                        slot screens
    test_repeat.py      a held arrow in the pause menu, 23 frames and then
                        every 4
    test_game_over.py   `GameOver`: the database's picture, and A back to
                        the title; the same screen from the arena's
                        Reaper, a battle lost with no defeat handler, and
                        from the Hexer's field, a random one lost; the
                        Mourner's, lost with a handler, goes on; and
                        `ReturntoTitleScreen`, which skips it
    test_custom_menu.py the camp's journal, a custom menu: its option, its
                        subjects, tabs and pages, a portrait, a table and a
                        grey tab, and the same screen from the Journal item
    test_empty_party.py the party emptied: the hero not drawn and walking,
                        Wren joining and drawn, the menu greyed, and a save
                        with nobody
    test_items_past_255.py
                        items 42-300, written by a script: the camp's junk
                        dealer sells most, so the cartridge carries 264 and
                        the last are past a byte; the items screen, the
                        pedlar's shop and the equipment screen with them

And on 2026-11-29 the walking, routes and jumps ones, from A Blurred Line's
`tests/rpgmaker/`, where they ran on its map 6 from test pages. Each is a
case of the board that sets the yard's case variable and goes there; the
yard's director, an autostart event with a page per case, runs the rest on
arrival, so that the converter sees what they name —the yard's events, the
graphics a route changes to— on the yard:

    arrival.py          a yard case chosen and its arrival waited for, from
                        where the ticks are counted as A Blurred Line's
                        harness counted them
    test_routes.py      `MoveEvent` on the hero and on the walker, the ghost
                        and the keeper: the steps, jumps, phasing, the
                        frequency and the speed, the animation stopped,
                        `face_hero`, the diagonals, command 34's graphics,
                        `ChangeEventLocation`, `HaltAllMovement`, a box
                        over a scrolling yard, the mat stepped on at a
                        route's end and with the pad, and the chest that
                        stops a hero a route left phasing
    test_route_turns_and_diagonals.py
                        the hero's diagonal steps —both L's and where they
                        end up facing—, forward, the relative turns on the
                        hero and the walker, the random step, and what looks
                        at the hero on the hero
    test_routes_moving_away.py
                        the walker's random step, moving away and facing
                        away from the hero
    test_locked_direction.py
                        a hero locked by a route turns neither with the pad
                        nor with the steps and talks where they tried to go;
                        the cart, a fixed graphic, does not turn with one
    test_blocked_jump.py, test_stuck_jump.py, test_jump_speed.py,
    test_jump_in_place.py
                        a jump that cannot land still turns, one that ends
                        a route lands, how long it lasts at each speed, and
                        a hop in place on a bush, the hero's and the
                        hopper's
    test_hidden_hero.py `PlayerVisibility`: hidden, and back
    test_gallery.py     the gallery's pictures, `Caption` and `Rec`: two at
                        once, `MovePicture`'s tone and transparency, by
                        variables, stuck to the map while it pans, and back
                        from a battle and from the menu; and the Postcard,
                        an automatic common event whose pictures are the
                        cartridge's one shared set, shown on the clearing

And from A Blurred Line's events and commands, on 2026-11-29, on the
workshop:

    test_chained_boxes.py
                        the Still's two boxes of four lines, a map's own
                        text: the second found past the first in the
                        block, and started by the A that closes the first
    test_chest.py       a page's conditions by a variable and by an item:
                        the chest is not there, closed, or open with the
                        Key
    test_variables.py   (two more) a character's map cell, the hero's and
                        an event's after a route, and `ChangeEventLocation`
                        with the cell in two variables
    test_flash.py       `FlashSprite` on the Mover, which his Twin shares
                        —the divergence of a flash on someone else's
                        palette—, and two flashes that overlap: the one
                        that ends leaves its event as it was
    test_tint.py        `TintScreen` black, grey and past 100, and
                        `FlashScreen`'s lightning
    test_pan.py         `PanScreen` two cells and back, waited for; a
                        return with nothing to do takes no tick; the rain
                        goes with the camera
    test_shake.py       `ShakeScreen` at its furthest each way: weak,
                        strong, against the map's corner and in the rain
    test_battle_animation.py
                        a battle animation on the map: the Flare's screen
                        flashes, and the Blow drawn on the hero and on the
                        Mover, with its empty frames drawing nothing
    test_timer.py       the timer's digits running, one that goes off on
                        the tick after its last second without showing
                        00:00, and one set from a variable
    test_box_waits.py   a box closed by A, with the pad held not moving
                        the hero; one that closes on its own after one
                        and after three pauses; `\.`, `\|` and `\!` in the
                        middle of one; and `Wait`, two seconds to the tick
    test_branch_on_items.py
                        `ConditionalBranch` on the Key carried, on what
                        Fen —actor 13, in no party— wears and on what
                        skill he knows, and on who is in the party, each
                        both ways
    test_branch_on_direction.py
                        `ConditionalBranch` by a character's direction:
                        an event as its page draws it and after a route
                        turned it, one with no graphic, and the hero
    test_transitions.py `ChangeScreenTransitions` before a `Teleport` to
                        the workshop: the mosaic and the zoom halfway down
                        and up, and the cut and "none" to erase and to show

And A Blurred Line's battle tests, from 2026-11-29, fought in the arena:
`battle.py` drives the battle —the fighters, the modes, a step at a time—
for them.

    test_encounters.py  the random encounters: the strip's battle on the
                        first step, the arena's field on the step its seed
                        gives, and its screen; the drummer's
                        `ChangeEncounterSteps` of 10 and of 0, the arena's
                        8 back on entering it again, and the command on
                        the meadow, which has no troop
    test_battle.py      the Sentry's battle: the HP and SP the team starts
                        with, every action's books and range, the
                        critical, the skills —damage, switch, healing,
                        parameters—, the handlers, fleeing, the averages
                        of thirty hits, the menu's order, and Pell, who
                        knows no skill
    test_battle_screens.py
                        the screens: the Swarm over the backdrop its
                        encounter names, a target, the Sentry over the
                        arena's, the items, the skills, and the arena
                        given back after a battle; the battle's texts are
                        past the 255th, as in a big game
    test_battle_items.py
                        the items in battle: which the list offers, the
                        Potion, the Elixir on the fallen, the SP
                        medicines, the Miracle Drop and the Oil nobody in
                        the team can drink
    test_battle_attributes.py
                        a weakness or a resistance multiplies a weapon's
                        hit and a skill's, and Heat Barrier shifts a rank
                        for the rest of the battle
    test_battle_special_items.py
                        a special item casts its skill without the SP, for
                        the actors its `actor_set` lets use it
    test_battle_skill_results.py
                        the lines under a skill's or an item's: a damage,
                        a recovery, three lowerings and a condition, and
                        a kill that lowers nothing after it
    test_battle_attack_results.py
                        the line under an attack's: a miss, a hit of zero
    test_battle_switch_skills.py
                        a map's switch skill grey in battle, and not chosen
    test_battle_weapon_past_255.py
                        a weapon past the 255th item hits as RM2k says
    test_battle_audio.py
                        the battle's song and the victory's, the Bard's
                        song back after the battle and with an MSU-1
                        track, the Piper's `ChangeSystemBGM`, a sound
                        effect for each kind of hit, and the Drainer's HP
                        and SP through the camp's save
    test_battle_messages.py
                        the messages split at the spaces, and the Medic's
                        Elixir message and the Oracle's Sense on the screen
    test_troop.py       the Oracle's: Sense and Absorb, switch skills whose
                        pages swap them, teach, count and say what the
                        database says, and a page met all along that runs
                        once a turn
    test_troop_events.py
                        pages by HP that show hidden enemies, a hidden one
                        neither a target nor counted for winning, a turn 1
                        page with its sound, shake and long box, and a
                        turn page every three turns
    test_troop_systems.py
                        the annex's Trial: a summon in the summoner's
                        slot and a common event that undoes it after the
                        battle, an actor's HP in a variable, a lethal
                        `ChangeHP`, an enemy's HP, the party raised, and a
                        radio that equips, heals or plays a tape's song
    test_battle_flash.py
                        a troop page's flash over the scene and not the
                        windows, how long it lasts, its goldens, and the
                        Captain's tint and `TerminateBattle`, after which
                        the map's page goes on
    test_battle_conditions.py
                        `ChangeMonsterCondition`: Charm, an enemy that
                        hits its own side until it breaks free, and the
                        Barbs, its parameters halved, with their goldens
    test_victory.py     what the victory tells: the experience, a page per
                        actor that levelled up with its skills, over two
                        pages when they do not fit, the gold and the items
                        dropped, and the item cap
    test_experience.py  experience and level: the starting ones, to the
                        living alone, the caps, `FullHeal` at the current
                        level, the save, the battle's parameters at the
                        current level, the skills of each level passed, and
                        the menu and the slot screen's goldens
    test_battle_scene.py
                        the scene the console composes, with a battler gone
                        from the middle of three and all of them, a skill
                        that hits many, and an enemy that chooses by rating
    test_battle_fade.py the battle's transition: black over the audio's
                        load on the way in and out, and the same mosaic
    test_long_list.py   the Scholar's: Kael's skills past the window, which
                        scrolls just enough, and A chooses the one marked
    test_bush.py        the thicket: on a map past palette 3 the hero's
                        feet stay whole

A capture with no golden is left in `tests/snapshots/golden/` and the test
fails: it is looked at and, if it is right, copied to `tests/golden/` in a
commit of its own that says why.
