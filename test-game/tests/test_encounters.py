"""Random encounters: every how many steps a battle comes, as each map's
`encounter_steps` says and as `ChangeEncounterSteps` changes it.

The chance is RPG Maker 2000's: in `Game_Player::UpdateEncounterSteps`
each step adds the terrain's rate to an accumulated count, the count over
the map's steps picks a row of a table, and the row's `pmod` over the steps
is the step's chance. The console precomputes the two numbers that come out
of the steps —the step's chance in 1/65536, `ENC_BASE`, and at which
accumulated count each row is crossed, `ENC_THR`—, so that a step is a
shift and a comparison: see `encounter_steps` in `runtime/encounters.s`.
Its randomness is its own, seeded with `ENC_SEED`: on which step a battle
comes is its roll, which no test here expects —RM2k says only that it can
come, and a new generator must not turn them red with nothing wrong—. How
often, over many seeds, is `test_encounter_rates.py`'s.

The places, all reached from the guide:

* **the strip**, map 38, whose `encounter_steps` are 1. Until 2026-09-29 a
  cartridge with an encounter every step did not assemble: `1 / 1` in
  1/65536 is 65536, which does not fit in `ENC_BASE`'s word. It saturates
  at 65535 since then, and it is still "always", as in RPG Maker 2000:
  the first step gives row 4, whose `pmod` is 2, so the chance is 2 and
  `PercentChance` says yes; on the console it is the carry of
  `$FFFF << 1`.
* **the arena's field**, map 37 below the fence: an area of the tree, with
  the Wasps for troop, in a map whose steps are 8 and which has no troop of
  its own; the hero walks up from the bottom until the battle comes.
* **the drummer**, in the arena's row: "Fewer beasts" is a
  `ChangeEncounterSteps` of 10, "No beasts" one of 0.
* **the tester's `encounter-steps-nowhere`**, a `ChangeEncounterSteps` of
  10 on the meadow, which has no troop at all.

They were A Blurred Line's —`test_encounter_every_step.py`,
`test_encounter_steps.py` and `test_battle_golden.py`'s `encounter`—, on its
maps 21, 66 and 5 and with the `--test-encounters` flag of two test
cartridges, until 2026-11-29: the strip and the field are maps whose own
properties say so, which a player meets.
"""

from rm2k_snes_harness import golden

from battle import (ARENA, LANDING, face, in_battle, until_mode,
                    walk_into_a_battle)
from play import go_home, go_to, playing, choose, boot

STRIP = 38
# The steps of the arena and of the strip, in `src/maps.json`.
ARENA_STEPS = 8
# On which step RM2k's table makes the field's battle certain, whatever the
# roll: each step of a terrain of rate 100 adds 100 to the count, and at 1280
# —the row of 160, times the arena's 8 steps— the chance of 1/8 is multiplied
# by 8. The field is 19 rows tall above the guide's landing.
CERTAIN_BY = 13
# Generous: a step is 16 frames at the hero's speed, and the transition into
# the battle takes some 170 more.
CAP = 1200

# RPG Maker 2000's table of `Game_Player::UpdateEncounterSteps`: the row
# an accumulated ratio reaches, and the power of two its chance is shifted
# by. `{INT_MAX, 16.0}` is a cap never reached.
ENC_TABLE = ((0, -4), (20, -3), (40, -2), (60, -1),
             (100, 1), (140, 2), (160, 3), (180, 4))


