"""The console's battle, driven from outside: what the battle tests share.

The battle runs its own loop and the game's clock does not run while it
lasts, so everything in here goes in hardware frames, not ticks. It was A
Blurred Line's `tests/harness/battle.py`, in the ports, until its battle
tests moved here on 2026-11-29; what came along is what any game's battle
needs, and A Blurred Line's droid and party stayed there.

A battle is started the way a player starts one: talking to a fighter in
the arena —`fight`—, or walking the arena's field or the strip, whose
steps bring one on their own.
"""

import ctypes
import functools
import json
import os

from rm2k_snes_harness import cartridge, engine

from play import go_to
import rules

ARENA = 37
# The arena's second row, the annex: the same landing, below its middle.
ANNEX = 50
# Where the guide's "Arena" leaves the hero: below the drummer, in the
# fighters' row, facing up. Each fighter stands in that row; the hero walks
# along the row below it.
ROW = 3
LANDING = (20, ROW + 1)


def mode(sess):
    """The battle's mode, by its `BA_M_*` name without the prefix; a value
    no name has comes back as the number."""
    value = sess.byte("BA_MODE")
    for name, number in sess.cartridge.symbols.items():
        if name.startswith("BA_M_") and number == value:
            return name[len("BA_M_"):]
    return value


def in_battle(sess):
    """The battle screen is open: `menu_open`, which the battle sets as any
    screen with no ticks does."""
    return bool(sess.byte("menu_open"))


def until_mode(sess, name, limit=1200):
    for _ in range(limit):
        if mode(sess) == name:
            return
        sess.console.run(1)
    raise AssertionError("the battle did not reach %s: it is in %s"
                         % (name, mode(sess)))


def step(sess, direction, limit=60):
    """One cell `direction`: held a tick at a time until the hero stands on
    another cell, and let go."""
    before = sess.cell()
    for _ in range(limit):
        sess.advance(direction)
        if sess.cell() != before:
            break
    else:
        raise AssertionError("the hero did not leave %s going %s"
                             % (before, direction))
    # The step ends when the hero stands still on the new cell.
    for _ in range(limit):
        if sess.word("hero_x") % 16 == 0 and sess.word("hero_y") % 16 == 0:
            return
        sess.advance()
    raise AssertionError("the hero did not finish the step %s" % direction)


def face(sess, x):
    """From the arena's landing, along the row below the fighters to column
    `x`, and up: the fighter there stops the hero, who turns to it."""
    assert sess.map_() in (ARENA, ANNEX) and sess.cell() == LANDING, (
        "the fighters are walked to from the arena's landing, and the hero "
        "is on map %d, at %s" % (sess.map_(), sess.cell()))
    direction = "left" if x < LANDING[0] else "right"
    for _ in range(abs(x - LANDING[0])):
        step(sess, direction)
    sess.advance("up")
    sess.advance()
    assert sess.byte("hero_dir") == sess.symbol("DIR_UP")


