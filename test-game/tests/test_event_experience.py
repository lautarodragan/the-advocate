"""`ChangeExp` and `ChangeLevel` from a page: the level, the experience and
the skills they leave, and the level-up message.

They are easyrpg's `CommandChangeExp` and `CommandChangeLevel`, which call
`Game_Actor::ChangeExp(GetExp() + value)` and `ChangeLevel(GetLevel() +
value)` on each actor of the target. What is expected is those two
functions written here from easyrpg-player's `game_actor.cpp` —`change`
below, over `experience.py`'s curve—, from where each actor starts, and the
message's lines from the database's terms (`battle.level_lines`).

The cases, from the tester's "Party", make the arena's team —Kael, Mira
and Tobb, at level 5— the party, and set variable 2311 to 9 after the
commands, which is how a test sees the page went on. The team's curves stop
at level 5, so the levels asked for stay at 5 or below where the HP are
looked at:

* `experience-and-level`, without a message: 100 experience off Kael and a
  level back on; two levels off Tobb, by variable 2310; 999999 experience
  off Mira, to level 1, whose HP the new maximum trims; and 60 levels on
  Tobb, past the cap.
* `level-with-message`: Mira goes up four levels with the message, which
  says the level and Firestorm, learned at 9. `level-with-message-written`
  says the same two lines with a `ShowMessage`: both windows have to be the
  same image.
* `level-relearned`: Kael, who starts at 5, forgets Weaken —which his
  table teaches at 3—, drops to level 1 and goes up two levels with the
  message, which names Weaken again: `LearnLevelSkills`. Until 2026-12-15
  the line said " learned!" with no name, because the cartridge carried
  only the names a victory can say, past the starting level.
* `experience-of-party-with-message`: three levels off the party, and 200
  experience with the message: one page per actor that levels up, which is
  RM2k's `PushPageEnd`.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, on its
Arden, Talan, Saldra, AG7-17 and DummyHero. What it lost: Arden learned
four skills going up four levels, which split his message over two pages;
here no actor learns more than one.
"""

from battle import exp_and_level, exp_slot, hp, knows, level_lines, party_of, skill_slots, sp
from play import playing
import experience
import rules

KAEL, MIRA, TOBB = 7, 8, 9
WEAKEN = 9
WENT_ON = 2311


def skills(sess, actor):
    """The actor's ones the ROM knows, among the cartridge's pairs."""
    return sorted(h for (a, h) in skill_slots(sess)
                  if a == actor and knows(sess, actor, h))


def at_start(actor):
    a = experience.actor(actor)
    level = experience.initial_level(a)
    return {"level": level, "exp": experience.initial_exp(a),
            "skills": sorted({s["skill_id"] for s in getattr(a, "skills", [])
                              if s["level"] <= level})}


def went_on(sess):
    return sess.variable(WENT_ON) == 9


# --- RM2k's `ChangeExp` and `ChangeLevel` ------------------------------------

def _change_level(actor, state, level):
    """`Game_Actor::ChangeLevel`: `SetLevel` clamps it; going up learns the
    skills of the levels passed —`LearnLevelSkills`, each one not known
    yet— and raises the experience to the level's base; going down drops
    it to the base if it reaches the next level's. Returns the skills
    learned, in the database's order, which is the message's."""
    old = state["level"]
    state["level"] = max(1, min(experience.max_level(actor), level))
    learned = []
    if state["level"] > old:
        for s in getattr(actor, "skills", []):
            at, skill = s["level"], s["skill_id"]
            if old < at <= state["level"] and skill not in state["skills"]:
                state["skills"].append(skill)
                learned.append(skill)
        state["skills"].sort()
        state["exp"] = max(state["exp"],
                           experience.next_exp(actor, state["level"] - 1))
    elif state["level"] < old and state["exp"] >= experience.next_exp(
            actor, state["level"]):
        state["exp"] = experience.next_exp(actor, state["level"] - 1)
    return learned