def enc_base(steps):
    """`1 / encounter_steps`, in 1/65536, truncated; zero is off, and one
    step saturates at `$FFFF`, which still fights on every step —see `base`
    in `rm2k-snes-battle`—."""
    return 0 if steps <= 0 else min(0xFFFF, 0x10000 // steps)


def enc_thresholds(steps):
    """The accumulated count at which each row but the first is crossed:
    `count / steps >= row` is `count >= row * steps`, with no division.
    The ROM's eighth word is `$FFFF`, never crossed."""
    return [row * steps for row, _ in ENC_TABLE[1:]] + [0xFFFF]


def read(sess):
    """(ENC_BASE, the eight words of ENC_THR, ENC_REG)."""
    raw = sess.console.ram(sess._ram("ENC_THR"), 16)
    thresholds = [raw[k] | raw[k + 1] << 8 for k in range(0, 16, 2)]
    return sess.word("ENC_BASE"), thresholds, sess.word("ENC_REG")


def test_on_the_strip_the_first_step_is_a_battle(core):
    sess = boot(core)
    go_to(sess, "Strip")
    sess.until("control on the strip", sess.has_control, 600)
    assert sess.map_() == STRIP
    steps = walk_into_a_battle(sess, "up", CAP)
    assert steps == 1, (
        "the battle came after %d step(s); with encounter_steps 1 it comes "
        "on the first" % steps)


def test_the_field_brings_a_battle(core):
    """The field's battle, on whichever step the roll gives it, and its
    screen: the Wasps over the arena's backdrop, which the map's node
    names. Until 2026-12-15 it had to come on step 8, the one our generator
    gave when the golden was frozen; the screen does not depend on the
    step."""
    sess = boot(core)
    go_to(sess, "Arena field")
    sess.until("control in the field", sess.has_control, 600)
    assert sess.map_() == ARENA
    steps = walk_into_a_battle(sess, "up", CAP)
    assert 1 <= steps <= CERTAIN_BY, (
        "the field's battle came on step %d, and RM2k's table makes it "
        "certain by step %d" % (steps, CERTAIN_BY))
    until_mode(sess, "COMMAND")
    sess.console.run(30)
    golden("encounter", sess.image(), core)


def in_the_arena(core):
    sess = boot(core)
    go_to(sess, "Arena")
    sess.until("control in the arena", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (ARENA, LANDING)
    return sess


def drum(sess, option):
    """The drummer, right above the landing: option 0 is 10 steps, 1 is
    none."""
    face(sess, LANDING[0])
    for _ in range(6):
        sess.press("a")
        if sess.running_a_page():
            break
    choose(sess, option)
    sess.until_control()


def test_the_arena_has_its_steps(core):
    sess = in_the_arena(core)
    base, thresholds, _ = read(sess)
    assert (base, thresholds) == (enc_base(ARENA_STEPS),
                                  enc_thresholds(ARENA_STEPS))


def test_changing_the_steps_changes_the_chance_and_the_rows(core):
    sess = in_the_arena(core)
    drum(sess, 0)
    base, thresholds, _ = read(sess)
    assert (base, thresholds) == (enc_base(10), enc_thresholds(10)), (
        "ChangeEncounterSteps of 10 in the arena left ENC_BASE at %d and "
        "the thresholds at %s" % (base, thresholds))


def test_loading_the_map_again_returns_to_its_steps(core):
    """RPG Maker 2000 reads `encounter_steps` from the tree on every load:
    what the command set does not survive leaving and coming back."""
    sess = in_the_arena(core)
    drum(sess, 0)
    go_home(sess)
    go_to(sess, "Arena")
    sess.until("control in the arena", sess.has_control, 600)
    base, thresholds, _ = read(sess)
    assert (base, thresholds) == (enc_base(ARENA_STEPS),
                                  enc_thresholds(ARENA_STEPS)), (
        "back in the arena, ENC_BASE is %d and the thresholds %s"
        % (base, thresholds))


def test_zero_turns_them_off(core):
    sess = in_the_arena(core)
    drum(sess, 1)
    base, _, _ = read(sess)
    assert base == 0, (
        "ChangeEncounterSteps of 0 left ENC_BASE at %d, and zero is off"
        % base)


def test_on_a_map_without_troops_nothing_turns_on(core):
    """With no troop on the map nor in an area there is no encounter to
    turn on: the base stays at zero, and the register says none."""
    sess = playing(core, "encounter-steps-nowhere")
    sess.until_control()
    base, _, register = read(sess)
    assert register == sess.symbol("ENC_NONE") and base == 0, (
        "on the meadow, without troops, ChangeEncounterSteps of 10 left "
        "ENC_REG at $%04X and ENC_BASE at %d" % (register, base))
    assert not in_battle(sess)
