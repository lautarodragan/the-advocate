"""A game's 257th variable, the party's size and `ChangeParameters`: what
Vampires Dawn's summons and its common events 48 and 49 need, which did
not compile until 2026-12-07. See
`tasks/vampires-dawn-summons-dont-compile.md` and
`tasks/variables-are-capped-at-256-slots.md` in the tasks repository.

The case `variables-past-the-byte` sets 150 variables, 3500 to 3649, one
`ControlVars` each, in common event 505: on the meadow's board they took a
kilobyte of the 19,968 bytes its bytecode has in WRAM, and it was 18 short
of them —a range does not compile, and the converter gives a
slot only to the variables a command or a page names—, so the test game
names more than 256 and the last ones' slots do not fit in a byte —they
were one until then—, and reads:

    3649 plus one is 8, past the byte                   switch 1981
    3600 copied from 3649 equals it, variable against
        variable                                        switch 1982
    the party's size, "other" 2, is the Hero alone      switch 1983
    the party's agility up by variable 3646's 40: the
        Hero's agility is 40 more than before           switch 1984
    the Hero's maximum HP down by 5000, a constant: it
        stops at 1, RM2k's floor                        switch 1985
    and his HP, capped at the new maximum, equals it    switch 1986

The agility is read before and after, so the number does not depend on
his curves. The maximum HP is 1 because the modifier stops at -999, as
RM2k's `hp_mod` does, and the actor's maximum at 1 —`GetMaxHp`—; and the
HP follow it down because `SetBaseMaxHp` ends with `SetHp`, which caps
them.

Red before the change by construction: the case does not compile
—ControlVars' "other" 2 and ChangeParameters were unknown, and the slots
past the byte had none—, so none of its switches turns on.
"""

from play import playing

CASE = "variables-past-the-byte"
EXPECTED = {
    1981: "variable 3649, past the byte's slots, did not read back 8",
    1982: "variable 3600 copied from 3649 does not equal it",
    1983: "the party's size is not 1",
    1984: "the party's agility did not go up by variable 3646's 40",
    1985: "the Hero's maximum HP down by 5000 is not 1",
    1986: "the Hero's HP were not capped at his new maximum",
}


def test_variables_past_the_byte_and_parameters(core):
    sess = playing(core, CASE)
    for _ in range(30):
        sess.advance()
    wrong = [why for switch, why in EXPECTED.items() if not sess.switch(switch)]
    assert not wrong, "; ".join(wrong)
