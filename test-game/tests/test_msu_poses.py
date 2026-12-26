"""The characters' poses that travel in the `.msu` and are read into WRAM.

A game that needs the MSU-1 may ask for it with `[rom] poses_in_msu`: as a map
loads, its poses and the table that points at them go to what its grid leaves
of WRAM's two upper halves, and the vblank uploads a pose from there as it did
from the ROM. See `runtime/poses_from_msu.s` and `poses_in_msu.rs` in
rm2k-snes-mapdata.

`test-msu-poses` does and `test-msu-poses-rom`, its twin, has them in the ROM: the
same cartridge but for where a pose is uploaded from. What each map's table
points at is compared with the twin's, pose by pose and byte for byte, after
everything that loads a map or could have written over it; and the concourse,
map 920, is looked at against the twin tick by tick, before a battle and after.

The concourse is the fair's crowd on the plain's grid, which leaves less than the
crowd takes: there some poses are in WRAM and some in the ROM, besides the
leaders', which always are.

Its pieces are past 16 MB of the `.msu`, `--msu-past-16-mb`, where the region
counts in 512s, as in the games that need this; the twin's are not, nor
`test-msu`'s, so both are read.

What it does not cover: how long a seek takes, which is nothing in both cores.
"""

import re

import pytest

import battle
from play import (
    CAMP,
    boot,
    close_the_boxes,
    go_to,
    load,
    open_the_pause_menu,
    save_at_the_camp,
    tap,
    to_the_camp,
)
from rm2k_snes_harness import cartridge, golden, retro
from test_msu_load import Record

MSU = "test-msu-poses"
ROM = "test-msu-poses-rom"
FAIR, MURAL, COSTUMES, CONCOURSE = 49, 230, 501, 920
PLACES = {FAIR: "Fair", MURAL: "Mural", COSTUMES: "Costumes", CONCOURSE: "Concourse"}
POINTER = 3
WRAM = (0x7E, 0x7F)


def pose(read, address):
    """A pose as it is stored: a mask of its tiles, and those that are."""
    mask = read(address, 2)
    return mask + read(address + 2, 32 * (mask[0] | mask[1] << 8).bit_count())


class Rom:
    """The cartridge `name`, by address."""

    def __init__(self, name):
        self.cartridge = cartridge(name)
        with open(self.cartridge.rom, "rb") as f:
            self.rom = f.read()

    def symbol(self, name):
        return self.cartridge.symbols[name]

    def read(self, address, n):
        at = battle.in_the_rom(address)
        return self.rom[at:at + n]


@pytest.fixture(scope="module")
def expected():
    """{map: each pose its table points at, in order}, from the twin's ROM. How
    long a table is, from its lines in the twin's `.inc`."""
    twin = Rom(ROM)
    with open(twin.cartridge.directory + "/mapdata.inc") as f:
        sizes = {twin.symbol(name): POINTER * lines.count("\n")
                 for name, lines in re.findall(
                     r"^(npc_poses_\d+):\n((?: +\.byte <\(pose_.*\n)*)",
                     f.read(), re.M)}
    out = {}
    for index, number in enumerate(twin.cartridge.maps):
        table = Record(twin, index).pointer("M_PTR_NPC_POSES")
        out[number] = [
            pose(twin.read, int.from_bytes(twin.read(table + k, POINTER), "little"))
            for k in range(0, sizes[table], POINTER)]
    return out


def table_of(sess, count):
    """The addresses the map's table points at, as the console has it."""
    def ram(address, n):
        return bytes(sess.console.ram(battle.in_the_wram(address), n))
    at = int.from_bytes(ram(sess.symbol("poses_ptr"), POINTER), "little")
    assert at >> 16 in WRAM, "the table of map %d is at $%06X" % (sess.map_(), at)
    data = ram(at, POINTER * count)
    rom = Rom(MSU)
    where = [int.from_bytes(data[k:k + POINTER], "little")
             for k in range(0, len(data), POINTER)]
    return where, [pose(ram if a >> 16 in WRAM else rom.read, a) for a in where]


