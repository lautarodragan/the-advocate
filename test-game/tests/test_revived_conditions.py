"""An actor that falls in battle loses its conditions there, and gets up
with none.

In RPG Maker 2000 falling is `AddState(kDeathID)` —easyrpg-player's
`Game_Battler::ChangeHp`, when the HP reach zero—, and `State::Add` drops
every condition ten points of priority below death's: a fallen actor holds
nothing else, so one raised later in the same battle gets up clean. Until
2026-11-29 the console's battle did not purge at the fall: the party's
purge ran only when the battle ended (`act_st_battle_end`), so the fallen
kept their places in `ba_states` and a Phoenix got them up still poisoned.
Now `ba_st_fallen` purges where a hit, a damaging skill or a skill's death
leaves an actor at zero HP. See the task
`a-revived-actor-keeps-its-conditions-in-battle`, in the-advocate-work.

The case, from the tester's "Battle": Ivo and Una alone in the party, Ivo
poisoned —Poison, priority 50, which death's 100 purges— and at 5 of his
50 HP, a Phoenix to raise him with all of them, and the Thorn, whose only
action is Sting, 30 HP on the whole party. Turn 1 both defend: the Sting
fells Ivo and Una, at 600, stands. Turn 2 Una gives Ivo the Phoenix. Both
checks were seen red before the fix: Ivo fallen still held [2], and raised
still held [2].
"""

from battle import Fight
from play import playing

IVO, UNA = 0, 1                 # their places in the battle, as in the party
POISON = 2
PHOENIX = 4


def mode(sess):
    """The battle's mode, by its `BA_M_*` name without the prefix."""
    value = sess.byte("BA_MODE")
    for name, number in sess.cartridge.symbols.items():
        if name.startswith("BA_M_") and number == value:
            return name[len("BA_M_"):]
    return value


def until_mode(sess, name, limit=1200):
    for _ in range(limit):
        if mode(sess) == name:
            return
        sess.console.run(1)
    raise AssertionError("the battle did not reach %s: it is in %s"
                         % (name, mode(sess)))


def hp(sess, k):
    """Combatant `k`'s HP in battle."""
    at = sess._ram("BA_ONE") + k * sess.symbol("BA_BYTES") + sess.symbol("BA_HP")
    low, high = sess.console.ram(at, 2)
    return low | (high << 8)


def places(sess, k):
    """The conditions combatant `k` holds in battle, from its places."""
    raw = sess.console.ram(sess._ram("ba_states") + 8 * k, 8)
    return [raw[i] for i in range(0, 8, 2) if raw[i]]


def command(sess, which):
    """The command `BA_COMMAND_<which>` for the actor whose turn it is to
    choose: the cursor all the way up first, then down to it, and A."""
    until_mode(sess, "COMMAND")
    for _ in range(5):
        sess.choose("up")
    for _ in range(sess.symbol("BA_COMMAND_" + which)):
        sess.choose("down")
    assert sess.byte("BA_COMMAND") == sess.symbol("BA_COMMAND_" + which)
    sess.choose("a")


def through_the_turn(sess, limit=1200):
    """A on every message until the next turn's commands."""
    for _ in range(limit):
        if mode(sess) in ("COMMAND", "END"):
            return
        sess.choose("a")
    raise AssertionError("the turn did not end: the battle is in %s"
                         % mode(sess))


def test_a_fallen_actor_holds_nothing_and_gets_up_clean(core):
    sess = playing(core, "revived-conditions")
    until_mode(sess, "COMMAND")
    assert places(sess, IVO) == [POISON], places(sess, IVO)
    assert hp(sess, IVO) == 5, hp(sess, IVO)
    command(sess, "DEFEND")                   # Ivo
    command(sess, "DEFEND")                   # Una
    through_the_turn(sess)
    assert mode(sess) == "COMMAND"
    assert hp(sess, IVO) == 0, "the Sting did not fell Ivo: %d HP" % hp(sess, IVO)
    assert hp(sess, UNA) > 0
    assert places(sess, IVO) == [], (
        "fallen, Ivo still holds %r: death purges what is ten below it"
        % places(sess, IVO))
    # Una, the only one standing: the Phoenix —the first of her items she
    # can use— on Ivo, the first row.
    command(sess, "USE")
    until_mode(sess, "ITEM")
    assert sess.byte("BA_ITEM_SEL") == 0
    for _ in range(Fight(sess).item_place(PHOENIX)):
        sess.choose("right")
    sess.choose("a")
    until_mode(sess, "ACTOR")
    sess.choose("a")
    through_the_turn(sess)
    assert hp(sess, IVO) > 0, "the Phoenix did not raise Ivo"
    assert places(sess, IVO) == [], (
        "raised, Ivo holds %r" % places(sess, IVO))
