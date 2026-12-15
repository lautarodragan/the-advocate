"""`ChangeHP`, `ChangeSP`, the `ChangeCondition` that revives and
`FullHeal`, from a page on the map.

`ChangeHP` that adds shares `OP_HEAL` with `FullHeal`; the one that
subtracts or reads a variable, and `ChangeSP`, are `OP_ACTOR`, which the
characters' systems use in battle. RM2k's are `Game_Battler::ChangeHp`
—it does not raise the fallen, caps at the maximum, and a loss that is
not lethal leaves 1—, `SetSp` —between zero and the maximum— and
`RemoveStates`' `SetHp(1)` for the one whose Death is removed.

The case `change-hp`, from the tester's "Party", lands on the workshop,
map 24, and notes each step in a variable:

    2287  Kael, actor 7 and in no party, 999 off without killing: 1
    2288  and 3 on: 4
    2289  Mira, 999 off, lethal: 0
    2290  and 999 on, which does not raise her: 0
    2291  and her Death removed: 1
    2293  Tobb, a variable at 7 off his maximum
    2294  Kael's SP, 5 off his maximum
    2295  and the variable on, which does not take them past it
    2297  the Hero, the party, 15 off the party: his maximum less 15
    2296  and after `FullHeal` of the party: the maximum

and `FullHeal` of the party heals nobody outside it: Kael stays at 4.
Until 2026-12-04 the Hero had no parameter curves, so his maximum was 1
and he started the game at 0 HP, and the case took nothing off him: see
`the-test-game-s-first-actors-have-no-stats`, in the-advocate-work.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where
it was `test_heal.py`'s `heal-add` and `heal-subtract`.
"""

import battle
import rules
from play import boot, playing

HERO, KAEL, MIRA, TOBB = 1, 7, 8, 9
FEN, NOBODY = 13, 14


def test_change_hp_sp_and_full_heal_are_rm2ks(core):
    sess = playing(core, "change-hp")
    sess.until("the page over", lambda: sess.switch(1401), 600)
    hero_hp = rules.maxima(HERO)[0]
    tobb_hp = rules.maxima(TOBB)[0]
    kael_sp = rules.maxima(KAEL)[1]
    assert kael_sp > 5, "Kael's SP do not reach what the case takes off"
    assert hero_hp > 15, "the Hero's HP do not reach what the case takes off"
    seen = {n: sess.variable(n) for n in (2287, 2288, 2289, 2290, 2291,
                                          2293, 2294, 2295, 2296, 2297)}
    assert seen == {2287: 1, 2288: 4, 2289: 0, 2290: 0, 2291: 1,
                    2293: tobb_hp - 7, 2294: kael_sp - 5, 2295: kael_sp,
                    2296: hero_hp, 2297: hero_hp - 15}, seen
    assert battle.hp(sess, KAEL) == 4, (
        "FullHeal of the party healed Kael, who is not in it: %d"
        % battle.hp(sess, KAEL))
    assert battle.hp(sess, MIRA) == 1


def test_an_actor_without_curves_starts_with_one_hp(core):
    """Fen and Nobody, actors 13 and 14, have no parameter curves: RM2k's
    `GetBaseMaxHp` clamps the missing value to 1, and `Game_Actor` starts
    them full, so with 1 HP. Until 2026-12-15 the reset copied a 0 from
    `actor_hpmax`, where `FullHeal` and the battle already said 1."""
    sess = boot(core)
    seen = {a: battle.hp(sess, a) for a in (FEN, NOBODY)}
    assert seen == {a: rules.maxima(a)[0] for a in (FEN, NOBODY)} == {
        FEN: 1, NOBODY: 1}, seen
