"""The troop pages that change the party, the party's HP and the enemy's.

Each troop page runs on the console with the maps' opcodes, and each
stretch goes through `ba_sync_out` and `ba_sync_in` —see `battle_troop.s`—
so those opcodes see and change the battle's HP. What a page does is exact
—who it takes out and puts in, the HP its `ChangeHP` and `ChangeCondition`
leave—, and the turns around it keep RM2k's books, each hit in its range.

The annex, map 50, the arena's second row: its fighters each call the
Trial, troop 15, a Sentry with five pages, after setting up what one of
them looks at:

    the Caller    Mira knows Call Pell, which turns on 1358: the page takes
                  her out and puts Pell in her slot; and the Trial's turn 0
                  page marks 1359, which the annex's autostart sees on the
                  way back and calls common event 27 —Pell healed and out,
                  Mira back—
    the Ascetic   Life for Strength, 1360: Kael's HP into variable 2602,
                  and with 40 or more Kael dies —a lethal `ChangeHP`— and
                  the Sentry loses 70
    the Hermit    the same with Kael at 30 HP: the page only says so
    the Martyr    Tobb fallen and the Sacrifice, 1361: the party raised —the
                  `ChangeCondition` that takes death off— and Kael killed
    the DJs       the radio, 1362, with one tape or the other: the tape's
                  song, and a number from 1 to 3 that gives Mira the Charm,
                  60 HP or the Band

They were A Blurred Line's, with Lerle's droid, Talan's sacrifices and
Emily's radio on its troops 128 and 178 and test pages, until 2026-11-30.
"""

import pytest

from audio import samples_in_aram, song_index, song_samples
from battle import (Fight, Symbols, check_attacks, fighters_of, hp,
                    message_on_screen, party_of, says, talk, to_the_annex,
                    until_the_battle)
from play import boot
import rules

KAEL, MIRA, TOBB, PELL = 7, 8, 9, 10
CALLER, ASCETIC, HERMIT, MARTYR, DJ_A, DJ_B = 18, 20, 22, 24, 16, 14
TRIAL = 15
CALL_PELL = 61
CHARM, BAND = 17, 18
WITHOUT_HP = ["Kael does not have enough HP to", "give them up this way!"]


def at(core, x):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, x)
    until_the_battle(sess)
    return sess, Fight(sess)


def who(sess):
    """The actors who fight, by slot, or None in an empty one."""
    s = Symbols(sess)

    def byte(k, field):
        return sess.console.ram(s["BA_ONE"] + k * s["BA_BYTES"] + s[field],
                                1)[0]
    return [byte(k, "BA_NUMBER") if byte(k, "BA_FLAGS") & s["BAF_HAS"]
            else None for k in range(s["BA_PARTY_MAX"])]


def hp_of(sess, f, actors, enemies):
    g = sess.symbol("BA_PARTY_MAX")
    return ([f.combatant_hp(k) for k in range(actors)]
            + [f.combatant_hp(g + k) for k in range(enemies)])


def run_turn(sess, f, commands, cap=3000):
    for command in commands:
        f.give_command(command)
    for n in range(cap):
        if f.mode() in ("COMMAND", "END"):
            return
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    raise AssertionError("the turn did not end")


def sentry():
    return rules.troop_enemies(TRIAL)[0]


# --- the summon -----------------------------------------------------------------

