"""The whole journey of the HP: a fight in the arena, back to the map, and
the menu.

It is what taro did while playing A Blurred Line and what no test did:
*"el hp se reduce en batalla, pero en el menú siempre se muestra en 40"*.
The HP were baked into the row's block, which the menu uploaded as it was;
the three digits are written by the ROM from `FAR_HP` since. The battle
keeps what it leaves in `FAR_HP` —`test_battle.py`'s
`test_winning_goes_on_through_the_victory_handler`—; this looks at the
other half of the seam: the menu draws those numbers.

The arena's sentry, against its team, deterministic: the battle seeds its
randomness with `BATTLE_SEED` each time.

A Blurred Line's `test_menu_battle_hp_drawing.py`, in the ports, until
2026-11-30, where the battle was the intro droid's from a test page.
"""

from battle import Fight, exp_and_level, fight, hp
from play import boot, open_the_pause_menu
import rules
from screens import compare

KAEL, MIRA, TOBB = 7, 8, 9
SENTRY = 18


def test_the_menu_after_the_battle_shows_that_hp(core):
    sess = boot(core)
    fight(sess, SENTRY)
    battle = Fight(sess)
    battle.play_out()
    left = [battle.combatant_hp(k) for k in range(3)]
    battle.close()
    for _ in range(600):
        if sess.has_control():
            break
        if sess.box_up():
            sess.press("a")
        else:
            sess.advance()
    assert [hp(sess, a) for a in (KAEL, MIRA, TOBB)] == left
    tops = [rules.actor(a, level=exp_and_level(sess, a)[1]).hp_max
            for a in (KAEL, MIRA, TOBB)]
    assert any(h < top for h, top in zip(left, tops)), (
        "the battle left everyone whole, %s of %s: the menu would show the "
        "maximum either way" % (left, tops))
    open_the_pause_menu(sess)
    compare(sess, "menu-after-battle", core, "the menu after the battle")
