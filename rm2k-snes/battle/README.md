# rm2k-snes-battle: an RPG Maker 2000 game's battle, as a cartridge carries it

A library, which the converter is compiled with: `cargo test`.

A cartridge's battle is RM2k's, computed ahead of time into what the
console only reads. `tables` makes two tables:

* **experience and level per actor**: RM2k's experience curve —in floating
  point, which the console does not have— for every level, the starting
  experience and level, the level cap and the six parameter curves, in
  one slot per actor that can fight;
* **the random encounters of each map**: which troops come out where —the
  whole map or an area of it—, and RM2k's odds per step, turned into
  integers the console shifts and compares.

`model` answers the rest of what the battle carries, as data the caller
writes into its tables:

* **the model**: which skills the battle offers and to whom, what each
  enemy can do, which items go in its list, what a troop gives;
* **its text screen**: where each thing goes on the grid of cells the
  console writes the battle on, and the texts it writes there —the
  commands, the victory's lines, the names—, already cut to what fits.

The battle itself is played only by the console. Until 2026-12-15
`simulate.rs` played it here too, turn by turn, with the same rules and
the same randomness, and `field.rs` a healing skill from the pause menu:
a game's tests asked them through a binary until 2026-11-27, when they
moved to RM2k's rules written in the harness —see the task
[`battle-tests-without-simulate`](https://github.com/lautarodragan/the-advocate-work/blob/main/tasks/battle-tests-without-simulate.md)—;
the JSON questions that binary answered —`simulate`, `lines`,
`experience`, `field-skill`— went on 2026-11-29, and the two files on
2026-12-15, when only the crate's tests still played them —see
[`the-battle-model-is-played-only-by-its-tests`](https://github.com/lautarodragan/the-advocate-work/blob/main/tasks/the-battle-model-is-played-only-by-its-tests.md)—.

The battle's pictures —the backdrops, the battlers, the animations— are
still made by the converter that calls this.

## One stage of a converter

This is one domain of a game converter. The converter orchestrates, and
calls this crate's `stage` module as functions —`tables` and `model`—,
each answering its files by name. Every stage is called that way since
2026-11-24; until then the others were run from the PATH as separate
programs, and until 2026-11-27 this crate's binary was a `main` over the
ones a game's tests asked —`model` and the model's questions— that wrote
them into `--out`. Every stage has the
same shape, and this crate was the first to be written to it:

* **It reads the game itself**, from a Ditto dump —the `data` path—, **with
  Ditto's library**: `ditto::dump::Dump` and the schema's types, which are
  liblcf's names. It keeps no model of the format and no reader of its
  own, and it reads only the sections it uses —here `actors` and the
  tree—. A field the dump leaves out holds the format's default, which is
  what Ditto says an absent field means.
* **The rules of RPG Maker are `rm2k-rules`'**, not the stage's: here the
  experience curve and which zones a map's encounters come from. What the
  stage keeps is what belongs to the console: how the tables are laid
  out and what fits.
* **What the game does not say comes in a request**: a JSON the caller
  writes, with what the cartridge decided —here, which actors fight and
  which maps it carries, with their sizes— and whatever the project changed
  on top of the dump —here, tree nodes of maps the game does not have—. The
  request carries decisions and patches, never data the dump already has.
* **Logic of another domain comes as input, not as code.** Which actors
  can fight is the party's business, and arrives as a list; which troops
  the cartridge carries is the troops' business, and goes back as a list
  for the caller to hand over. A constant of the engine comes along, with a
  comment that says where it was measured.
* **What it writes is pieces of the `.inc`**, text for ca65, one file per
  piece, which the caller puts where they go; **and a JSON** with
  what the rest of the conversion needs to know about them —`battle.json`—.
  Nothing in it knows where a cartridge is built.
* **One kind of no**, `Bad`: it does not fit, the dump is broken, the call
  is wrong. The converter stops with the message, after the stage's name.
* **Its tests need no game**: a small one is built inside the test, made
  to touch the tables' edges (`tests/tables.rs`). The model's game is
  bigger and lives in `tests/game/`, with twenty-six models asked of it
  and which of them must be refused (`tests/model.rs`).

## The request of `tables`

    {"party": [1, 3, 8],
     "maps": [{"id": 4, "width": 40, "height": 30}, ...],
     "encounter_steps": null}

* `party`: the actors that can fight, by RM2k number. Only they gain
  experience, so only they get a slot: the save grows by four bytes per
  actor that fights, not per actor in the database.
* `maps`: the cartridge's maps, in its order, with their size in cells.
* `encounter_steps`: `null`, or the steps every map gets instead of its
  own. It is for test cartridges: an encounter every hundred steps is what
  a player wants and not what a test does.

It is `Request` in `src/lib.rs`, and `battle.json` is `Answer` there.

## What `tables` writes

Its files, by name:

* `experience.inc`: `EXP_K`, `EXP_LEVEL_MAX` and the tables `actor_exp_k`,
  `exp_initial`, `exp_level_max`, `exp_curve`, `exp_table`, `level_row` and
  `level_params`, in `RODATA`, which is where it leaves the segment.
* `encounters.inc`: `enc_map`, `enc_base`, `enc_threshold_n`,
  `enc_zone_init`, `enc_zone_n`, the four sides of each zone, and
  `enc_troop_init`, `enc_troop_n` and `enc_troop`. It opens no segment: it
  goes wherever it is included, outside bank 0.
* `battle.json`: the experience slots —which actor each save slot belongs
  to, `null` for one nobody owns—; per map, its encounter record or 255;
  how many records and zones; and the troops the encounters name, in order,
  which the cartridge has to carry.

Every table has a `.block` in front: the ROM reads them with
`lda f:table, x`, and one split across two banks would read its second half
from the next.

## `model`

It is the converter's second call, after the event pages compiled: by then
it knows every troop the cartridge fights and every (actor, skill) pair
the compiler gave a slot.

    {"actors": [11, 12], "troops": [82, 97], "items": [1, 2],
     "skill_pairs": [[11, 131], [11, 146]], "item_name_width": 20}

* `actors`: the ones that can be in the party.
* `troops`: the ones the cartridge's battles ask for, in its order.
* `items`: the ones the cartridge knows.
* `skill_pairs`: every (actor, skill) the event compiler gave a slot, in
  the slots' order. They are the skills an actor can end up knowing, which
  are more than its learning table's.
* `item_name_width`: how much of an item's name the item screens write,
  which is theirs: the victory names what it found with it.
* `font` and `letter_spacing`, optional, and `exfont`: the game's font,
  as the screens stage takes them. With them the answer says what that
  font leaves out.
* `letters`, optional: the letters the text screens carry, which an
  item's name in a victory line keeps.

The request is `ModelRequest` in `src/model.rs`, and the answer `Model`:
the converter builds and reads those types.

It writes `model.json`: `layout`, the geometry and the model's constants
—see `layout`—; `enemies`, those of the troops, and `actions`, what each
can do, as `[rating, skill or null, effective]`; `skills`, the ones the
cartridge carries, and `taught`, the ones leveling up teaches; per pair,
the level its learning table teaches it at (`pair_levels`); per item,
whether the battle offers it (`item_battle`) and the skill a special one
casts, or 0 (`item_skill`), whose skill is also in `skills`; per troop, its experience and
gold; and `texts`, what the battle writes, cut to its place. With the
font, also `cut`, the names a place cuts —actors, states, enemies,
skills, items and commands, each against its cells—; `pairs`, how many
pairs of tiles of the text layer the busiest skill list and item list can
ask for, with the widest texts the cartridge can put in them; and, only
when it does not fit, `party_line`: why the party's line —its HP and SP,
which are runs the console does not cut— does not fit with that font. The
answer is
no if the victory does not fit in its window or an enemy carries more
actions than the console weighs.

The battle screen's geometry, in cells, and the model's constants —the
seed, the commands, the outcomes— go to the emission inside `model.json`,
and a game's tests read the ones they need from a built cartridge's
`.sym`. Until 2026-11-25 the binary, which went on 2026-11-27, wrote them
alone, with `layout`.

## Where the numbers come from

The experience curve, the level cap, the starting experience and level are
easyrpg-player's `Game_Actor` —`CalculateExp`, `MakeExpList`,
`GetNextExp`, `GetMaxLevel`, `SetLevel`—, and which troops a map's zones
hold is its `GetEncountersAt`: both in `rm2k-rules`. The encounter odds are its
`Game_Player::UpdateEncounterSteps`, whose eight rows of `pmod` are powers
of two, so `1 / steps` in 1/65536 is shifted instead of multiplied. The
source says which function each one is.

The model's rules —which skills the battle offers, what an enemy can
do, which items go in its list— are easyrpg-player's too, and
`src/rules.rs` says which function each is; the formulas the battle
computes with —damage, hit, critical, variance, turn order, escape— are
the console's, in the runtime, which says the same of each. What is not
RM2k's is on purpose and declared there: the randomness is a sixteen-bit
xorshift with the battle's own seed —`BATTLE_SEED`, in `src/screen.rs`—,
and the divisions are integer.

The encounters count **the terrain's rate**, since 2026-11-01: RM2k adds
the `encounter_rate` of the terrain the hero steps onto each step, and the
rows are thresholds on that accumulated rate —`rate_thresholds`— and the
chance is multiplied by the rate as a factor in 1/256 —`factor`,
`chance`—. Until then the engine assumed 100 everywhere, which is what
every terrain had in the maps with encounters of the game it was measured
against. What the console cannot count is more than `STEPS_MAX` steps,
364: the thresholds are words.