def test_the_summon_swaps_mira_for_pell(core):
    """Kael and Tobb defend and Mira calls Pell on turn 1. After her action
    the page takes her out and puts Pell in **her slot**, the first empty
    one, as in RM2k; from turn 2 Pell takes commands with his own HP, and
    every later turn keeps RM2k's books."""
    sess, f = at(core, CALLER)
    f.wait("COMMAND")
    assert who(sess)[:3] == [KAEL, MIRA, TOBB]
    pell_hp = hp(sess, PELL)
    place = sorted(set(rules.actor(MIRA).skills) | {CALL_PELL}).index(
        CALL_PELL)
    first = f.play_turn([("defend",), ("skill", place), ("defend",)])
    # The party appends Pell, as `ChangePartyMembers` does; the battle seats
    # him in Mira's slot.
    assert party_of(sess) == [KAEL, TOBB, PELL]
    assert who(sess)[:3] == [KAEL, PELL, TOBB]
    (summon,) = [a for a in first if a.kind == "SKILL" and a.who == 1]
    hits = {a.i: a.damage for a in first[first.index(summon) + 1:]
            if a.kind == "ATTACK" and a.target == 1 and a.damage}
    assert f.combatant_hp(1) == max(0, pell_hp - sum(hits.values())), (
        "Pell came in with %d HP, took %r, and was left with %d"
        % (pell_hp, hits, f.combatant_hp(1)))
    assert not f.switch(1358), "the page turns its switch off"
    turns = []
    for turn in range(2, 30):
        if f.mode() == "END":
            break
        alive = [k for k in range(3) if f.combatant_hp(k)]
        turns.append(f.play_turn([("attack", 0)] * len(alive)).check())
        assert who(sess)[:3] == [KAEL, PELL, TOBB], "turn %d" % turn
    assert f.mode() == "END"
    check_attacks(turns, fighters_of(
        sess, [rules.actor(KAEL), rules.actor(PELL), rules.actor(TOBB)],
        rules.troop_enemies(TRIAL)))


def test_after_the_battle_mira_rejoins_the_party(core):
    """The Trial's turn 0 page turns 1359 on when the battle opens, and back
    on the annex its autostart calls common event 27: Pell healed and out,
    Mira back at the end, and 1359 off."""
    sess, f = at(core, CALLER)
    f.wait("COMMAND")
    assert f.switch(1359), "the turn 0 page turns on 1359"
    place = sorted(set(rules.actor(MIRA).skills) | {CALL_PELL}).index(
        CALL_PELL)
    run_turn(sess, f, [("defend",), ("skill", place), ("defend",)])
    assert party_of(sess) == [KAEL, TOBB, PELL]
    for _ in range(30):
        if f.mode() == "END":
            break
        alive = [k for k in range(3) if f.combatant_hp(k)]
        run_turn(sess, f, [("attack", 0)] * len(alive))
    assert f.mode() == "END"
    f.close()
    for _ in range(600):
        if not f.switch(1359):
            break
        sess.console.run(1)
    assert not f.switch(1359), "common event 27 turns 1359 off"
    assert party_of(sess) == [KAEL, TOBB, MIRA]
    assert hp(sess, PELL) == rules.actor(PELL).hp_max


# --- Life for Strength and the Sacrifice -----------------------------------------

def test_life_for_strength_kills_kael_and_wounds_the_enemy(core):
    """1360 on: the page runs before the first commands. Kael has 300 HP,
    40 or more, so he dies and the Sentry loses 70; afterwards he takes no
    commands."""
    sess, f = at(core, ASCETIC)
    f.wait("COMMAND")
    assert hp_of(sess, f, 3, 1)[0] == 0
    assert hp_of(sess, f, 3, 1)[3] == sentry().hp_max - 70
    assert not f.switch(1360)
    turn = f.play_turn([("defend",), ("defend",)]).check()
    assert all(a.who != 0 for a in turn if a.kind == "ATTACK"), (
        "Kael, dead, acted: %r" % turn)


def test_life_for_strength_without_hp_does_nothing(core):
    """With Kael at 30 the variable does not reach 40, and the page only
    says so: nobody loses HP."""
    sess, f = at(core, HERMIT)
    f.wait("PAGE")
    for _ in range(60):
        if f.word(sess.symbol("BA_PAGE_MSG")) != 0xFFFF:
            break
        sess.console.run(1)
    says([message_on_screen(sess, f)], [WITHOUT_HP], 4, whole=False)
    assert f.combatant_hp(0) == 30
    g = sess.symbol("BA_PARTY_MAX")
    assert f.combatant_hp(g) == sentry().hp_max


