"""What a normal attack did, written under its attacking line.

RM2k's 2000 battle follows `<who><attacking>` with the result on the
target, as easyrpg's `Scene_Battle_Rpg2k` does it: a hit is
`ProcessBattleActionDamage`, which writes `<target> <n><enemy_damaged>`
—`GetDamagedMessage`— or, when it did nothing, `<target><enemy_undamaged>`
—`GetUndamagedMessage`—; a miss is `ProcessBattleActionFailure`, which
writes `<target><dodge>` —`GetPhysicalFailureMessage`—. Until 2026-11-28 the
console wrote the undamaged line for a miss and `<target> 0 damage.` for a
hit of zero.

**The lines are RM2k's**, put together here with the database's terms as
`game_message_terms.cpp` does, and compared with the console's rows; what
happened —a miss, a hit and for how much— is read from the ROM's own
record of the action (`battle.Act`).

Two places at the arena: the Sentry, whose attacks and the team's miss now
and then, found by trying seeds (`battle.until_it_happens`); and the
Mason's Bulwark, whose defense no attack of the team gets through.

It was A Blurred Line's, at its droid with the droid's defense written to
RAM, until 2026-11-30.
"""

from battle import Fight, Symbols, fight, until_it_happens, wrap
from play import boot
import rules

KAEL, MIRA, TOBB = 7, 8, 9
TEAM = (KAEL, MIRA, TOBB)
SENTRY, MASON = 18, 9
SENTRY_TROOP, BULWARK_TROOP = 4, 9
# How long a result message is left alone before reading it: it is drawn
# in one go, and stays `BA_MSG_FRAMES` (120) unless A is pressed.
SETTLE = 20


def term(name):
    return rules.terms()[name]


def names(sess, troop):
    """`{place: name}`: the team from place 0 and the troop's enemy at
    `BA_PARTY_MAX`, as the battle seats them."""
    out = {k: rules.actor(a).name for k, a in enumerate(TEAM)}
    out[Symbols(sess)["BA_PARTY_MAX"]] = rules.troop_enemies(troop)[0].name
    return out


def attack_message(sess, troop, act):
    """The rows RM2k writes for `act`: `<who><attacking>` and its result."""
    name = names(sess, troop)
    side = "enemy" if act.target >= Symbols(sess)["BA_PARTY_MAX"] else "actor"
    target = name[act.target]
    if act.damage is None:
        result = target + term("dodge")
    elif act.damage == 0:
        result = target + term(side + "_undamaged")
    else:
        result = "%s %d%s" % (target, act.damage, term(side + "_damaged"))
    rows = wrap(name[act.who] + term("attacking")) + wrap(result)
    return [r.strip() for r in rows if r.strip()]


def attack_messages(f, limit=4000):
    """A turn of every living actor attacking: each attack message the
    console showed, as `(act, rows)`, its rows without the empty ones."""
    sess, s = f.sess, f.s
    attack = s["BA_MSG_ATTACK"]
    seen = []
    alive = [k for k in range(s["BA_PARTY_MAX"])
             if k < f.byte("BA_NACTORS") and f.combatant_hp(k)]
    before = f.hps()
    for _ in alive:
        f.give_command(("attack", 0))
    shown = None
    for _ in range(limit):
        mode = f.mode()
        if mode in ("COMMAND", "END"):
            return seen
        which = None
        if mode == "MESSAGE" and f.byte("BA_MTYPE") == attack:
            which = (f.byte("BA_I"), f.byte("BA_MWHO"))
        if which is not None and which != shown:
            shown = which
            sess.console.hold()
            sess.console.run(SETTLE)
            act = f.act(before)
            seen.append((act, [r.strip() for r in f.message_rows()
                               if r.strip()]))
            before = act.hp
        f.play_frames()
    raise AssertionError("the turn did not end")


def held_to_rm2k(core, x, troop, happened):
    sess = boot(core)
    fight(sess, x)
    f = Fight(sess)
    f.wait("COMMAND")
    seen, seed = until_it_happens(sess, lambda: attack_messages(f), happened)
    for act, rows in seen:
        assert rows == attack_message(sess, troop, act), (
            "seed %d: the console wrote %r for %r, and RM2k %r"
            % (seed, rows, act, attack_message(sess, troop, act)))


def test_a_missed_attack_says_the_target_dodged(core):
    """A normal attack that misses, the team's or the Sentry's: the line
    under `<who> attacks!` is `<target> dodges!`, the `dodge` term, and not
    the undamaged one. Every other attack's message of that turn is held to
    RM2k's lines too."""
    held_to_rm2k(core, SENTRY, SENTRY_TROOP,
                 lambda seen: [a for a, _ in seen if a.damage is None])


def test_a_hit_of_zero_says_the_target_took_no_damage(core):
    """A normal attack that lands and does nothing —`atk / 2 - def / 4`
    below zero against the Bulwark's 999—: the line is
    `<target><enemy_undamaged>`, as `GetUndamagedMessage`, and not
    `<target> 0 damage.`."""
    bulwark = rules.troop_enemies(BULWARK_TROOP)[0]
    for a in TEAM:
        assert rules.attack_base(rules.actor(a), bulwark) == 0, a
    held_to_rm2k(core, MASON, BULWARK_TROOP,
                 lambda seen: [a for a, _ in seen
                               if a.damage == 0 and a.by_party])