def to_the_arena(sess):
    """The guide's "Arena", and its team in the party."""
    go_to(sess, "Arena")
    sess.until("control in the arena", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (ARENA, LANDING)
    return sess


def to_the_annex(sess):
    """The guide's "Annex", and the arena's team in the party."""
    go_to(sess, "Annex")
    sess.until("control in the annex", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (ANNEX, LANDING)
    return sess


def talk(sess, x):
    """Faces the fighter at column `x` of the arena's row and presses A
    until its page starts."""
    face(sess, x)
    # In frames and not ticks: a page that starts with its battle stops the
    # game's clock on the press, and a second tick would never come.
    for _ in range(6):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        for _ in range(8):
            sess.console.run(1)
            if sess.running_a_page() or in_battle(sess):
                return
    raise AssertionError("pressing A in front of the fighter at %d started "
                         "nothing" % x)


def until_the_battle(sess, limit=2400):
    """A on every box the page shows before its battle, and frames until the
    battle screen opens."""
    for _ in range(limit):
        if in_battle(sess):
            return
        if sess.box_up():
            play_frames(sess, "a", 2)
        else:
            sess.console.run(1)
    raise AssertionError("the battle did not open")


def fight(sess, x):
    """Talks to the fighter at column `x` of the arena's row and waits for
    the battle it starts to open."""
    to_the_arena(sess)
    talk(sess, x)
    until_the_battle(sess)


def actor_word(sess, table, actor):
    """Actor `actor`'s word in the game's table `table` —`FAR_HP`,
    `FAR_SP`—: what it has outside the battle."""
    low, high = sess.console.ram(
        in_the_wram(sess.symbol(table)) + 2 * actor, 2)
    return low | (high << 8)


def hp(sess, actor):
    return actor_word(sess, "FAR_HP", actor)


def sp(sess, actor):
    return actor_word(sess, "FAR_SP", actor)


def item(sess, number):
    """How many of item `number` the party carries, read from far RAM."""
    return sess.console.ram(in_the_wram(sess.symbol("FAR_ITEMS")) + number,
                            1)[0]


# The way back, for a walk that meets a wall.
BACK = {"up": "down", "down": "up", "left": "right", "right": "left"}
# Frames without the hero changing cell that say it walks against a wall:
# a step is 16 frames at its speed, so two steps and some more.
BLOCKED = 40


def walk_into_a_battle(sess, direction, cap):
    """Holds `direction` a frame at a time until the battle opens, and
    answers how many cells the hero walked: the battle is asked for on the
    step's first frame and opens after the transition, and meanwhile the
    hero walks no further even if the button is still held.

    **Against a wall it turns back**, and goes on counting: on which step
    the battle comes is the encounters' generator's roll, which RM2k does
    not fix, so a test that walks until one comes cannot know how far it
    will walk. Before, a battle that came later than the room in front of
    the hero would have made the test red with nothing wrong."""
    cell, walked, still = sess.cell(), 0, 0
    for frame in range(cap):
        if in_battle(sess):
            sess.console.hold()
            return walked
        sess.console.hold(direction)
        sess.console.run(1)
        now = sess.cell()
        if now != cell:
            walked += abs(now[0] - cell[0]) + abs(now[1] - cell[1])
            cell, still = now, 0
        else:
            still += 1
            if still == BLOCKED:
                direction, still = BACK[direction], 0
    sess.console.hold()
    raise AssertionError("no battle came in %d frames walking %s"
                         % (cap, direction))


# --- from A Blurred Line's harness ------------------------------------------
#
# What follows came from `tests/harness/battle.py` in the ports with the
# tests, as it was: the fight driven by frames, the ROM's record of each
# action and its bookkeeping, the seeds, the screen's texts.


class Symbols:
    """The cartridge's symbols, as A Blurred Line's harness reads them:
    `s[name]`, and the whole `table`."""

    def __init__(self, sess):
        self.table = sess.cartridge.symbols

    def __getitem__(self, name):
        return self.table[name]


def play_frames(sess, button, headroom=4):
    """A press in hardware frames: two frames held and `headroom` released,
    for the screens that freeze the game's clock."""
    sess.console.hold(button)
    sess.console.run(2)
    sess.console.hold()
    sess.console.run(headroom)
    return sess


def item_id(sess, k):
    """The RM2k number of the cartridge's item `k`, from `item_id`."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(Symbols(sess)["item_id"]) + 2 * k
    return rom[at] | (rom[at + 1] << 8)


def in_the_wram(address):
    """A long address in bank $7E or $7F, as `retro.Console.ram` asks for
    it."""
    return address & 0x1FFFF


def in_the_rom(address):
    """A long cartridge address, as an offset in the file: ExHiROM —the
    first 4 MB at `$C0-$FF`, mirrored at `$80-$BF`, the second at
    `$40-$7D`, mirrored at `$00-$3F`—."""
    bank, offset = address >> 16, address & 0xFFFF
    if bank >= 0xC0:
        return ((bank - 0xC0) << 16) | offset
    if bank >= 0x80:
        return ((bank - 0x80) << 16) | offset
    if bank >= 0x40:
        return 0x400000 + (((bank - 0x40) << 16) | offset)
    return 0x400000 + ((bank << 16) | offset)


class held(int):
    """An item by its RM2k number, for `Fight.give_command`: its place is
    looked up in the battle's list when it opens."""


class Fight:
    """The console's battle, driven by hardware frames.

    By frames and not by ticks because **the game clock does not run while it
    is on screen**: it is the same as with the slots screen, and that is why a
    battle costs no tick.
    """

    def __init__(self, sess):
        self.sess = sess
        self.s = Symbols(sess)
        self._modes = {int(value): name[len("BA_M_"):]
                       for name, value in self.s.table.items()
                       if name.startswith("BA_M_")}

    def byte(self, name):
        return self.sess.console.ram(self.s[name], 1)[0]

    def far_byte(self, name):
        """A byte of the battle's in `FARBSS`, whose label carries the bank."""
        return self.sess.console.ram(in_the_wram(self.s[name]), 1)[0]

    def message_rows(self):
        """The message window's four rows, which take the whole band at the
        bottom, like RM2k's."""
        return lines(self.sess, engine.BA_MSG_ROW1, 4)

    def word(self, address):
        low, high = self.sess.console.ram(address, 2)
        return low | (high << 8)

    # The HP and SP **of the battle**: the `BA_ONE` slot of combatant `k`,
    # which is the place on the screen —0 to 2 the actors, from
    # `BA_PARTY_MAX` the enemies— and not the actor number. The ones of the
    # game are `Session.hp(actor)`, and the battle copies them there only
    # when it ends.

    def combatant_hp(self, k):
        return self.word(self.s["BA_ONE"] + k * self.s["BA_BYTES"])

    # The item list: every item the party holds, in number order, the ones
    # the battle cannot use grey —RM2k's `Window_Item` in battle,
    # `CheckInclude` and `CheckEnable`—. Each word of `BA_ITEM_LIST` is the
    # item's `k` in the cartridge's tables, with bit 15 set if it is grey.

    def items_listed(self):
        """The list as `(RM2k number, grey)`, in its order."""
        out = []
        for n in range(self.byte("BA_ITEM_N")):
            word = self.word(self.s["BA_ITEM_LIST"] + 2 * n)
            out.append((item_id(self.sess, word & 0x7FFF), bool(word & 0x8000)))
        return out

    def items_usable(self):
        """The RM2k numbers of the list's white items, in its order."""
        return [n for n, grey in self.items_listed() if not grey]

    def item_place(self, number):
        """Item `number`'s place in the list."""
        numbers = [n for n, _ in self.items_listed()]
        assert number in numbers, "item %d is not in the list: %r" % (
            number, numbers)
        return numbers.index(number)

    def combatant_sp(self, k):
        return self.word(self.s["BA_ONE"] + k * self.s["BA_BYTES"]
                            + self.s["BA_SP"])

    def mode(self):
        """The name of the screen's mode: that of its `BA_M_*` without the
        prefix. A value that belongs to none comes back as a number."""
        value = self.byte("BA_MODE")
        return self._modes.get(value, value)

    def command(self, name):
        """The number of the menu's command: `BA_COMMAND_<name>`."""
        return self.s["BA_COMMAND_" + name]

    def is_open(self):
        return bool(self.sess.byte("menu_open"))

    def play_frames(self, button="a", headroom=3):
        """`Session.play_frames`, with A and three of air by default: the
        battle freezes the game clock."""
        play_frames(self.sess, button, headroom)

    def open_screen(self, limit=800):
        """Speaks to the droid and goes through the four text boxes."""
        self.sess.press("a")
        for _ in range(limit):
            if self.is_open():
                return self
            if self.sess.box_up():
                self.play_frames("a", 2)
            else:
                self.sess.console.run(1)
        raise AssertionError("the battle did not open")

    def switch(self, number):
        """Whether switch `number` is on. The bitmap is the same the events
        use: one bit per switch, in the order of the LDB's `switch_id`."""
        byte = self.sess.console.ram(
            in_the_wram(self.s["switches"] + number // 8), 1)[0]
        return bool(byte & (1 << (number % 8)))

    def wait(self, mode, limit=400):
        for _ in range(limit):
            if self.mode() == mode:
                return self
            self.sess.console.run(1)
        raise AssertionError("the battle did not reach mode %s, it stayed "
                             "in %s" % (mode, self.mode()))

    def give_command(self, what, limit=400):
        """Gives an actor the command `what` and leaves the cursor on the next
        one.

        `what` is `("attack", enemy)`, `("defend",)` or
        `("skill", k, target)`, where `k` is the place in the actor's
        skill list —the same one `rules.battle_skills` answers— and `target` the
        place of the enemy or the actor it points at, depending on its
        `scope`. A switch one goes without a target, `("skill", k)`: it
        does not ask for one. `("item", k, target)` is the same with the
        place in the item list, for a special item that casts its skill
        —its target is the skill's— or a medicine —an actor's place—; the
        cursor on whom starts on the first it can stop on, and `target`
        counts downs from there. `k` may be `held(number)`, the item by its
        RM2k number, whose place is read from the list once it opens: the
        list carries every held item, the grey ones too.
        """
        self.wait("COMMAND", limit)
        which = what[0]
        steps = self.command({"attack": "ATTACK", "defend": "DEFEND",
                            "skill": "SKILL", "item": "USE"}[which])
        # The cursor first all the way up: coming back from the skill list
        # with B leaves it where it was, so counting downs from where it
        # stayed would choose another command. The menu is a column, like
        # RM2k's, since 2026-10-04.
        for _ in range(5):
            self.play_frames("up")
        for _ in range(steps):
            self.play_frames("down")
        assert self.byte("BA_COMMAND") == steps, (
            "the cursor had to stay on command %d and stayed on %d"
            % (steps, self.byte("BA_COMMAND")))
        self.play_frames()
        if which == "defend":
            return self
        if which in ("skill", "item"):
            self.wait(which.upper(), limit)
            place = what[1]
            if isinstance(place, held):
                place = self.item_place(place)
            self.mark(which.upper(), place)
            self.play_frames()
            if len(what) == 2:
                # A switch one asks for no target: `Scene_Battle::AssignSkill`
                # records it on the one using it. The cursor is already on
                # the next one, or the turn already started.
                assert self.mode() not in ("TARGET", "ACTOR"), \
                    "a switch skill asked for a target"
                return self
        # The target: the enemies are chosen with the cursor going down from
        # the first living one, and the party the same.
        for _ in range(limit):
            if self.mode() in ("TARGET", "ACTOR"):
                break
            self.sess.console.run(1)
        else:
            raise AssertionError("the command did not ask for a target")
        target = what[-1]
        for _ in range(target):
            self.play_frames("down")
        self.play_frames()
        return self

    def skill_colours(self):
        """`{name: colour}` of the battle's skill list as the text layer
        holds it: its names are the only runs written by reference
        —`TL_BY_REF`—, which keep where the name is in ROM instead of its
        letters. A name may come cut to the column's width."""
        s, sess = self.s, self.sess
        base = in_the_wram(0x7E0000 + s["TL_CUR"])
        length, ref = s["TL_RECORD"], s["TL_REF_BIT"]
        with open(sess.cartridge.rom, "rb") as file:
            rom = file.read()
        out = {}
        for row in range(s["TL_ROWS"]):
            record = sess.console.ram(base + row * length, length)
            i, end = 1, 1 + record[0]
            while i < end:
                colour, n = record[i + 1], record[i + 2]
                if colour & ref:
                    address = record[i + 3] | record[i + 4] << 8 \
                        | record[i + 5] << 16
                    at = in_the_rom(address)
                    out[rom[at:at + n].decode("latin-1")] = colour & ~ref
                    i += 6
                else:
                    i += 3 + n
        return out

    def open_skill_list(self):
        """The skill list of the actor giving commands, from the commands:
        its `skill_colours`, once the text has settled."""
        self.wait("COMMAND")
        steps = self.command("SKILL")
        for _ in range(5):
            self.play_frames("up")
        for _ in range(steps):
            self.play_frames("down")
        self.play_frames()
        self.wait("SKILL")
        self.sess.console.run(22)          # the text settles
        return self.skill_colours()

    def mark(self, which, place):
        """The cursor of the open list, `ITEM` or `SKILL`, to `place`, one by
        one from wherever it opened: see `ba_item_last` in the runtime."""
        steps = place - self.byte("BA_%s_SEL" % which)
        for _ in range(abs(steps)):
            self.play_frames("right" if steps > 0 else "left")
        assert self.byte("BA_%s_SEL" % which) == place

    def a_on_skill(self, place):
        """A on `place` of the open skill list: whether it was chosen —the
        list closed—. A grey one leaves it open, as RM2k does."""
        self.mark("SKILL", place)
        self.play_frames()
        self.sess.console.run(12)
        return self.mode() != "SKILL"

    def run_turn(self, limit=600):
        """With the commands already given, goes through the messages until
        the turn ends."""
        for _ in range(limit):
            if self.mode() in ("COMMAND", "END"):
                return self
            self.play_frames()
        raise AssertionError("the turn did not end")

    def turn(self, count, limit=400):
        """A whole turn with `count` actors attacking the first enemy."""
        for _ in range(count):
            for _ in range(limit):
                if self.mode() != "COMMAND":
                    break
                self.play_frames()
            for _ in range(limit):
                if self.mode() != "TARGET":
                    break
                self.play_frames()
        for _ in range(limit):
            if self.mode() in ("COMMAND", "END"):
                return self
            self.play_frames()
        raise AssertionError("the turn did not end")

    def close(self, limit=200, transition=600):
        """Taps A until the battle ends, and waits for the map to run again.

        The second part is because of the exit transition —`battle_fade.s`—,
        which lasts two to three seconds between the mosaic, loading the
        map's package in black and the fade back, **without any tick
        running**: a `Session.run(1)` right after gave up as hung, because
        it gives each tick sixty frames per side.
        """
        for _ in range(limit):
            if not self.is_open():
                break
            self.play_frames()
        else:
            raise AssertionError("the battle did not close")
        laps = self.sess.word("ticks")
        for _ in range(transition):
            if self.sess.word("ticks") != laps:
                return self
            self.sess.console.run(1)
        raise AssertionError("the map did not run again after the battle")

    # --- what the ROM records of each action ---------------------------------

    def hps(self):
        """Every combatant's HP, by place: the actors from 0, the enemies
        from `BA_PARTY_MAX`."""
        return [self.combatant_hp(k) for k in range(self.s["BA_COMB_MAX"])]

    def sps(self):
        return [self.combatant_sp(k) for k in range(self.s["BA_COMB_MAX"])]

    def slot(self, k, field):
        """A word of combatant `k`'s slot: `BA_ATK`, `BA_DEF`, `BA_AGI`…"""
        return self.word(self.s["BA_ONE"] + k * self.s["BA_BYTES"]
                         + self.s[field])

    def defending(self, k):
        return bool(self.sess.console.ram(
            self.s["BA_ONE"] + k * self.s["BA_BYTES"] + self.s["BA_FLAGS"],
            1)[0] & self.s["BAF_DEF"])

    def act(self, before):
        """The message on screen as an `Act`, with the HP it left and the
        ones before it."""
        s = self.s
        kinds = {int(v): n[len("BA_MSG_"):] for n, v in s.table.items()
                 if n.startswith("BA_MSG_") and not n.endswith("FRAMES")}
        damage = self.word(s["BA_MDMG"])
        effect = self.word(s["BA_MEFFECT"])
        return Act(kind=kinds.get(self.byte("BA_MTYPE"),
                                  self.byte("BA_MTYPE")),
                   who=self.byte("BA_MWHO"), target=self.byte("BA_MTGT"),
                   damage=None if damage == 0xFFFF else damage,
                   heal=self.word(s["BA_MHEAL"]),
                   effect=effect - 0x10000 if effect & 0x8000 else effect,
                   skill=skill_id(self.sess, self.byte("BA_MSKILL")),
                   i=self.byte("BA_I"),
                   before=list(before), hp=self.hps(), sp=self.sps(),
                   defending=[self.defending(k)
                              for k in range(s["BA_COMB_MAX"])],
                   party_max=s["BA_PARTY_MAX"])

    def messages(self, before, limit=600):
        """Goes through the turn's messages until it asks for commands again
        or the battle ends, and returns them as a `Turn`. `before` is every
        HP as the turn started —`hps()` before the commands—: the first
        action may run as the last command is given."""
        acts, start = [], list(before)
        for _ in range(limit):
            mode = self.mode()
            if mode in ("COMMAND", "END"):
                return Turn(acts, start)
            if mode == "MESSAGE":
                acts.append(self.act(before))
                before = acts[-1].hp
            self.play_frames()
        raise AssertionError("the turn did not end")

    def play_turn(self, commands, limit=600):
        """A whole turn: `commands`, one per living actor in party order as
        `give_command` takes them, and its messages, as a `Turn`."""
        before = self.hps()
        for command in commands:
            self.give_command(command, limit)
        return self.messages(before, limit)

    def attack_turn(self, limit=600):
        """A turn with every living actor attacking the first enemy."""
        alive = [k for k in range(self.s["BA_PARTY_MAX"])
                 if k < self.byte("BA_NACTORS") and self.combatant_hp(k)]
        return self.play_turn([("attack", 0)] * len(alive), limit)

    def play_out(self, turns=12):
        """Every living actor attacking until the battle ends: its turns."""
        out = []
        for _ in range(turns):
            if self.mode() == "END":
                return out
            out.append(self.attack_turn())
        assert self.mode() == "END", "the battle did not end in %d turns" \
            % turns
        return out


class Act:
    """One action, as the ROM recorded it while its message was up: `kind`,
    the name of its `BA_MSG_*` —`ATTACK`, `SKILL`, `ITEM`, `STATE`…—;
    `who` and `target`, places; `damage`, an attack's, None if it missed;
    `heal`, an item's; `effect`, a skill's on the last target, negative if
    it hurt; `skill`, the RM2k number of the message's skill; `i`, which
    action of the turn's order it is —a skill or an item may take more than
    one message—; every HP and SP right after it, the HP before, and who
    was defending."""

    def __init__(self, **fields):
        self.__dict__.update(fields)

    @property
    def lost(self):
        """What each combatant lost in this action: before minus after."""
        return [b - a for b, a in zip(self.before, self.hp)]

    @property
    def by_party(self):
        return self.who < self.party_max

    def __repr__(self):
        return "Act(%s %d->%d dmg=%r eff=%r heal=%r skill=%r lost=%r)" % (
            self.kind, self.who, self.target, self.damage, self.effect,
            self.heal, self.skill, [x for x in self.lost])


class Turn(list):
    """A turn's `Act`s, in order, and the HP it started from.

    `check()` is the bookkeeping, RM2k's and not ours: an attack that
    landed took exactly its damage from its target, capped at 0, and moved
    nobody else's HP; one that missed moved none; a fallen one does not
    act. A troop page that changes HP between two actions, with no frame
    in between, is not seen: such a turn is checked by hand."""

    def __init__(self, acts, before):
        super().__init__(acts)
        self.before = list(before)

    def attacks(self, by_party=None):
        return [a for a in self if a.kind == "ATTACK"
                and (by_party is None or a.by_party == by_party)]

    def actions(self):
        """The turn's actions, one per entry of its order: the messages of
        the same action merged into one `Act`, with the HP before the first
        and after the last, and the rest of the last."""
        out = []
        for a in self:
            if out and out[-1].i == a.i and out[-1].who == a.who \
                    and a.kind in ("SKILL", "ITEM", "ITEM_SP"):
                merged = Act(**a.__dict__)
                merged.before = out[-1].before
                merged.kind = out[-1].kind
                out[-1] = merged
            else:
                out.append(a)
        return out

    def hits(self, by_party=None):
        return [a for a in self.attacks(by_party) if a.damage is not None]

    def check(self):
        for a in self:
            if a.kind != "ATTACK":
                continue
            assert a.before[a.who] > 0, "a fallen one acted: %r" % a
            expected = list(a.before)
            if a.damage is not None:
                expected[a.target] = max(0, a.before[a.target] - a.damage)
            assert a.hp == expected, (
                "the attack %r left %r and the bookkeeping says %r"
                % (a, a.hp, expected))
        return self


def fighters_of(sess, actors, enemies):
    """`{place: rules.Fighter}`: `actors` from place 0 and `enemies` from
    `BA_PARTY_MAX`, as the battle seats them."""
    out = dict(enumerate(actors))
    out.update({Symbols(sess)["BA_PARTY_MAX"] + k: e
                for k, e in enumerate(enemies)})
    return out


def check_attacks(turns, fighters, rate=None):
    """Each attack that landed, in RM2k's range for who hit whom
    (`rules.attack_range`): the normal one or the critical's, halved if the
    target was defending; `rate(who, target)` is the attribute's, 100
    without it. Returns `(act, critical)` per hit, critical when only the
    critical's range holds it."""
    import rules
    out = []
    for turn in turns:
        for a in turn.hits():
            source, target = fighters[a.who], fighters[a.target]
            r = rate(a.who, a.target) if rate else 100
            d = a.defending[a.target]
            low, high = rules.attack_range(source, target, r, False, d)
            c_low, c_high = rules.attack_range(source, target, r, True, d)
            normal = low <= a.damage <= high
            critical = c_low <= a.damage <= c_high
            assert normal or critical, (
                "%s hit %s for %d: RM2k's range is %d to %d, or %d to %d "
                "critical" % (source.name, target.name, a.damage, low, high,
                              c_low, c_high))
            out.append((a, critical and not normal))
    return out


def check_turns(turns):
    """`Turn.check` on each, and each turn starting where the last left."""
    for turn in turns:
        turn.check()
    return turns


# --- trying seeds on the ROM -------------------------------------------------
#
# A test that needs RM2k to land a roll —a critical, the loot, a condition
# taking hold, a random encounter— writes `BA_SEED`, or the generator the
# roll is the ROM's, with 1, 2, 3… and plays until the ROM's own record
# shows it, from the same state each time. Each seed's play is
# deterministic, so it is not flaky, and nothing predicts which seed
# works: changing the generator changes which one, not the test. Until
# 2026-11-27 our model of the battle searched the seed, and the test
# expected the ROM to do what the model did with it (taro's answer 2.a in
# [the task](https://github.com/lautarodragan/the-advocate-work/blob/main/tasks/battle-tests-without-simulate.md)).

def snapshot(sess):
    """The whole console, as the core serializes it."""
    lib = sess.console.lib
    size = lib.retro_serialize_size()
    state = ctypes.create_string_buffer(size)
    assert lib.retro_serialize(state, ctypes.c_size_t(size))
    return state


def restore(sess, state):
    assert sess.console.lib.retro_unserialize(
        state, ctypes.c_size_t(len(state)))


def write_seed(sess, seed):
    sess.console.write_ram(Symbols(sess)["BA_SEED"], [seed & 0xFF, seed >> 8])


def until_it_happens(sess, play, happened, limit=40, write=write_seed):
    """From the console as it is now, `play()` with `BA_SEED` at 1, 2, 3…
    —or whatever `write(sess, seed)` seeds— until `happened(what play
    returned)`: returns that and the seed. Red if none of `limit` seeds gets
    there: then it never happens."""
    start = snapshot(sess)
    for seed in range(1, limit + 1):
        restore(sess, start)
        write(sess, seed)
        result = play()
        if happened(result):
            return result, seed
    raise AssertionError("with none of %d seeds did it happen" % limit)


@functools.lru_cache(maxsize=4)
def _rom(path):
    with open(path, "rb") as file:
        return file.read()


def skill_id(sess, k):
    """The RM2k number of the cartridge's skill `k`.

    It is read from the table the converter emitted and not recomputed, for
    the same reason as `sample_sound` of `test_battle.py`: recomputing it
    would be a second way of answering the question, and both can be wrong
    the same way.
    """
    rom = _rom(sess.cartridge.rom)
    where = in_the_rom(Symbols(sess)["skill_id"]) + 2 * k
    return rom[where] | (rom[where + 1] << 8)


# --- losing without fighting -------------------------------------------------
#
# With the whole party at zero HP, `battle_run` answers defeat before opening
# the screen —the `ba_next_actor` that returns $FF—, so the Game Over and
# `FullHeal` tests depend on no dice roll.

# How many ticks the page `battle-82-heal` is given to lose the battle and
# run the handler. The battle starts at 18 and, lost without fighting, opens
# no screen.
AFTER_LOSING = 60


def without_hp(sess):
    """The whole party down, written in far RAM."""
    length = Symbols(sess)["FAR_SP"] - Symbols(sess)["FAR_HP"]
    sess.console.write_ram(Symbols(sess)["FAR_HP"], [0] * length)
    return sess


def frames_until_reset(sess, limit=900):
    """How many hardware frames go by until `ticks` goes backwards.

    It is counted in frames and not in ticks on purpose: `Session.run`
    advances until `ticks` **goes up**, and a reset sets it to zero, so
    waiting for a tick after the Game Over would never end.
    """
    high = sess.word("ticks")
    for n in range(limit):
        sess.console.run(1)
        now = sess.word("ticks")
        if now < high:
            return n
        high = now
    return None


def in_the_game_over(sess):
    """Whether the Game Over screen is in view, waiting for the key: it is
    `GO_WAIT`, which the ROM turns on when the fade-in ends. See
    runtime/game_over.s."""
    return sess.console.ram(in_the_wram(Symbols(sess)["GO_WAIT"]), 1)[0] != 0


def frames_until_game_over(sess, limit=900):
    """How many hardware frames go by until the Game Over screen waits for
    the key, or `None`. Since 2026-09-28 losing does not reset the ROM until
    the key is pressed: looking at `ticks` alone is no longer enough."""
    for n in range(limit):
        if in_the_game_over(sess):
            return n
        sess.console.run(1)
    return None


def pass_the_game_over(sess, limit=900):
    """Waits for the Game Over screen and closes it with A: returns how many
    frames it took to reset afterwards, or `None` if it did not reset. If the
    screen did not arrive, it is an error, not a `None`."""
    assert frames_until_game_over(sess, limit) is not None, (
        "the Game Over screen did not get to wait for the key in %d frames"
        % limit)
    sess.console.hold("a")
    sess.console.run(2)
    sess.console.hold()
    return frames_until_reset(sess, limit)


# --- the party, read from RAM ------------------------------------------------

def party_of(sess):
    """Up to `party_n`: the extra slots are not cleared and carry garbage."""
    return list(sess.console.ram(Symbols(sess)["party"], sess.word("party_n")))


def skill_slots(sess):
    """{(actor, skill): bit} of the cartridge, from the `slots.json` the
    converter left beside it."""
    with open(os.path.join(sess.cartridge.directory, "slots.json")) as file:
        return {(a, h): b for a, h, b in json.load(file)["skills"]}


def knows(sess, actor, skill):
    """Whether the actor knows the skill: its bit in `FAR_SKILL`, with the
    test cartridge's pair index."""
    r = skill_slots(sess)[(actor, skill)]
    octet = sess.console.ram(Symbols(sess)["FAR_SKILL"] + (r >> 3), 1)[0]
    return bool(octet & (1 << (r & 7)))


# --- the backdrops' numbers --------------------------------------------------

# liblcf's codes, as the dump writes them: by name.
ENEMY_ENCOUNTER, CHANGE_BATTLE_BG = "EnemyEncounter", "ChangeBattleBG"
# `EnemyEncounter`'s backdrop "specific" —a parameter, so a number—, and the
# map tree's —an enum, so its name—.
NAMED, SPECIFIC = 1, "specific"


@functools.lru_cache(maxsize=1)
def game_backdrops():
    """The game's backdrops, in the order that gives each its number —what
    `SCN_BACKDROP` holds, and its place in the `.msu`—: the ones the
    `EnemyEncounter`s and `ChangeBattleBG`s of the maps, the common events
    and the troops' pages name, the map tree's and the terrains', sorted by
    name ignoring case, and left out if `Backdrop/` does not have them. It
    is the rule of `game_backdrops` in the converter's `scene.rs`, read
    again from the dump, as A Blurred Line's `scene.game_backdrops` did."""
    dump = cartridge().dump

    def load(*path):
        with open(os.path.join(dump, *path)) as file:
            return json.load(file)

    def named(commands):
        for c in commands or []:
            if (c["code"] == ENEMY_ENCOUNTER and len(c["parameters"]) > 2
                    and c["parameters"][2] == NAMED and c["string"]):
                yield c["string"]
            elif c["code"] == CHANGE_BATTLE_BG and c["string"]:
                yield c["string"]

    every = set()
    for name in sorted(os.listdir(os.path.join(dump, "maps"))):
        if name.endswith(".json"):
            for event in load("maps", name)["events"]:
                for page in event["pages"]:
                    every.update(named(page.get("event_commands")))
    for common in load("db", "commonevents.json"):
        every.update(named(common.get("event_commands")))
    for troop in load("db", "troops.json"):
        for page in troop.get("pages", []):
            every.update(named(page.get("event_commands")))
    every.update(m["background_name"] for m in load("maps.json")["maps"]
                 if m.get("background_type") == SPECIFIC
                 and m.get("background_name"))
    every.update(t["background_name"] for t in load("db", "terrains.json")
                 if t.get("background_name"))
    folder = os.path.join(os.path.dirname(os.path.dirname(
        os.path.abspath(__file__))), "Backdrop")
    files = {os.path.splitext(f)[0].lower() for f in os.listdir(folder)}
    by_key = {}
    for name in sorted(every):
        by_key.setdefault(name.lower(), name)
    return [by_key[k] for k in sorted(by_key) if k in files]


def backdrop_number(name):
    """`name`'s number among `game_backdrops`."""
    return [n.lower() for n in game_backdrops()].index(name.lower())


# --- the experience ----------------------------------------------------------
#
# What the battle leaves when it ends: each actor's experience and level, in
# `FAR_EXP`. It lived in `test_experience_drawing.py` until 2026-09-29, and
# the victory and the battle menu's HP imported it from there.

def rom_of(sess):
    with open(sess.cartridge.rom, "rb") as file:
        return file.read()


def exp_slot(sess, actor):
    """The actor's `FAR_EXP` slot, read from `actor_exp_k`, or None.

    It is read from the cartridge and `rm2k-snes-battle`'s slots are not
    recomputed: it depends on which actors can join the party in **this**
    cartridge, and redoing that count here would be a second way of
    answering the same thing.
    """
    k = rom_of(sess)[in_the_rom(Symbols(sess)["actor_exp_k"]) + actor]
    return None if k == 0xFF else k


def exp_and_level(sess, actor):
    k = exp_slot(sess, actor)
    assert k is not None, "actor %d has no experience slot" % actor
    b = sess.console.ram(in_the_wram(Symbols(sess)["FAR_EXP"]) + 4 * k, 4)
    return b[0] | (b[1] << 8) | (b[2] << 16), b[3]


def set_exp(sess, actor, exp, level):
    k = exp_slot(sess, actor)
    sess.console.write_ram(in_the_wram(Symbols(sess)["FAR_EXP"]) + 4 * k,
                          [exp & 0xFF, (exp >> 8) & 0xFF, exp >> 16, level])


# --- what the battle writes --------------------------------------------------
#
# The battle screen's texts, read from the ROM and from RAM: the message of a
# troop page, which lived in `test_troop.py`, and the victory window, which
# lived in `test_victory.py`, until 2026-09-29. The troop events use them
# too.

def message_on_screen(sess, fight):
    """The lines of the page message the ROM has up, read from the cartridge
    at the offset `op_message` left."""
    offset = fight.word(Symbols(sess)["BA_PAGE_MSG"])
    assert offset != 0xFFFF, "there is no page message"
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    i = in_the_rom(Symbols(sess)["messages_troop"]) + offset
    count = rom[i] & engine.HEADER_LINES
    i += 1
    lines = []
    for _ in range(count):
        length = rom[i]
        lines.append("".join(chr(b + 32) for b in rom[i + 1:i + 1 + length]))
        i += 1 + length
    return lines


@functools.lru_cache(maxsize=None)
def advances():
    """How much each printable ASCII letter of the battle's font advances,
    from the space: the cartridge's `font_advance`, which the console
    measures a row with —`ba_fit`—. Until 2026-11-27 it was asked of the
    converter, `rm2k-snes-convert boxes`."""
    with open(cartridge().rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(engine.number("font_advance"))
    return list(rom[at:at + 96])


def message_window(lines=4):
    """The window the converter rewraps the troop pages' boxes for:
    `BA_PAGE_MSG_WIDTH` cells in pixels, its lines, and how much each letter
    of the font advances, as the console measures it. The console cuts what
    does not fit anyway. Until 2026-10-03 it was `BA_PAGE_MSG_WIDTH`
    letters."""
    return {"width": engine.BA_PAGE_MSG_WIDTH * 8,
            "lines": lines, "advances": advances()}


def _width(text, advances):
    """The pixels `text` takes: a letter the font does not have, as a
    space."""
    return sum(advances[ord(c) - 32] if 0 <= ord(c) - 32 < len(advances)
               else advances[0] for c in text)


def says(boxes, messages, lines=4, whole=True):
    """The boxes the battle showed, each a list of rows, say the LDB's
    `messages`, in order, and each fits the battle's window.

    The same words: a message the window cannot take whole goes on in more
    boxes, with its speaker's line on top of each again —RM2k's reflow,
    `refit` in `rm2k-snes-text`—, and where it cuts its lines is the
    reflow's to choose. Each box no more than `lines` rows, each row no
    wider than the window. Without `whole`, the boxes may say only the
    beginning of the messages. Until 2026-11-27 the boxes were compared
    with what `rm2k-snes-screens refit` made of the LDB's: this no longer
    sees a reflow that keeps the words but cuts them elsewhere."""
    window = message_window(lines)
    boxes = [list(b) for b in boxes]
    for box in boxes:
        assert len(box) <= lines, "a box of %d rows: %r" % (len(box), box)
        for row in box:
            assert _width(row, window["advances"]) <= window["width"], (
                "%r takes %d pixels, and the window %d"
                % (row, _width(row, window["advances"]), window["width"]))
    rest = list(boxes)
    for message in messages:
        want = " ".join(message).split()
        speaker = message[0] if len(message) > 1 else None
        got = []
        first = True
        while rest and len(got) < len(want):
            box = rest.pop(0)
            if not first and speaker is not None and box and box[0] == speaker:
                box = box[1:]
            got += " ".join(box).split()
            first = False
        if not whole and not rest:
            assert got == want[:len(got)], (
                "the screen says %r and the LDB %r" % (got, want))
            return
        assert got == want, "the screen says %r and the LDB %r" % (got, want)
    assert not rest, "boxes the LDB does not say: %r" % rest


def _how_many_fit(text, advances, width):
    """How many letters of `text` fit in `width` pixels: the ones that add up
    to there. Like `ba_fit`, at least one."""
    used = 0
    for i, letter in enumerate(text):
        used += advances[ord(letter) - 32]
        if used > width:
            return max(i, 1)
    return len(text)


def wrap(text, advances=None, width=None):
    """The rows of `text` split at the spaces, each one up to `width` pixels
    —those of the battle's window—; a longer word, cut. The spaces of the cut
    go to no row. It is how the console cuts each of RM2k's lines of a battle
    message: see `ba_flow`."""
    advances = advances or message_window()["advances"]
    width = width or message_window()["width"]
    rows = []
    rest = text
    while _how_many_fit(rest, advances, width) < len(rest):
        fit = _how_many_fit(rest, advances, width)
        cut = rest.rfind(" ", 0, fit + 1)
        if cut <= 0:
            rows.append(rest[:fit])
            rest = rest[fit:]
        else:
            rows.append(rest[:cut].rstrip(" "))
            rest = rest[cut:]
        rest = rest.lstrip(" ")
    if rest:
        rows.append(rest)
    return rows


def lines(sess, row0, count):
    """The text lines of the battle screen from row `row0`, two rows each,
    without the trailing spaces.

    They are read from what the screen wrote into the text layer —`TL_CUR`,
    see `text_layer.s` in the tools—: per row, its runs, each with its x,
    its colour, how many letters and the letters. Each run is placed from
    its cell, one letter per column, which is how it is written and how this
    read it when the tilemap was made of letters: until 2026-10-03 the
    tilemap was decoded with the one-letter-per-cell font, which no longer
    exists. The font's two blanks —the cursor's and the numbers'— come out
    as spaces."""
    base = in_the_wram(0x7E0000 + Symbols(sess)["TL_CUR"])
    length = Symbols(sess)["TL_RECORD"]
    xofs = Symbols(sess)["SCR_TEXT_X"]
    output = []
    for r in range(count):
        row = row0 + 2 * r
        record = sess.console.ram(base + row * length, length)
        letters = [" "] * 64
        i, end = 1, 1 + record[0]
        while i < end:
            x, n = record[i], record[i + 2]
            col = (x - xofs) // 8
            for k, letter in enumerate(record[i + 3:i + 3 + n]):
                if 0 <= col + k < len(letters):
                    letters[col + k] = (" " if letter >= 95
                                        else chr(letter + 32))
            i += 3 + n
        output.append("".join(letters).rstrip())
    return output


def window(sess):
    """What the victory window says: its four lines, from the message's
    column, and the fifth of the strip, which has to stay empty. It is RM2k's
    message window, the whole bottom strip; until 2026-10-04 it went in the
    party's lines, with the two of the battle message below."""
    geometry = engine
    top = lines(sess, geometry.BA_PAGE_MSG_ROW0, 4)
    bottom = lines(sess, geometry.BA_PAGE_MSG_ROW0 + 2 * 4, 1)
    col = geometry.BA_PAGE_MSG_COL
    assert all(r[:col].strip() == "" for r in top), top
    return [r[col:] for r in top], bottom


def pages(sess, fight, limit=10):
    """Each page of the victory —its four lines— until the battle closes,
    pressing A between one and the next."""
    seen = []
    for _ in range(limit):
        if not fight.is_open():
            return seen
        assert fight.mode() == "END"
        top, bottom = window(sess)
        assert bottom == [""], \
            "the window's bottom line should be empty: %r" % bottom
        seen.append([r for r in top if r] if any(top) else [])
        fight.play_frames()
        for _ in range(10):
            if not fight.is_open():
                break
            sess.console.run(1)
    raise AssertionError("the victory did not close in %d pages" % limit)


# --- the victory's lines, as RM2k writes them --------------------------------
#
# `game_message_terms.cpp` of easyrpg-player, RM2k 2000's branch, from the
# LDB's terms: each function is one of RM2k's lines, which the console may
# break into rows of its window where it likes. Until 2026-11-27 they were
# asked of `rm2k-snes-battle lines`, already broken as the converter breaks
# them.

def _term(name):
    import rules
    return rules.terms()[name]


def victory_lines(exp, gold=0, items=()):
    """The victory's first message, `ProcessSceneActionVictory`: the
    victory term, `GetExperienceMessage` —the number stuck to
    `exp_received`—, `GetGoldReceivedMessage` if it gave any, and one
    `GetItemReceivedMessage` per item, by number."""
    import rules
    out = [_term("victory"), "%d%s" % (exp, _term("exp_received"))]
    if gold:
        out.append("%s %d%s%s" % (_term("gold_recieved_a"), gold,
                                  _term("gold"), _term("gold_recieved_b")))
    for item in items:
        out.append(lcf_text(rules.section("items")[item]["name"])
                   + _term("item_recieved"))
    return out


def level_lines(actor, level, skills=()):
    """An actor's level-up message: `GetLevelUpMessage`, "<name> <level>
    <n><level_up>", and a `GetLearningMessage` per skill, the name stuck to
    `skill_learned`."""
    import rules
    name = lcf_text(rules.section("actors")[actor]["name"])
    out = ["%s %s %d%s" % (name, _term("level"), level, _term("level_up"))]
    for skill in skills:
        out.append(lcf_text(rules.section("skills")[skill]["name"])
                   + _term("skill_learned"))
    return out


def lcf_text(value):
    """A text of the dump: the test game's is plain UTF-8."""
    return value


def says_pages(seen, messages, rows_per_page=4, whole=True):
    """The victory's `pages`, as read, say `messages` —each a list of RM2k
    lines, from `victory_lines` and `level_lines`—: each message from a new
    page and over as many as it needs, no page longer than the window,
    each line starting a row and its words in order, each row no wider
    than the window. Where a line breaks is the console's. Without
    `whole`, pages after the messages may follow."""
    window = message_window(rows_per_page)
    for page in seen:
        assert len(page) <= rows_per_page, "a page of %d rows: %r" % (
            len(page), page)
        for row in page:
            assert _width(row, window["advances"]) <= window["width"], (
                "%r takes %d pixels, and the window %d"
                % (row, _width(row, window["advances"]), window["width"]))
    left = [list(p) for p in seen]
    for message in messages:
        assert left, "the victory showed no page for %r" % (message,)
        rows = left.pop(0)
        for line in message:
            want, got = line.split(), []
            while len(got) < len(want):
                if not rows:
                    assert left, "the victory ended before %r" % line
                    rows = left.pop(0)
                got += rows.pop(0).split()
            assert got == want, "the victory says %r and RM2k %r" % (
                got, want)
        assert not rows, "rows RM2k does not write: %r" % rows
    if whole:
        assert not left, "pages RM2k does not write: %r" % left


# --- coming back from the Game Over ------------------------------------------
#
# The reset that follows the Game Over screen, until the game runs again. It
# lived in `test_game_over.py` until 2026-09-29; End Game uses it too, which
# ends in the same reset.

# How many hardware frames the boot after the Game Over is given to get back
# to the loop. The boot is BOOT_FRAMES plus the upload to the SPC700, which
# is not counted in frames: double is patience to spare.
RETURN_CAP = 600

# And the ones the title is given after the reset to be still, as in
# `test_title_golden.py`.
TITLE_STILL = 170


def frames_until_back(sess, limit=RETURN_CAP):
    """How many frames go by, from the reset, until the loop runs again.
    `None` if it did not come back: that is the hang.

    What is looked at is `ticks` **going up**, which is the only thing that
    says the boot ended: `map_current` already holds its value long before
    —`load_map` runs before the upload to the SPC700— so asking it gives
    green with the ROM stuck. That is exactly what happened here until
    2026-09-13.

    With a title screen it is passed first —see `pass_the_title`—: if the
    boot hung before, the taps land on nothing and `ticks` does not go up
    anyway.
    """
    for n in range(limit):
        before = sess.word("ticks")
        sess.console.run(1)
        if sess.word("ticks") > before:
            return n
    return None
