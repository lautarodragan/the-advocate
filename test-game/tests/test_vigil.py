"""The vigil: six mourners a bell brings and takes away, drawn into the
background as a group.

Map 69's mourners, events 3 to 8, are one page each on switch 2010, on the
layer below the hero, and each is drawn past its 16x16 cell —a person's
head is the cell above, and its shoulders a few pixels into the cells
beside—: a file of four down x 8, whose heads fall on each other's cells,
and two side by side at (13, 6) and (14, 6). One by one, `posed` cannot
draw them into the background —what one draws past its cell is painted
around it once, and these go away with the switch—, so they are a group
(`group` in Wally): every cell they draw on gets a block with all of them,
their rows leave the table, and `posed.s` writes the group's cells into the
grid when the map is entered, when a refresh changes the leader's page —the
first mourner's— and back from a battle, and builds the window again from
the grid the way a `TileSubstitution` does.

The bell, event 1 at (10, 10), toggles the switch; the guide's "Vigil"
leaves the hero at (10, 9), above it and facing it, the bottom mourner two
cells left, and the pest, event 2, right beside: A on it is a battle with
troop 10's Wisp, of 1 HP. Vampires Dawn's blood trail on Klennar, map 6, is the same
in a game: `test_vampires_dawn_klennar_blood.py` in the-advocate-ports,
with the 14 pieces past the table and the RAM.
"""

from rm2k_snes_harness import golden

from battle import Fight, until_the_battle
from play import boot, go_home, go_to, step

VIGIL = 69
LANDING = (10, 9)
MOURNING = 2010
INSIST = 6
# The rows the map keeps: the bell, drawn into its cell a block per pose,
# and the pest. The mourners have none.
ROWS = 2


def at_the_vigil(core):
    sess = boot(core)
    return arrive(sess)


def arrive(sess):
    go_to(sess, "Vigil")
    sess.until("control at the vigil", sess.has_control, 300)
    assert sess.map_() == VIGIL and sess.cell() == LANDING
    return sess


def ring(sess):
    """A on the bell, until its switch flips —a press can be lost, and one
    more would flip it back—."""
    before = sess.switch(MOURNING)
    for _ in range(INSIST):
        sess.press("a")
        if sess.switch(MOURNING) != before:
            break
    else:
        raise AssertionError("A on the bell did not flip switch %d" % MOURNING)
    sess.until("control", sess.has_control, 300)


def shown(sess):
    """Whether the ROM's grid holds the group: its leader's page, as the
    last refresh wrote it."""
    return sess.byte("GROUP_ON") == 1


def test_the_mourners_are_one_group_with_no_rows(core):
    sess = at_the_vigil(core)
    assert sess.word("GROUP_N") == 1, (
        "the vigil has one group of still events, and the ROM has %d"
        % sess.word("GROUP_N"))
    rows = sess.word("npc_total") // sess.symbol("NPC_STRIDE")
    assert rows == ROWS, (
        "the vigil keeps %d rows of drawn events, and the mourners should "
        "have none: %d" % (ROWS, rows))


def test_the_bell_brings_them_and_takes_them_away(core):
    sess = at_the_vigil(core)
    sess.run(2)
    assert not shown(sess)
    golden("vigil-without-them", sess.image(), core)
    ring(sess)
    sess.run(2)
    assert shown(sess)
    golden("vigil-with-them", sess.image(), core)
    ring(sess)
    sess.run(2)
    assert not shown(sess)
    golden("vigil-without-them", sess.image(), core)


def test_the_hero_stands_whole_on_a_mourner(core):
    """On the bottom mourner's cell: drawn on the layer below, the hero is
    in front of it, and its head on the cell above is under his."""
    sess = at_the_vigil(core)
    ring(sess)
    step(sess, "left", 2)
    sess.run(2)
    assert sess.cell() == (8, 9)
    golden("vigil-on-a-mourner", sess.image(), core)


def test_they_are_there_when_the_map_is_entered_with_the_bell_rung(core):
    sess = at_the_vigil(core)
    ring(sess)
    go_home(sess)
    arrive(sess)
    sess.run(2)
    assert shown(sess)
    golden("vigil-with-them", sess.image(), core)


def test_they_are_there_back_from_a_battle(core):
    """A battle composes its scene over the grid, which comes back from the
    cartridge without the group: `group_sync` writes its cells again."""
    sess = at_the_vigil(core)
    ring(sess)
    sess.advance("right")
    sess.advance()
    sess.run(2)
    before = sess.image()
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page() or sess.byte("menu_open"):
            break
    else:
        raise AssertionError("A on the pest started nothing")
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    fight.close()
    assert sess.map_() == VIGIL
    sess.until("control", sess.has_control, 600)
    sess.run(2)
    assert shown(sess)
    after = sess.image()
    assert list(after.getdata()) == list(before.getdata()), (
        "back from the battle the vigil is not drawn as it was before it")