def test_the_sacrifice_revives_the_party_and_kills_kael(core):
    """Tobb arrives fallen and 1361 on: the page raises the party —Tobb at
    1 HP— and kills Kael. The battle goes on with Mira and Tobb."""
    sess, f = at(core, MARTYR)
    f.wait("COMMAND")
    kael, mira, tobb, enemy = hp_of(sess, f, 3, 1)
    assert (kael, tobb, enemy) == (0, 1, sentry().hp_max)
    assert mira == rules.actor(MIRA).hp_max
    f.play_turn([("defend",), ("defend",)]).check()


# --- the radio --------------------------------------------------------------------

def seed_for(which):
    """A seed of the map's randomness with which the page's 1-to-3
    `ControlVars` gives `which`: the xorshift of `random_next` and the
    remainder of the division by 3 that OP_VAR does. If this arithmetic were
    not the ROM's, the variable read afterwards says so."""
    for seed in range(1, 0x10000):
        x = seed
        x ^= (x << 7) & 0xFFFF
        x ^= x >> 9
        x ^= (x << 8) & 0xFFFF
        if 1 + x % 3 == which:
            return seed
    raise AssertionError("no seed gives %d" % which)


def equipment(sess, actor):
    """Actor `actor`'s five equipped items, from far RAM."""
    raw = sess.console.ram(sess._ram("FAR_EQUIPMENT") + 10 * actor, 10)
    return [raw[2 * k] | raw[2 * k + 1] << 8 for k in range(5)]


RADIO = {1: CHARM, 2: None, 3: BAND}


@pytest.mark.parametrize("which", sorted(RADIO))
def test_the_radio_equips_mira_or_heals_her(core, which):
    """The radio's page runs when the battle opens: a number from 1 to 3
    into variable 2603 and, by it, the Charm or the Band on Mira, or 60 HP.
    The DJ leaves her 100 short so a heal shows. The seed is written as the
    battle opens to go down each path."""
    sess = boot(core)
    to_the_annex(sess)
    before = equipment(sess, MIRA)
    # The battle opens on the DJ's page, and the radio's page runs as it
    # opens: the seed goes in as the DJ is talked to.
    talk(sess, DJ_A)
    seed = seed_for(which)
    sess.console.write_ram(sess._ram("FAR_RANDOM"),
                           bytes([seed & 0xFF, seed >> 8]))
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("PAGE")
    assert sess.variable(2603) == which
    for n in range(600):
        if f.mode() == "COMMAND":
            break
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    assert f.mode() == "COMMAND"
    maximum = rules.actor(MIRA).hp_max
    reduced = maximum - 100
    item = RADIO[which]
    if item is None:
        assert f.combatant_hp(1) == min(maximum, reduced + 60)
        assert equipment(sess, MIRA) == before
        return
    assert f.combatant_hp(1) == reduced
    assert equipment(sess, MIRA) == before[:4] + [item]


TAPES = {DJ_A: "Estro4-2", DJ_B: "Estro5-1"}


@pytest.mark.parametrize("dj", sorted(TAPES))
def test_the_radio_plays_the_tapes_song(core, dj):
    """The radio's `PlayBGM`: with the tape in, as soon as the page runs its
    song sounds, with its samples in ARAM —each goes apart in the battle's
    package, uploaded alone with the package's effects—."""
    sess, f = at(core, dj)
    song = song_index(sess, TAPES[dj])
    f.wait("PAGE")
    for _ in range(600):
        if sess.word("song_current") == song:
            break
        sess.console.run(1)
    assert sess.word("song_current") == song, (
        "the radio had to play %s, and song %d plays"
        % (TAPES[dj], sess.word("song_current")))
    assert not sess.byte("music_off"), "the radio's song is silent"
    assert song_samples(sess, song), "the song uses no sample"
    missing = set()
    for _ in range(600):
        missing = set(song_samples(sess, song)) - samples_in_aram(sess)
        if not missing:
            break
        sess.console.run(1)
    assert not missing, (
        "the radio's song plays and the samples %s are missing from ARAM"
        % sorted(missing))
