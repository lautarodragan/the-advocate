"""The troop pages that look at the turn and the HP, and the hidden enemies.

Three of the arena's battles:

* **the Hive** (troop 12, the Beekeeper's, Tobb alone): the Queen starts
  alone, with her two guards hidden, and calls them with two pages **on
  enemy 0's HP** —60 % and 30 %— that do `ShowHiddenMonster`. It is played
  turn by turn, and each guard has to show up exactly when the ROM's own
  Queen has crossed its page's percentage —easyrpg's `100 * hp / max_hp`
  against the page's bounds—, every action keeping RM2k's books and every
  hit inside its range. "Asleep", the Beekeeper turns both pages' switches
  on first, so the guards never come: a hidden one is no target, and
  killing the Queen wins with her experience and gold alone.
* **the Skiff** (troop 13, the Skipper's): a **turn 1** page with a
  `PlaySound`, a two-second `ShakeScreen` and a box longer than the battle
  window's cells.
* **the Statues** (troop 14, the Sculptor's, Kael and Mira): a turn page
  **with a multiple** —base 1, every 3— and Kael's HP at half or more, and
  another at 30 % or less, which never comes: the Statues only defend.

**What is expected comes out of the database**: the conditions and the
messages of each page, with a walk that shares nothing with the compiler.

It was A Blurred Line's, at its Rat King, its agents' liftoff and the
Lazer Teeth, with HP written to RAM every frame, until 2026-11-30.
"""

import json
import os

from battle import (Fight, Symbols, Turn, check_attacks, exp_and_level,
                    fighters_of, in_the_rom, in_the_wram, lines,
                    message_on_screen, pages, says, says_pages, talk,
                    to_the_arena, until_the_battle, victory_lines)
from play import boot, choose, playing
from rm2k_snes_harness import engine
import rules

KAEL, MIRA, TOBB = 7, 8, 9
BEEKEEPER, SKIPPER, SCULPTOR = 1, 2, 27
HIVE, SKIFF, STATUES = 12, 13, 14
S_FIRST, S_SECOND = 1356, 1357
LINES = 4


def troop_pages(troop):
    return rules.section("troops")[troop]["pages"]


def what_it_says(page):
    messages = []
    for cmd in page["event_commands"]:
        if cmd["code"] == "ShowMessage":
            messages.append([cmd["string"]])
        elif cmd["code"] == "ShowMessage_2" and messages:
            messages[-1].append(cmd["string"])
    return messages


def flags(sess, k):
    s = Symbols(sess)
    return sess.console.ram(s["BA_ONE"] + k * s["BA_BYTES"] + s["BA_FLAGS"],
                            1)[0]


def hidden_in_the_rom(sess, how_many):
    g = sess.symbol("BA_PARTY_MAX")
    return [bool(flags(sess, g + k) & sess.symbol("BAF_HIDDEN"))
            for k in range(how_many)]


def drawn(sess):
    return sess.console.ram(Symbols(sess)["SCN_VIS"], 1)[0]


def painted(sess):
    """How many bytes of the composed scene differ from the clean
    background: what the drawn battlers cover, in the pixels."""
    s = Symbols(sess)
    clean = sess.console.ram(s["SCN_CLEAN"] & 0x1FFFF, 0x8000)
    scene = sess.console.ram(s["SCN_SCENE"] & 0x1FFFF, 0x8000)
    return sum(1 for a, b in zip(clean, scene) if a != b)


def counting_turn(sess, f, commands, cap=3000):
    """The commands and the turn until it asks for commands again or ends:
    each page message that came out and the `BA_TURN` it came out on."""
    for command in commands:
        f.give_command(command)
    seen, before = [], 0xFFFF
    for n in range(cap):
        if f.mode() in ("COMMAND", "END"):
            return seen
        msg = f.word(sess.symbol("BA_PAGE_MSG"))
        if f.mode() == "PAGE" and msg != 0xFFFF and msg != before:
            seen.append((message_on_screen(sess, f),
                         f.word(sess.symbol("BA_TURN"))))
        before = msg if f.mode() == "PAGE" else 0xFFFF
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    raise AssertionError("the turn did not end")