def check(sess, expected, when):
    """Every pose of the map's table is the twin's. Returns how many of them
    are in WRAM and how many in the ROM."""
    wanted = expected[sess.map_()]
    where, there = table_of(sess, len(wanted))
    wrong = [k for k in range(len(wanted)) if there[k] != wanted[k]]
    assert not wrong, (
        "%s, on map %d, %d of the %d poses its table points at are not the "
        "twin's: the first, character %d's %d, at $%06X"
        % (when, sess.map_(), len(wrong), len(wanted), wrong[0] // 12,
           wrong[0] % 12, where[wrong[0]]))
    in_wram = {a for a in where if a >> 16 in WRAM}
    return len(in_wram), len(set(where) - in_wram)


def start(core, name=MSU):
    return boot(core, on=name, msu=True)


def arrive(sess, number):
    go_to(sess, PLACES[number])
    sess.until("control on map %d" % number,
               lambda: sess.map_() == number and sess.has_control(), 600)
    return sess


def fight_the_wisp(sess):
    """The concourse's wisp, below where the guide lands, talked to and beaten."""
    sess.run(4, holding=("down",))
    for _ in range(6):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        sess.console.run(8)
        if sess.running_a_page() or sess.byte("menu_open"):
            break
    battle.until_the_battle(sess)
    fight = battle.Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    fight.close()
    sess.until("control", sess.has_control, 600)


@pytest.mark.parametrize("number", sorted(PLACES), ids=PLACES.get)
def test_a_map_loads_its_poses(core, expected, number):
    sess = start(core)
    assert sess.symbol("MSU_SPILL_SHIFT") == 1
    check(sess, expected, "after booting")
    arrive(sess, number)
    check(sess, expected, "after the teleport")
    if number == MURAL:
        assert sess.byte("PAINT_ON"), "the mural did not go painted"
        sess.run(60, holding=("down", "right"))
        check(sess, expected, "after its strips were queued")


def test_what_does_not_fit_is_in_the_rom(core, expected):
    """The fair has all its crowd in WRAM but for what the concourse left in the
    ROM; there, some of each."""
    sess = arrive(start(core), CONCOURSE)
    in_wram, in_rom = check(sess, expected, "after the teleport")
    actors = {k: v for k, v in cartridge(MSU).symbols.items()
              if re.fullmatch(r"actor_table_\d+", k)}
    assert actors, "the leaders' table is not in the ROM"
    assert in_wram and in_rom, (
        "the concourse has %d poses in WRAM and %d in the ROM, and this test "
        "is about a map with both" % (in_wram, in_rom))


def test_a_battle_gives_them_back(core, expected):
    sess = arrive(start(core), CONCOURSE)
    before, _ = table_of(sess, len(expected[CONCOURSE]))
    fight_the_wisp(sess)
    check(sess, expected, "after the battle")
    assert table_of(sess, len(before))[0] == before


def test_a_menu_and_a_save_leave_them(core, expected):
    sess = start(core)
    to_the_camp(sess)
    save_at_the_camp(sess)
    check(sess, expected, "after saving")
    open_the_pause_menu(sess)
    sess.choose("a")                    # the items, a screen of text
    sess.console.run(60)
    for _ in range(6):
        tap(sess, "b")
        sess.console.run(20)
        if not sess.byte("menu_open"):
            break
    sess.until("control after the menu", sess.has_control, 300)
    check(sess, expected, "after the menu")
    load(sess)
    assert sess.map_() == CAMP
    check(sess, expected, "after loading the game")


def _concourse(core, name):
    """The concourse, tick by tick: along the crowd, a word with its first, the
    battle, and along it again. Each tick, the picture."""
    sess = arrive(start(core, name), CONCOURSE)
    seen = []

    def walk():
        for button in ("right", "down", "left", "up"):
            for _ in range(24):
                sess.advance(button)
                seen.append(retro.fifteen_bits(sess.image()))

    sess.run(4, holding=("up",))
    sess.press("a")
    sess.run(40)
    seen.append(retro.fifteen_bits(sess.image()))
    close_the_boxes(sess)
    fight_the_wisp(sess)
    sess.run(1)
    after = sess.image()
    walk()
    return seen, after


def test_the_concourse_looks_the_same(core):
    ours, after = _concourse(core, MSU)
    twin, _ = _concourse(core, ROM)
    assert len({tuple(map(tuple, image)) for image in ours}) > len(ours) // 2, (
        "nothing moved, and the comparison says nothing")
    distinct = [k for k, (a, b) in enumerate(zip(ours, twin)) if a != b]
    assert not distinct, (
        "%d of %d ticks are not the twin's, the first %d"
        % (len(distinct), len(ours), distinct[0]))
    golden("concourse-after-a-battle", after, core)
