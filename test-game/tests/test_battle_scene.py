"""The battle scene the console composes, an enemy that chooses what to do,
and a skill that hits many.

The scene lives in the WRAM: the clean backdrop —`SCN_CLEAN`— and the
backdrop with the battlers on it —`SCN_SCENE`—. The annex's Pyro teaches
Kael Firestorm and calls the Huddle, troop 22: three Wasps, each shifted
inside its tile —90, 114 and 138 are not multiples of eight— and each
covering part of the one before, which is the path of the eight shifts and
of the order. Killing the middle one is putting the other two back clipped
to their cells: the scene loses what it covered, and keeps the rest. When
the last falls, the scene is the backdrop again. The scene with everyone,
and without the middle one, are goldens of the screen.

Firestorm hits all three, each with its own roll inside RM2k's range
(`rules.skill_range`). And the arena's Warden's Drake chooses between its attack and
Flame Field by their `rating` —easyrpg's `EnemyAi`—: over its turns it does
both.

And the backdrop of a battle with the "place" one —`EnemyEncounter`'s
backdrop at 0—: `Game_Map::SetupBattle`, the map's, as for a random
encounter. The arena's Sentry fights so, and the arena's node names
`Arena`: `SCN_BACKDROP`, the number that would be read from the `.msu`,
is its number; `battle-sentry`, in `test_battle_screens.py`, is the
screen it draws. Its other side, a map that names none, is the Inn's, in
`test_inn.py`.

These are the engine's paths of A Blurred Line's
`test_battle_scene_drawing.py` and `test_ag7_and_the_plant.py`, whose own
troops —its plant's, its Sector 27's— stay there as its content; the place
backdrop was its troop 113's in map 60, of the test page `battle-113`,
until 2026-11-30.
"""

from rm2k_snes_harness import golden

from battle import (Fight, Symbols, backdrop_number, check_turns, fight,
                    talk, to_the_annex, until_it_happens, until_the_battle)
from play import boot
import rules

KAEL = 7
PYRO, WARDEN = 4, 5
SENTRY = 18
HUDDLE = 22
FIRESTORM, FLAME_FIELD = 10, 22
# The scene's buffers: 8 bytes a tile row, 64 a tile, as `scene_tick`
# composes them.
SCENE_BYTES = 0x8000


def buffer(sess, name):
    return bytes(sess.console.ram(sess.symbol(name) & 0x1FFFF, SCENE_BYTES))


def different(a, b):
    return sum(1 for x, y in zip(a, b) if x != y)


def drawn(sess):
    return sess.console.ram(Symbols(sess)["SCN_VIS"], 1)[0]


def at_the_pyro(core):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, PYRO)
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    sess.console.run(30)
    return sess, f


def until_redrawn(sess, f, alive, limit=600):
    for _ in range(limit):
        if drawn(sess) == alive:
            sess.console.run(10)
            return
        sess.console.run(1)
    raise AssertionError("the scene draws $%02X and $%02X are alive"
                         % (drawn(sess), alive))


def test_the_huddle_and_its_middle_one_gone(core):
    sess, f = at_the_pyro(core)
    g = sess.symbol("BA_PARTY_MAX")
    assert drawn(sess) == 0b111
    everyone = buffer(sess, "SCN_SCENE")
    clean = buffer(sess, "SCN_CLEAN")
    assert different(everyone, clean) > 500
    golden("battle-huddle", sess.image(), core)
    # Kael attacks the middle Wasp until it falls, and the others defend:
    # an attack whose target is down would turn to another Wasp.
    for _ in range(10):
        if f.combatant_hp(g + 1) == 0:
            break
        f.play_turn([("attack", 1), ("defend",), ("defend",)])
    assert f.combatant_hp(g + 1) == 0, "the middle Wasp did not fall"
    assert f.combatant_hp(g) and f.combatant_hp(g + 2), (
        "the case wants the other two standing")
    alive = sum(1 << k for k in range(3) if f.combatant_hp(g + k))
    until_redrawn(sess, f, alive)
    without = buffer(sess, "SCN_SCENE")
    assert different(everyone, without) > 200, (
        "the middle one's fall changed %d bytes of the scene: the case "
        "measures nothing" % different(everyone, without))
    if f.mode() == "COMMAND":
        golden("battle-huddle-without-1", sess.image(), core)


def test_the_scene_is_the_backdrop_once_they_are_all_down(core):
    sess, f = at_the_pyro(core)
    check_turns(f.play_out(20))
    until_redrawn(sess, f, 0)
    assert different(buffer(sess, "SCN_SCENE"),
                     buffer(sess, "SCN_CLEAN")) == 0, \
        "the Wasps died and the scene is not the backdrop"


def test_firestorm_hits_all_three_each_in_its_range(core):
    """Kael's Firestorm on the Huddle, the others defending: one roll per
    Wasp, each inside the skill's range, and each Wasp losing what it
    took."""
    sess, f = at_the_pyro(core)
    kael = rules.actor(KAEL)
    place = sorted(set(kael.skills) | {FIRESTORM}).index(FIRESTORM)
    turn = f.play_turn([("skill", place), ("defend",), ("defend",)])
    g = sess.symbol("BA_PARTY_MAX")
    # A target's message may be read on more than one pass: one roll per
    # target, by target.
    hits = {a.target: a for a in turn if a.kind == "SKILL" and a.who == 0}
    assert sorted(hits) == [g, g + 1, g + 2], hits
    wasp = rules.troop_enemies(HUDDLE)[0]
    low, high = rules.skill_range(FIRESTORM, kael, wasp)
    for a in hits.values():
        assert low <= -a.effect <= high, (
            "Firestorm did %d to %d, and RM2k's range is %d to %d"
            % (-a.effect, a.target, low, high))


def test_the_drake_chooses_by_rating(core):
    """The Drake's two actions are rated alike, so over its turns it both
    attacks and throws Flame Field: tried seed by seed until a battle of
    five turns shows both."""
    sess = boot(core)
    from battle import fight as arena_fight
    arena_fight(sess, WARDEN)
    f = Fight(sess)
    f.wait("COMMAND")
    g = sess.symbol("BA_PARTY_MAX")

    def play():
        kinds = set()
        for _ in range(5):
            if f.mode() != "COMMAND":
                break
            kinds |= {a.kind for a in f.play_turn([("defend",)]).check()
                      if a.who == g}
        return kinds
    kinds, _ = until_it_happens(sess, play,
                                lambda k: {"ATTACK", "SKILL"} <= k)
    assert {"ATTACK", "SKILL"} <= kinds


def test_a_place_battle_takes_the_maps_backdrop(core):
    sess = boot(core)
    fight(sess, SENTRY)
    Fight(sess).wait("COMMAND")
    assert sess.byte("SCN_BACKDROP") == backdrop_number("Arena"), (
        "the Sentry's place battle chose backdrop %d, and the arena's node "
        "names Arena, number %d"
        % (sess.byte("SCN_BACKDROP"), backdrop_number("Arena")))