def turn_with_pages(sess, f, commands, cap=3000):
    before = f.hps()
    for command in commands:
        f.give_command(command)
    acts, said, start, last = [], [], list(before), 0xFFFF
    for _ in range(cap):
        mode = f.mode()
        if mode in ("COMMAND", "END"):
            return Turn(acts, start).check(), said
        if mode == "MESSAGE":
            acts.append(f.act(before))
            before = acts[-1].hp
        msg = f.word(sess.symbol("BA_PAGE_MSG"))
        if mode == "PAGE" and msg != 0xFFFF and msg != last:
            said.append(message_on_screen(sess, f))
        last = msg if mode == "PAGE" else 0xFFFF
        f.play_frames()
    raise AssertionError("the turn did not end")


def hp_condition_holds(condition, hp, hp_max):
    percent = 100 * hp // hp_max
    return condition["enemy_hp_min"] <= percent <= condition["enemy_hp_max"]


def at(core, x, option=None):
    sess = boot(core)
    to_the_arena(sess)
    talk(sess, x)
    if option is not None:
        choose(sess, option)
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def test_the_troops_are_what_they_say():
    hive = rules.section("troops")[HIVE]
    assert [m["invisible"] for m in sorted(hive["members"],
                                           key=lambda m: m["id"])] == [
        False, True, True]
    calling = troop_pages(HIVE)
    assert [(p["condition"]["enemy_id"], p["condition"]["enemy_hp_max"])
            for p in calling] == [(0, 60), (0, 30)]
    # `CheckTurns(turn, base, multiple)` is called with `turn_b` as the
    # base: the Skiff's is turn 1 only, the Statues' 1 and every 3.
    liftoff = troop_pages(SKIFF)[0]["condition"]
    assert (liftoff["turn_b"], liftoff["turn_a"]) == (1, 0)
    taunt = troop_pages(STATUES)[0]["condition"]
    assert (taunt["turn_b"], taunt["turn_a"]) == (1, 3)
    assert taunt["actor_id"] == KAEL


# --- the Hive -----------------------------------------------------------------

def test_the_queen_starts_alone_and_calls_her_guards(core):
    """Tobb against the Queen, always hitting the first one alive. After
    each turn a guard is out exactly when the Queen's HP, as the ROM has
    them, have reached its page's percentage; every action keeps RM2k's
    books and every hit is in its range; and the scene draws those who are
    in the battle and nobody else. Both guards have to show up, on
    different turns, each with its message."""
    calling = troop_pages(HIVE)
    said_by_them = [what_it_says(p)[0] for p in calling]
    sess, f = at(core, BEEKEEPER, 0)
    g = sess.symbol("BA_PARTY_MAX")
    enemies = rules.troop_enemies(HIVE)
    fighters = fighters_of(
        sess, [rules.actor(TOBB, level=exp_and_level(sess, TOBB)[1])],
        enemies)
    assert hidden_in_the_rom(sess, 3) == [False, True, True]
    sess.console.run(4)
    assert drawn(sess) == 0b001, "at the start only the Queen is drawn"
    painted_by_turn = {0: painted(sess)}
    appeared, said, reached = {}, [], [False, False]
    for turn in range(1, 30):
        if f.mode() == "END":
            break
        played, messages = turn_with_pages(sess, f, [("attack", 0)])
        said += messages
        check_attacks([played], fighters)
        queen_hp = f.combatant_hp(g)
        for n, page in enumerate(calling):
            reached[n] = reached[n] or hp_condition_holds(
                page["condition"], queen_hp, enemies[0].hp_max)
        hidden = hidden_in_the_rom(sess, 3)
        assert hidden == [False, not reached[0], not reached[1]], (
            "turn %d: the Queen at %d of %d and hidden %r on the console"
            % (turn, queen_hp, enemies[0].hp_max, hidden))
        for k in (1, 2):
            if not hidden[k]:
                appeared.setdefault(k, turn)
        sess.console.run(30)      # what it takes for a battler to upload
        painted_by_turn[turn] = painted(sess)
        alive = sum(1 << k for k in range(3)
                    if not hidden[k] and f.combatant_hp(g + k) > 0)
        if f.mode() != "END":
            assert drawn(sess) == alive, (
                "turn %d: the scene draws $%02X and in the battle there are "
                "$%02X" % (turn, drawn(sess), alive))
        if appeared.keys() == {1, 2}:
            break
    assert set(appeared) == {1, 2}, (
        "both guards had to show up, and %r showed up" % appeared)
    assert appeared[1] < appeared[2]
    assert (painted_by_turn[0] < painted_by_turn[appeared[1]]
            < painted_by_turn[appeared[2]]), painted_by_turn
    says(said, said_by_them, LINES)