def change(number, where, exp_by=None, levels_by=None):
    """What `ChangeExp(GetExp() + exp_by)` or `ChangeLevel(GetLevel() +
    levels_by)` leaves actor `number`, from `where` —its `level`, `exp` and
    `skills`—: the same, with `lines`, its level-up message's, none if it
    did not go up."""
    actor = experience.actor(number)
    state = {"level": where["level"], "exp": where["exp"],
             "skills": sorted(where["skills"])}
    old = state["level"]
    if levels_by is not None:
        learned = _change_level(actor, state, old + levels_by)
    else:
        new_exp = max(0, min(experience.EXP_MAX, state["exp"] + exp_by))
        level = old
        if new_exp > state["exp"]:
            for _ in range(old + 1, experience.max_level(actor) + 1):
                following = experience.next_exp(actor, level)
                if following != -1 and following > new_exp:
                    break
                level += 1
        elif new_exp < state["exp"]:
            for i in range(old, 1, -1):
                if new_exp >= experience.next_exp(actor, i - 1):
                    break
                level -= 1
        state["exp"] = new_exp
        learned = (_change_level(actor, state, level) if level != old
                   else [])
    state["lines"] = (level_lines(number, state["level"], learned)
                      if state["level"] > old else [])
    return state


def done(core, case):
    sess = playing(core, case)
    sess.until("the page over", lambda: went_on(sess), 600)
    return sess


def where_is(sess, actor):
    exp, level = exp_and_level(sess, actor)
    return {"level": level, "exp": exp, "skills": skills(sess, actor)}


# --- without a message --------------------------------------------------------

def test_the_level_experience_and_skills_are_rm2ks(core):
    kael = change(KAEL, change(KAEL, at_start(KAEL), exp_by=-100),
                  levels_by=1)
    tobb = change(TOBB, change(TOBB, at_start(TOBB), levels_by=-2),
                  levels_by=60)
    mira = change(MIRA, at_start(MIRA), exp_by=-999999)
    assert tobb["level"] == experience.max_level(experience.actor(TOBB))
    sess = done(core, "experience-and-level")
    for actor in (KAEL, MIRA, TOBB):
        assert exp_slot(sess, actor) is not None, "actor %d has no experience" % actor
    for actor, e in ((KAEL, kael), (MIRA, mira), (TOBB, tobb)):
        left = where_is(sess, actor)
        assert (left["level"], left["exp"]) == (e["level"], e["exp"]), (
            "actor %d was left at level %d with %d experience; RM2k says %d "
            "with %d" % (actor, left["level"], left["exp"], e["level"], e["exp"]))
        assert left["skills"] == e["skills"], (
            "actor %d knows %s and RM2k says %s"
            % (actor, left["skills"], e["skills"]))
    at_one = rules.maxima(MIRA, 1)
    assert (hp(sess, MIRA), sp(sess, MIRA)) == at_one, (
        "Mira went down to level 1 full and was left with %d HP and %d SP: "
        "level 1's maximum is %s" % (hp(sess, MIRA), sp(sess, MIRA), at_one))


# --- with a message -----------------------------------------------------------

def box(sess):
    """The lines of the page `OP_LEVEL_PAGE` composed, read from `LVL_BOX`:
    the header says how many, and each one carries its length in front and
    its letters in the font's numbering, which is ASCII minus 32."""
    from battle import in_the_wram
    bytes_ = sess.console.ram(in_the_wram(sess.symbol("LVL_BOX")), 1 + 4 * 49)
    lines, i = [], 1
    for _ in range(bytes_[0] & 7):
        length = bytes_[i]
        lines.append("".join(chr(b + 32) for b in bytes_[i + 1:i + 1 + length]))
        i += 1 + length
    return lines


