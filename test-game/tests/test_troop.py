"""A troop's event pages, running in the battle.

RM2k's battle tests each troop page's condition after every action and
runs the ones met, each at most once a turn —`Scene_Battle_Rpg2k` and
`Game_Interpreter_Battle`; see `ba_page_test` in
`runtime/battle_troop.s`—. The arena's Oracle leaves Kael alone, teaches
him Sense, a switch skill for battle, and calls the Aura, troop 11, a Wisp
that only defends, with three pages:

    switch 1354, Sense's   "The aura glows red.", Sense swapped for
                           Absorb, variable 2600 set to 3, the switch off
    switch 1355, Absorb's  "Kael absorbed aura techniques:", Firestorm
                           learned, 2601 counted up, the switch off
    variable 2600 >= 3     "The aura hums.": met from the moment the colour
                           is noted, and never unmet

**What is expected is read from the troop's pages in the database**, with a
walk over their commands that shares nothing with the compiler —the text of
the first box, what `ChangeSkills` teaches and forgets, what `ControlVars`
sets and adds—. If the ROM ran another page, or the same one halfway, one
of the three does not add up. And the hum, met all the time, runs once a
turn and not again within it, which A Blurred Line's version checked by
turning a switch on by hand.

The first page's `ControlVars` carries **six** parameters, not the seven
RM2k's editor writes: a constant reads only the sixth, as easyrpg's
`CommandControlVariables` does, and a dump written by hand or by another
tool has them. Until 2026-12-15 the compiler left the page out for it.

It was A Blurred Line's, with Talan's Detect Aura and Absorb Aura against
its troop 121, until 2026-11-30.
"""

from battle import Fight, Symbols, fight, knows, message_on_screen, skill_id
from play import boot
import rules

KAEL = 7
ORACLE = 36
AURA_TROOP = 11
SENSE, ABSORB = 29, 30
HUM = ["The aura hums."]


def pages():
    return rules.section("troops")[AURA_TROOP]["pages"]


def page_of_the_switch(switch):
    its = [p for p in pages()
           if p["condition"]["flags"].get("switch_a")
           and p["condition"]["switch_a_id"] == switch]
    assert len(its) == 1, "%d pages of switch %d" % (len(its), switch)
    return its[0]


def what_it_says(page):
    lines = []
    for cmd in page["event_commands"]:
        if cmd["code"] == "ShowMessage" and not lines:
            lines.append(cmd["string"])
        elif cmd["code"] == "ShowMessage_2" and lines:
            lines.append(cmd["string"])
        elif lines:
            break
    return lines


def what_it_teaches(page):
    out = {}
    for cmd in page["event_commands"]:
        p = cmd.get("parameters", [])
        if cmd["code"] == "ChangeSkills" and p[0] == 1 \
                and p[1] == KAEL:
            out[p[4]] = p[2] == 0
    return out


def what_it_counts(page):
    values = {}
    for cmd in page["event_commands"]:
        p = cmd.get("parameters", [])
        if cmd["code"] != "ControlVars":
            continue
        assert p[0] == 0 and p[1] == p[2] and p[4] == 0, p
        if p[3] == 0:
            values[p[1]] = p[5]
        elif p[3] == 1:
            values[p[1]] = values.get(p[1], 0) + p[5]
        else:
            raise AssertionError("a ControlVars this walk does not know")
    return values


def place_in_the_list(sess, f, skill):
    s = Symbols(sess)
    listing = sess.console.ram(s["BA_SKILL_LIST"], f.byte("BA_SKILL_N"))
    numbers = [skill_id(sess, k) for k in listing]
    return numbers.index(skill) if skill in numbers else None


def open_the_list(sess, f):
    """Enters Kael's skill list and goes back to the commands, so that the
    ROM builds it: `BA_SKILL_LIST` is built on entering."""
    f.wait("COMMAND")
    for _ in range(5):
        f.play_frames("up")
    for _ in range(f.command("SKILL")):
        f.play_frames("down")
    f.play_frames()
    places = (place_in_the_list(sess, f, SENSE),
              place_in_the_list(sess, f, ABSORB))
    f.play_frames("b")
    return places


def page_messages(sess, f, limit=1500):
    """Through the turn, pressing A, until it asks for commands again: the
    message of each page that showed one, in order."""
    s = Symbols(sess)
    seen, shown = [], 0xFFFF
    for n in range(limit):
        mode = f.mode()
        if mode == "COMMAND":
            return seen
        assert mode != "END", "the battle ended"
        now = f.word(s["BA_PAGE_MSG"]) if mode == "PAGE" else 0xFFFF
        if now != 0xFFFF and now != shown:
            seen.append(message_on_screen(sess, f))
        shown = now
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    raise AssertionError("the battle did not ask for commands again")


def at_the_oracle(core):
    sess = boot(core)
    fight(sess, ORACLE)
    f = Fight(sess)
    f.wait("COMMAND")
    assert f.byte("BA_NACTORS") == 1
    return sess, f


def test_the_pages_are_what_they_say():
    senses = page_of_the_switch(1354)
    absorbs = page_of_the_switch(1355)
    assert rules.section("skills")[SENSE]["switch_id"] == 1354
    assert rules.section("skills")[ABSORB]["switch_id"] == 1355
    assert what_it_teaches(senses) == {SENSE: False, ABSORB: True}
    assert what_it_says(absorbs)[0] == "Kael absorbed aura techniques:"


def test_the_aura_system(core):
    sess, f = at_the_oracle(core)
    senses = page_of_the_switch(1354)
    absorbs = page_of_the_switch(1355)

    # --- Sense ---
    assert knows(sess, KAEL, SENSE) and not knows(sess, KAEL, ABSORB)
    sense, absorb = open_the_list(sess, f)
    assert sense is not None and absorb is None, (sense, absorb)
    f.give_command(("skill", sense))
    seen = page_messages(sess, f)
    assert seen[0] == what_it_says(senses), (
        "the Sense page said %r and the database says %r"
        % (seen[0], what_it_says(senses)))
    assert not f.switch(1354), "the page had to turn 1354 off"
    for skill, knows_it in what_it_teaches(senses).items():
        assert knows(sess, KAEL, skill) == knows_it, skill
    for number, value in what_it_counts(senses).items():
        assert sess.variable(number) == value, number

    # --- Absorb ---
    sense, absorb = open_the_list(sess, f)
    assert sense is None and absorb is not None, (sense, absorb)
    f.give_command(("skill", absorb))
    seen = page_messages(sess, f)
    assert what_it_says(absorbs) in seen, seen
    assert not f.switch(1355), "the page had to turn 1355 off"
    for skill, knows_it in what_it_teaches(absorbs).items():
        assert knows(sess, KAEL, skill) == knows_it, skill
    for number, value in what_it_counts(absorbs).items():
        assert sess.variable(number) == value, number
    # And the earlier ones stay as they were: Absorb's page did not run
    # Sense's again.
    for number, value in what_it_counts(senses).items():
        assert sess.variable(number) == value


def test_a_page_met_all_turn_runs_once_a_turn(core):
    """The hum is met from Sense's page on and never unmet: it runs once in
    that turn, after Sense's, and once in each turn that follows —
    `executed[i]`—, never twice in one."""
    sess, f = at_the_oracle(core)
    sense, _ = open_the_list(sess, f)
    f.give_command(("skill", sense))
    first = page_messages(sess, f)
    assert first.count(HUM) == 1, first
    for _ in range(2):
        f.give_command(("defend",))
        assert page_messages(sess, f) == [HUM]