def test_a_hidden_one_is_no_target_and_does_not_count_for_winning(core):
    """Asleep: the target cursor does not go past the Queen, killing her
    wins, and the victory gives her experience and gold alone —`GetExp`
    and `GetMoney` add up the dead—."""
    sess, f = at(core, BEEKEEPER, 1)
    assert f.switch(S_FIRST) and f.switch(S_SECOND)
    for _ in range(5):
        f.play_frames("up")
    f.play_frames()
    f.wait("TARGET")
    first = f.byte("BA_TARGET")
    for _ in range(3):
        f.play_frames("down")
        assert f.byte("BA_TARGET") == first, \
            "the target cursor reached a hidden guard"
    f.play_frames("b")
    f.wait("COMMAND")
    for _ in range(40):
        if f.mode() == "END":
            break
        counting_turn(sess, f, [("attack", 0)])
    assert f.mode() == "END"
    assert f.byte("BA_RESULT") == engine.VICTORY
    assert hidden_in_the_rom(sess, 3) == [False, True, True]
    queen = rules.troop_enemies(HIVE)[0]
    says_pages(pages(sess, f), [victory_lines(queen.exp, queen.gold)],
               whole=False)


# --- the Skiff ----------------------------------------------------------------

def liftoff_page():
    return troop_pages(SKIFF)[0]


def test_the_liftoff_comes_out_on_turn_one_with_its_shake(core):
    """It does not run at the start; it runs as soon as the first turn's
    commands are given —before the first action—, shakes the scene before
    the message, and does not come back on turn 2."""
    sess, f = at(core, SKIPPER)
    # No page on turn 0: the battle asks for commands. `BA_PAGE_MSG` is
    # only written when a page starts, so it is read in PAGE mode alone.
    assert f.mode() == "COMMAND"
    f.give_command(("defend",))
    f.give_command(("defend",))
    f.give_command(("defend",))
    shook = False
    for _ in range(400):
        if f.mode() == "PAGE" and \
                f.word(sess.symbol("BA_PAGE_MSG")) != 0xFFFF:
            break
        if sess.word("shake_remain"):
            shook = True
        sess.console.run(1)
    assert shook, "the page's ShakeScreen did not shake"
    assert f.mode() == "PAGE"
    assert f.word(sess.symbol("BA_TURN")) == 1
    s = Symbols(sess)
    assert f.combatant_hp(0) == f.word(s["BA_ONE"] + s["BA_HPMAX"]), \
        "the page runs before the first action: nobody hit Kael"
    says([message_on_screen(sess, f)], [what_it_says(liftoff_page())[0]],
         LINES, whole=False)
    for n in range(3000):
        if f.mode() in ("COMMAND", "END"):
            break
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    assert f.mode() == "COMMAND"
    assert counting_turn(sess, f, [("defend",)] * 3) == []


def test_the_liftoff_reads_whole(core):
    """The box's line is longer than the window's cells: what is read on
    the screen, with the speaker on top of each box, has to be the whole
    text of the database."""
    liftoff = what_it_says(liftoff_page())[0]
    speaker, body = liftoff[0], liftoff[1:]
    assert max(len(r) for r in body) > engine.BA_PAGE_MSG_WIDTH, \
        "the case stopped overflowing the window"
    sess, f = at(core, SKIPPER)
    for _ in range(3):
        f.give_command(("defend",))
    g = engine
    boxes, before = [], 0xFFFF
    for n in range(3000):
        if f.mode() in ("COMMAND", "END"):
            break
        msg = f.word(sess.symbol("BA_PAGE_MSG"))
        if f.mode() == "PAGE" and msg != 0xFFFF and msg != before:
            sess.console.hold()
            sess.console.run(2)
            boxes.append([r[g.BA_PAGE_MSG_COL:] for r in lines(
                sess, g.BA_PAGE_MSG_ROW0, LINES)])
        before = msg if f.mode() == "PAGE" else 0xFFFF
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    assert boxes, "the liftoff page showed nothing"
    assert all(b[0] == speaker for b in boxes), boxes
    read = " ".join(" ".join(b[1:]) for b in boxes).split()
    assert read == " ".join(body).split(), (
        "on the screen %r was read and the database says %r" % (boxes, body))


