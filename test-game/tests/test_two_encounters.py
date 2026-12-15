"""Two random encounters in a row build their enemies whole.

From taro's report on A Blurred Line —*"varios enemigos empezaban con HP
bajo a partir de la segunda batalla aleatoria... se guarda el HP asociado a
un índice de enemigo y no se reinicia"*—, which **was not a defect**: the
battle screen shows each enemy's HP, not its maximum, and a weak troop
shows small numbers. This leaves it measured instead of reasoned:
`ba_build` empties the slots and refills each enemy's HP from the
cartridge's `enemy_hp` in every battle.

On the arena's field, whose steps bring the Wasps, with the arena's team,
which beats them: two battles walking up and back down —turning at the
fence, if the roll asks for more steps than there is room—.

A Blurred Line's `test_menu_battle_hp_drawing.py`, in the ports, until
2026-11-30, on its `test-special` cartridge's map with `--test-encounters`.
"""

from battle import ARENA, Fight, until_mode, walk_into_a_battle
from play import boot, go_to

CAP = 3000


def enemies_of(sess):
    """The built enemies: (place, current HP, maximum HP), from
    `BA_PARTY_MAX` on."""
    s = sess.cartridge.symbols
    fight = Fight(sess)
    out = []
    for k in range(s["BA_PARTY_MAX"], s["BA_COMB_MAX"]):
        base = s["BA_ONE"] + k * s["BA_BYTES"]
        flags = sess.console.ram(base + s["BA_FLAGS"], 1)[0]
        if not flags & s["BAF_HAS"]:
            continue
        out.append((k, fight.combatant_hp(k),
                    fight.word(base + s["BA_HPMAX"])))
    return out


def test_two_encounters_in_a_row_build_the_enemies_whole(core):
    """Both battles start with each enemy at its maximum."""
    sess = boot(core)
    go_to(sess, "Arena field")
    sess.until("control in the field", sess.has_control, 600)
    assert sess.map_() == ARENA
    seen = []
    for round_, direction in ((1, "up"), (2, "down")):
        walk_into_a_battle(sess, direction, CAP)
        until_mode(sess, "COMMAND")
        troop = enemies_of(sess)
        assert troop, "battle %d opened without enemies" % round_
        for place, hp, hpmax in troop:
            assert hp == hpmax, (
                "in battle %d the enemy in place %d started with %d of %d: "
                "it inherited the HP of a previous battle"
                % (round_, place, hp, hpmax))
        seen.append(troop)
        fight = Fight(sess)
        fight.play_out()
        assert fight.mode() == "END", "the arena's team did not win battle %d" % round_
        fight.close()
    # And that there really were two battles: with one, an enemy that
    # inherited the previous one's HP would have nowhere to inherit from.
    assert len(seen) == 2
