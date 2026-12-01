"""A terrain's damage, on the marsh: the accessory that spares it.

Terrain 6, *Swamp*, has `damage` 2, and the marsh, map 64, a band of it
from x 10 to x 13. RM2k takes it from each actor in the party as the hero
**begins** a step onto one —easyrpg's `Game_Player::Move`—, except from an
actor wearing an armor with `no_terrain_damage` —`PreventsTerrainDamage`—:
here item 308, the *Wading Boots*, an accessory, which the cobbler puts on
Mira or on both. The screen flashes red if somebody was not spared. See
`runtime/terrain_steps.s`.

The marsh's team page makes the party Kael and Mira. The guide's
landing is on the grass, (9, 7), facing the swamp on the right; the
cobbler is two cells up. The map has no random encounters.

It was A Blurred Line's, in the ports, on its map 159, *Ill Marshes*, and
its *TankTreads-!O*, written into the equipment, until 2026-11-30: no leg
of that game reaches the marsh.
"""

from battle import hp
from play import boot, choose, go_to, step

MARSH = 64
DRY, SWAMP = (9, 7), (10, 7)
DAMAGE = 2
BOOTS = 308
KAEL, MIRA = 7, 8
# The cobbler's options.
FOR_MIRA, FOR_BOTH = 0, 1
ACCESSORY = 4
INSIST = 6


def accessory(sess, actor):
    at = (sess.symbol("FAR_EQUIPMENT") & 0x1FFFF) + actor * 10 + 2 * ACCESSORY
    low, high = sess.console.ram(at, 2)
    return low | high << 8


def flash(sess):
    return (tuple(sess.console.ram(sess._ram("flash_rgb"), 3)),
            sess.console.ram(sess._ram("flash_level") + 1, 1)[0])


def shod(core, option):
    """At the marsh's landing, with the boots on whom `option` says."""
    sess = boot(core)
    go_to(sess, "Marsh")
    sess.until("control in the marsh", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (MARSH, DRY)
    assert sorted(sess.party()) == [KAEL, MIRA], sess.party()
    step(sess, "up")
    sess.advance("up")
    sess.advance()
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    else:
        raise AssertionError("A on the cobbler started nothing")
    choose(sess, option)
    sess.until_control()
    step(sess, "down")
    assert sess.cell() == DRY
    return sess


def step_into_the_swamp(sess):
    """Right, until the step begins —`tile_x` is the cell the hero is
    going to, and `cell()` the one they left until they arrive—; the flash
    as it began."""
    for _ in range(8):
        sess.advance("right")
        if sess.word("tile_x") == SWAMP[0]:
            began = flash(sess)
            break
    else:
        raise AssertionError("the hero did not step into the swamp from %s"
                             % (sess.cell(),))
    sess.run(40)
    assert sess.cell() == SWAMP, sess.cell()
    return began


def test_the_swamp_hurts_everyone_but_whoever_wears_the_boots(core):
    sess = shod(core, FOR_MIRA)
    assert (accessory(sess, KAEL), accessory(sess, MIRA)) == (0, BOOTS)
    before = hp(sess, KAEL), hp(sess, MIRA)
    colour, level = step_into_the_swamp(sess)
    assert hp(sess, KAEL) == before[0] - DAMAGE, (
        "a step into the swamp left Kael with %d HP, not %d"
        % (hp(sess, KAEL), before[0] - DAMAGE))
    assert hp(sess, MIRA) == before[1], (
        "Mira wears the Wading Boots and was left with %d HP, not %d"
        % (hp(sess, MIRA), before[1]))
    assert colour == (31, 10, 10) and 0 < level <= 20, (
        "the step's flash is %r, and RM2k's is red, 20 of 31"
        % ((colour, level),))


def test_with_everyone_spared_nobody_is_hurt_nor_does_it_flash(core):
    sess = shod(core, FOR_BOTH)
    assert (accessory(sess, KAEL), accessory(sess, MIRA)) == (BOOTS, BOOTS)
    before = hp(sess, KAEL), hp(sess, MIRA)
    _, level = step_into_the_swamp(sess)
    assert (hp(sess, KAEL), hp(sess, MIRA)) == before
    assert level == 0, "nobody was hurt and the screen flashed"