def _voices(sess):
    voices = []
    for frames, new in (("SE_FRAMES", "SE_NEW"), ("SE2_FRAMES", "SE2_NEW")):
        c = sess.console.ram(in_the_wram(sess.symbol(frames)), 2)
        n = sess.console.ram(in_the_wram(sess.symbol(new)), 1)
        voices.append((c[0] | (c[1] << 8), n[0]))
    return voices


def test_the_liftoff_plays_its_sound_effect(core):
    """The liftoff's `PlaySound` sounds on turn 1, before the message: a
    voice starts with the sample and the frames of its row of
    `sound_table`, looked up through `effects.json`. That it is in the
    battle's package is the project file's `troop_effects_in_package`."""
    p = [c for c in liftoff_page()["event_commands"] if c["code"] == "PlaySound"][0]
    sess, f = at(core, SKIPPER)
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as fl:
        sounds = [tuple(x) for x in json.load(fl)["sounds"]]
    row_at = sounds.index((p["string"], p["parameters"][0],
                           p["parameters"][1], p["parameters"][2]))
    with open(sess.cartridge.rom, "rb") as rom_file:
        rom = rom_file.read()
    row = rom[in_the_rom(sess.symbol("sound_table")) + 7 * row_at:][:7]
    sample, length = row[0], row[5] | (row[6] << 8)
    started = []
    before = _voices(sess)

    def look():
        nonlocal before
        now = _voices(sess)
        started.extend((m1, c1) for (c0, _), (c1, m1) in zip(before, now)
                       if c1 > c0)
        before = now

    for _ in range(3):
        f.give_command(("defend",))
        look()
    for _ in range(400):
        if f.mode() == "PAGE" and \
                f.word(sess.symbol("BA_PAGE_MSG")) != 0xFFFF:
            break
        sess.console.run(1)
        look()
    assert f.mode() == "PAGE", "the liftoff page never got to speak"
    assert any(m == sample and length // 2 < c <= length
               for m, c in started), (
        "the liftoff page asks for %s (sample %d, %d frames) and before its "
        "message %s started" % (p["string"], sample, length, started))


# --- the Statues ----------------------------------------------------------------

def test_the_taunt_comes_back_every_three_turns(core):
    """Kael and Mira defending against Statues that only defend, so Kael's
    HP stay full: the taunt —turn base 1, every 3, Kael at 50 % or more—
    comes out on turns 1 and 4 and not on 2, 3 or 5; the one at 30 % or
    less, never."""
    first = troop_pages(STATUES)[0]
    sess, f = at(core, SCULPTOR)
    came_out = {}
    for turn in range(1, 6):
        seen = counting_turn(sess, f, [("defend",), ("defend",)])
        came_out[turn] = [m for m, t in seen]
        assert all(t == turn for _m, t in seen)
        assert f.mode() == "COMMAND"
    assert [t for t in came_out if came_out[t]] == [1, 4], came_out
    for t in (1, 4):
        says(came_out[t], what_it_says(first), LINES)


# --- the Gauge --------------------------------------------------------------------

GAUGE = 26
# The variables its turn-0 page writes: the Imp's eight numbers, and one
# set to 77 and then read from a place with no enemy.
FIRST_READ, NOBODY_READ = 2191, 2199


def test_a_troop_page_reads_an_enemy_s_numbers(core):
    """`ControlVariables::Enemy`: the case `enemy-numbers` fights the Gauge,
    a Wasp and an Imp, whose turn-0 page reads the Imp's —place 1— HP, SP,
    their maximums, attack, defense, spirit and agility into 2191 to 2198,
    which have to be the database's, the battle having touched nothing yet;
    and 2199, set to 77 first, from place 5, where there is no enemy: 0, as
    easyrpg answers a bad index. Until 2026-12-15 the page did not
    compile."""
    imp = rules.troop_enemies(GAUGE)[1]
    expected = [imp["max_hp"], imp["max_sp"], imp["max_hp"], imp["max_sp"],
                imp["attack"], imp["defense"], imp["spirit"], imp["agility"]]
    assert len(set(expected)) > 4, "the Imp's numbers have to tell them apart"
    sess = playing(core, "enemy-numbers")
    until_the_battle(sess)
    Fight(sess).wait("COMMAND")
    read = [sess.variable(FIRST_READ + k) for k in range(8)]
    assert read == expected, (read, expected)
    assert sess.variable(NOBODY_READ) == 0
