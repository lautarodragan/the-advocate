"""A weapon past the cartridge's 255th item, worn in battle.

Until 2026-10-15 the cartridge's item tables were indexed with a byte: the
converter left out the items past the 255th. The battle reads a weapon's
attack points, its attribute, its critical bonus and its SP cost by its
place `k` in those tables.

The arena's Armorer leaves Kael alone, puts the Steel Gauntlet on him
through a real `ChangeEquipment` —item 301, past the camp's junk, two-handed,
+40 attack, Ray, a critical bonus and an SP cost—, and calls the Golem,
weak to Ray. Kael attacks every turn: his slot is RM2k's with the gauntlet
—attack, critical—, the SP his attacks cost are the gauntlet's exactly,
and each hit is inside the range of his attack with it, through Ray, which
one hit tells apart from the bare one.

It was A Blurred Line's, with Emily's gloves, item 413, on its troop 114
and a test page, until 2026-11-30.
"""

from battle import (Fight, Symbols, check_attacks, check_turns, fight,
                    fighters_of, in_the_rom)
from play import boot
import rules

KAEL = 7
ARMORER = 31
GAUNTLET = 301
GOLEM_TROOP = 7
RAY = 3


def place(sess, number):
    """The item's place in the cartridge's tables, from `item_k`."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(sess.symbol("item_k")) + 2 * number
    return rom[at] | (rom[at + 1] << 8)


def at_the_armorer(core):
    sess = boot(core)
    fight(sess, ARMORER)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def test_the_gauntlet_is_past_255(core):
    sess, f = at_the_armorer(core)
    k = place(sess, GAUNTLET)
    assert 255 <= k != 0xFFFF, "the gauntlet is at %d in this cartridge" % k


def test_he_hits_as_rm2k_says_with_the_gauntlet(core):
    kael = rules.actor(KAEL, equipment=[GAUNTLET, 0, 0, 0, 0])
    bare = rules.actor(KAEL, equipment=[0, 0, 0, 0, 0])
    golem = rules.troop_enemies(GOLEM_TROOP)[0]
    ranks = rules.section("enemies")[golem.number]["attribute_ranks"]
    rate = rules.attribute_rate(RAY, ranks)
    assert rules.attack_range(bare, golem)[1] < \
        rules.attack_range(kael, golem, rate)[0], (
            "the case wants the gauntlet's hit apart from the bare one")
    sess, f = at_the_armorer(core)
    assert f.slot(0, "BA_ATK") == kael.attack
    crit = sess.console.ram(Symbols(sess)["BA_ONE"]
                            + Symbols(sess)["BA_CRIT"], 1)[0]
    assert crit == kael.critical, "Kael's critical: %d" % crit
    turns = []
    for _ in range(12):
        if f.mode() == "END":
            break
        turns.append(f.play_turn([("attack", 0)]))
    check_turns(turns)
    hits = check_attacks(turns, fighters_of(sess, [kael], [golem]),
                         lambda who, target: rate if who == 0 else 100)
    assert [a for a, _ in hits if a.who == 0], "Kael never hit"
    attacks = len([a for t in turns for a in t.attacks(by_party=True)])
    assert f.combatant_sp(0) == kael.sp_max - kael.weapon_sp * attacks, (
        "Kael's SP after %d attacks with the gauntlet's %d"
        % (attacks, kael.weapon_sp))
