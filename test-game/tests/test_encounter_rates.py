"""A terrain's encounter rate, step by step on the ROM, by RM2k's rule.

In RM2k each step of the hero adds the `encounter_rate` of the terrain it
steps onto to an accumulator, the table's row climbs while `accumulated /
steps` reaches the next one's, and the chance is `pmod / steps * rate /
100` —easyrpg's `Game_Player::UpdateEncounterSteps`—. Until 2026-11-01 the
console assumed every terrain was worth 100. This walks rubble worth 250,
after three steps of grass worth 100, and after each step holds what the
ROM keeps —the accumulated rate and the row— to that rule: the rates of
the terrains stepped on since the last encounter, and RM2k's table. An
encounter sets both back to zero, and a step whose chance is past one has
to bring one. See `encounter_step` in `runtime/encounters.s`.

**Whether a step brings an encounter is a roll**, and the test only asks
that it can happen: from the quarry's landing, the walk is played with the
encounters' generator, `ENC_RNG`, at 1, 2, 3… —`battle.until_it_happens`—
until one comes up on the rubble with steps left after it, so that the
climb after a battle is held to the rule too. Each seed's walk is
deterministic, so it is not flaky; which seed does it is not written,
and changing the generator changes which one, not the test. How often
encounters come —the rubble's two and a half times the grass's— is not
checked: only the row shows it. Until 2026-12-04 the test compared the
ROM with a copy of the console's count written in Python, its generator
and its random state included, step by step (option (a) of
[the task](https://github.com/lautarodragan/the-advocate-work/blob/main/tasks/the-encounter-rate-test-expects-our-own-dice.md)).

The place is the quarry, map 65: grass from x 13 to the east and, from
x 12 to the west, terrain 7, *Rubble*, worth 250. Its `encounter_steps` are 12
and its troop the Moth, troop 25, a single enemy of one HP that only
defends; the team page makes Kael the party. The walk goes west from the
guide's landing, (16, 7), and each encounter is fought and won.

It was A Blurred Line's, in the ports, on its map 5, whose encounters the
test wrote into RAM, until 2026-11-30: no leg of that game reaches it.
"""

from battle import Fight, in_battle, until_it_happens, until_the_battle
from play import boot, go_to
from test_encounters import ENC_TABLE

QUARRY = 65
START = (16, 7)
RUBBLE_FROM = 12
GRASS, RUBBLE = 100, 250
STEPS = 12
# How many seeds may be tried before saying an encounter on the rubble can
# never happen: with twelve steps and the rubble at 250, most walks bring
# several.
SEEDS = 10


def climb(row, accumulated):
    """RM2k's row after a step: it climbs while `accumulated / steps`, an
    integer division, reaches the next row's minimum, and never goes down."""
    while row + 1 < len(ENC_TABLE) and accumulated // STEPS >= ENC_TABLE[row + 1][0]:
        row += 1
    return row


def always(row, rate):
    """Whether RM2k's chance for the step, `pmod / steps * rate / 100`, is
    past one: `PercentChance` then always says yes."""
    return 2.0 ** ENC_TABLE[row][1] / STEPS * rate / 100 >= 1


def state(sess):
    return {"accumulated": sess.word("ENC_ACC"), "row": sess.byte("ENC_IDX"),
            "pending": sess.byte("ENC_ASKS")}


def fight_it_out(sess):
    """The Moth's battle, attacking until it falls, and the map back."""
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    f.play_out()
    f.close()
    assert sess.map_() == QUARRY
    sess.until_control()


def walk(sess):
    """The walk west to the quarry's edge, each encounter fought: for each
    step, (x, the terrain's rate, the ROM's state as the step begins, the
    ROM's state after the battle or None)."""
    steps = []
    for x in range(START[0] - 1, 0, -1):
        rate = RUBBLE if x <= RUBBLE_FROM else GRASS
        for _ in range(8):
            sess.advance("left")
            # `tile_x` is where the step goes as soon as it begins, which is
            # when the encounter is counted.
            if sess.word("tile_x") == x:
                break
        else:
            raise AssertionError("the hero did not step to x %d from %s"
                                 % (x, sess.cell()))
        rom = state(sess)
        after = None
        if rom["pending"]:
            fight_it_out(sess)
            after = state(sess)
        else:
            sess.run(20)
        assert sess.cell() == (x, START[1]), sess.cell()
        assert not in_battle(sess)
        steps.append((x, rate, rom, after))
    return steps


def on_the_rubble_and_after(steps):
    """An encounter on the rubble, with a step after it."""
    return any(rom["pending"] and x <= RUBBLE_FROM
               for x, _rate, rom, _after in steps[:-1])


def test_rubble_counts_two_and_a_half_times(core):
    sess = boot(core)
    go_to(sess, "Quarry")
    sess.until("control in the quarry", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (QUARRY, START)
    assert sess.party() == [7], sess.party()
    assert (sess.word("ENC_ACC"), sess.byte("ENC_IDX")) == (0, 0)

    steps, _seed = until_it_happens(
        sess, lambda: walk(sess), on_the_rubble_and_after, limit=SEEDS,
        write=lambda s, seed: s.put_word("ENC_RNG", seed))

    accumulated, row = 0, 0
    for x, rate, rom, after in steps:
        if rom["pending"]:
            expected = {"accumulated": 0, "row": 0, "pending": 1}
        else:
            accumulated += rate
            row = climb(row, accumulated)
            assert not always(row, rate), (
                "the step onto x %d, a terrain worth %d on row %d, brought no "
                "encounter: RM2k's chance there is past one" % (x, rate, row))
            expected = {"accumulated": accumulated, "row": row, "pending": 0}
        assert rom == expected, (
            "the step onto x %d, a terrain worth %d, left the ROM at %s and "
            "RM2k's rule at %s" % (x, rate, rom, expected))
        if rom["pending"]:
            assert after == {"accumulated": 0, "row": 0, "pending": 0}, (
                "after the battle on x %d the ROM is at %s" % (x, after))
            accumulated, row = 0, 0
