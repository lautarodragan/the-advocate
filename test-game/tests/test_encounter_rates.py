"""A terrain's encounter rate: the ROM against the model, step by step.

In RM2k each step of the hero adds the `encounter_rate` of the terrain it
steps onto to an accumulator, the table's row climbs by `accumulated /
steps`, and the chance is `pmod / steps * rate / 100` —easyrpg's
`Game_Player::UpdateEncounterSteps`—. Until 2026-11-01 the console assumed
every terrain was worth 100. This walks rubble worth 250, after three
steps of grass worth 100, and compares after each step what the ROM keeps
—the accumulated rate, the row, the encounters' randomness and whether one
came up— with the model below, fed the same rates. See `encounter_step` in
`runtime/encounters.s`.

The place is the quarry, map 65: grass from x 13 to the east and, from
x 12 to the west, terrain 7, *Rubble*, worth 250. Its `encounter_steps` are 12
and its troop the Moth, troop 25, a single enemy of one HP that only
defends; the team page makes Kael the party. The walk goes west from the
guide's landing, (16, 7), and each encounter is fought and won, so the
comparison runs through the climbs after it too: the troop is chosen with
one more number of the encounters' randomness, and the accumulated rate
and the row are back at zero.

It was A Blurred Line's, in the ports, on its map 5, whose encounters the
test wrote into RAM, until 2026-11-30: no leg of that game reaches it.
"""

from battle import Fight, in_battle, until_the_battle
from play import boot, go_to
from test_encounters import ENC_TABLE, enc_base, enc_thresholds
from test_variables import next_random

QUARRY = 65
START = (16, 7)
RUBBLE_FROM = 12
GRASS, RUBBLE = 100, 250
STEPS = 12


def enc_factor(rate):
    """A terrain's `encounter_rate / 100` in 1/256, truncated: 100 is 256.
    See `factor` in `rm2k-snes-battle`."""
    return min(0xFFFF, max(0, rate) * 256 // 100)


def enc_chance(base, idx, factor):
    """The step's chance, in 1/65536, or None if it is "always": `base *
    factor`, shifted by the row's `pmod`, and the factor's `/ 256` last."""
    shift = ENC_TABLE[idx][1]
    product = base * factor
    product = product >> -shift if shift < 0 else product << shift
    chance = product >> 8
    return None if chance > 0xFFFF else chance


class Encounters:
    """The encounter state of a map with troops of its own: A Blurred
    Line's model, `events.Encounters` in its harness."""

    def __init__(self, steps, seed):
        self.base = enc_base(steps)
        self.thresholds = enc_thresholds(steps)[:-1]
        self.seed = seed
        self.accumulated = 0
        self.idx = 0

    def _roll(self):
        self.seed = next_random(self.seed)
        return self.seed

    def step(self, rate):
        """One step onto a terrain worth `rate`: whether an encounter came."""
        self.accumulated = min(0xFFFF, self.accumulated + rate)
        while (self.idx + 1 < len(ENC_TABLE)
               and self.accumulated >= self.thresholds[self.idx]):
            self.idx += 1
        chance = enc_chance(self.base, self.idx, enc_factor(rate))
        hit = chance is None or self._roll() < chance
        if hit:
            self.accumulated = 0
            self.idx = 0
        return hit

    def choose(self):
        """The troop's draw, the frame after: one more number."""
        self._roll()


def state(sess):
    return {"accumulated": sess.word("ENC_ACC"), "row": sess.byte("ENC_IDX"),
            "random": sess.word("ENC_RNG"), "pending": sess.byte("ENC_ASKS")}


def fight_it_out(sess):
    """The Moth's battle, attacking until it falls, and the map back."""
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    f.play_out()
    f.close()
    assert sess.map_() == QUARRY
    sess.until_control()


def test_rubble_counts_two_and_a_half_times(core):
    sess = boot(core)
    go_to(sess, "Quarry")
    sess.until("control in the quarry", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (QUARRY, START)
    assert sess.party() == [7], sess.party()
    assert (sess.word("ENC_BASE"), sess.word("ENC_ACC"), sess.byte("ENC_IDX")) \
        == (enc_base(STEPS), 0, 0)
    model = Encounters(STEPS, sess.word("ENC_RNG"))

    hits = 0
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
        hit = model.step(rate)
        expected = {"accumulated": model.accumulated, "row": model.idx,
                    "random": model.seed, "pending": int(hit)}
        assert rom == expected, (
            "the step onto x %d, a terrain worth %d, left the ROM at %s and "
            "the model at %s" % (x, rate, rom, expected))
        if hit:
            hits += 1
            model.choose()
            fight_it_out(sess)
            after = state(sess)
            assert after == {"accumulated": 0, "row": 0,
                             "random": model.seed, "pending": 0}, (
                "after the battle on x %d the ROM is at %s, and the model has "
                "drawn the troop: %s" % (x, after, model.seed))
        else:
            sess.run(20)
        assert sess.cell() == (x, START[1]), sess.cell()
        assert not in_battle(sess)
    # With twelve steps and the rubble at 250, an encounter comes up every
    # few steps: the walk has to have gone through some, or it compared
    # only the climb.
    assert hits >= 2, "only %d encounter(s) in the walk" % hits