def window_ready(sess):
    """The page up and typed whole. A page can take the window the box
    before it left up —after the tester's choice, after the page before—,
    and then the window is on while the page's lines are blanked: `box_up`
    looks at the typing's phase too."""
    return sess.box_up() and sess.byte("msg_state") != 1


def pages(sess, limit=10):
    """Each page of the message, pressing A between one and the next, until
    the case's page goes on."""
    seen = []
    for _ in range(limit):
        for _ in range(400):
            if window_ready(sess) or went_on(sess):
                break
            sess.run(1)
        if went_on(sess):
            return seen
        assert window_ready(sess), "page %d did not open" % (len(seen) + 1)
        seen.append(box(sess))
        shown = sess.word("LVL_AT") & 0xFF
        sess.press("a")
        for _ in range(400):
            if went_on(sess) or (window_ready(sess)
                                 and sess.word("LVL_AT") & 0xFF != shown):
                break
            sess.run(1)
    raise AssertionError("more than %d pages: %s" % (limit, seen))


def by_fours(lines):
    return [lines[i:i + 4] for i in range(0, len(lines), 4)]


def test_the_level_up_message_says_the_level_and_what_was_learned(core):
    expected = change(MIRA, at_start(MIRA), levels_by=4)
    assert len(expected["lines"]) == 2, (
        "the case counts on Mira learning Firestorm at 9, and RM2k says %s"
        % expected["lines"])
    sess = playing(core, "level-with-message")
    assert pages(sess) == by_fours(expected["lines"])
    assert exp_and_level(sess, MIRA) == (expected["exp"], expected["level"])
    assert skills(sess, MIRA) == expected["skills"]


def test_a_skill_learned_again_below_the_start_is_named(core):
    start = at_start(KAEL)
    forgot = dict(start, skills=[h for h in start["skills"] if h != WEAKEN])
    expected = change(KAEL, change(KAEL, forgot, exp_by=-999999), levels_by=2)
    assert expected["level"] == 3 and len(expected["lines"]) == 2, (
        "the case counts on Kael learning Weaken again at 3, and RM2k says %s"
        % expected["lines"])
    sess = playing(core, "level-relearned")
    assert pages(sess) == by_fours(expected["lines"])
    assert skills(sess, KAEL) == expected["skills"]


def window(sess):
    """The whole screen: the box is drawn at the top here, above the hero,
    and both cases leave the meadow the same around it."""
    return sess.image().convert("RGB")


def test_the_page_looks_like_a_written_message(core):
    """The box the ROM builds is a box like those of the text block: the
    same image as the `ShowMessage` with those lines."""
    shots = []
    for case in ("level-with-message", "level-with-message-written"):
        sess = playing(core, case)
        sess.until("the box", lambda: window_ready(sess), 400)
        sess.run(20)
        shots.append(window(sess))
    built, written = shots
    assert built.tobytes() == written.tobytes(), (
        "the level-up page does not look like the one written by hand")


def test_each_actor_that_levels_up_has_its_page(core):
    sess = playing(core, "experience-of-party-with-message")
    sess.until("the party", lambda: party_of(sess) == [KAEL, MIRA, TOBB], 600)
    expected = [change(a, change(a, at_start(a), levels_by=-3), exp_by=200)
                for a in (KAEL, MIRA, TOBB)]
    rising = [e for e in expected if e["lines"]]
    assert len(rising) >= 2, (
        "the case wants at least two that level up, to see one page per "
        "actor: %d level up" % len(rising))
    assert all(e["level"] <= 5 for e in expected), "past the team's curves"
    expected_pages = [p for e in rising for p in by_fours(e["lines"])]
    assert pages(sess) == expected_pages
    for actor, e in zip((KAEL, MIRA, TOBB), expected):
        exp, level = exp_and_level(sess, actor)
        assert (level, exp) == (e["level"], e["exp"]), (
            "actor %d was left at %d with %d, and RM2k says %d with %d"
            % (actor, level, exp, e["level"], e["exp"]))
