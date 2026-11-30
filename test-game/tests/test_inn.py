"""The Inn: a battle whose backdrop the ROM does not carry, and what a
battle leaves of `GRID_TOP` for the map that follows.

The Inn, map 52, names no backdrop and has no random encounters, and it is
paved with one tile of one terrain, 2, whose backdrop is `Tavern`: a
battle there with the "place" backdrop takes the terrain's under the hero
—`Game_Battle::SetTerrainId`, and the `M_TERRAIN_PLANE` branch of
`scn_terrain`, a map all of one terrain—, which the converter cannot know
it will be asked for, so the ROM does not carry it. The pest's Wasp,
troop 24, fights so: `SCN_BACKDROP` is the Tavern's number —the one the
`.msu` would be read at— and without MSU-1 the project's
`fallback_backdrop` is drawn, the Ruins, and not black. The Ruins are what
the Swarm's encounter names, so its clean backdrop is the Swarm's, byte
for byte.

`GRID_TOP`, the top of bank $7F's upper half, lives on the map, and a
battle composes its scene over the whole half: since 2026-11-16 the inn's
gold window's two middle rows, `GOLD_BUF`, and the runs of tilemap words
of the events drawn into the background, `POSED_REG`, live there —see
`GRID_TOP` in the runtime's far_ram.s—. Each has to rebuild itself after
a battle: the gold window when the next box opens, the runs emptied by
`posed_sync` on the way back. The Inn has both: the innkeeper's
`ShowInn`, and a cupboard drawn into the background, which A opens.

They were A Blurred Line's `test_grid_top.py` and
`test_battle_scene_drawing.py`, on its map 20's bum and its map 7, with
the test pages `inn-after-battle` and `battle-113-in-7`, until 2026-11-30.
"""

from rm2k_snes_harness import golden

from battle import (Fight, Symbols, backdrop_number, fight, in_the_rom,
                    in_the_wram, until_the_battle)
from play import boot, go_to, step

INN = 52
LANDING = (10, 10)
SWARM = 24
# The cupboard's switch: A on it opens it, and the other pose is drawn.
CUPBOARD = 1821
INSIST = 6
# The scene's buffers, as `test_battle_scene.py` reads them.
SCENE_BYTES = 0x8000


def at_the_inn(core):
    sess = boot(core)
    go_to(sess, "Inn")
    sess.until("control in the inn", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (INN, LANDING)
    return sess


def press_until(sess, condition, what):
    for _ in range(INSIST):
        sess.press("a")
        if condition():
            return
    raise AssertionError("A did not %s" % what)


def open_the_cupboard(sess):
    """From the landing to below the cupboard, and A on it; back to the
    landing."""
    step(sess, "left", 3)
    step(sess, "up", 3)
    sess.advance("up")
    sess.advance()
    press_until(sess, lambda: sess.switch(CUPBOARD), "open the cupboard")
    sess.until_control()
    step(sess, "down", 3)
    step(sess, "right", 3)
    assert sess.cell() == LANDING


def the_pest(sess):
    """From the landing, A on the pest on the right, and its box, until the
    battle opens."""
    sess.advance("right")
    sess.advance()
    press_until(sess, lambda: sess.running_a_page() or sess.byte("menu_open"),
                "start the pest's page")
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    sess.console.run(30)
    return f


def fought(sess):
    """The pest's battle, attacking until the Wasp falls, and the map back
    with its clock ticking."""
    f = the_pest(sess)
    f.play_out()
    f.close()
    assert sess.map_() == INN
    sess.until_control()
    return sess


# --- the backdrop the ROM does not carry -------------------------------------

def buffer(sess, name):
    return bytes(sess.console.ram(sess.symbol(name) & 0x1FFFF, SCENE_BYTES))


def test_the_inn_is_of_one_terrain_with_a_backdrop_of_its_own():
    """What the case assumes of the game: the Inn's every cell of one
    terrain, whose backdrop is not the replacement and is named by no
    command nor node, so only the terrain asks for it."""
    import json
    import os
    from rm2k_snes_harness import cartridge
    dump = cartridge().dump
    with open(os.path.join(dump, "maps", "Map%04d.json" % INN)) as file:
        chipset_id = json.load(file)["chipset_id"]
    with open(os.path.join(dump, "maps", "Map%04d.tiles" % INN)) as file:
        lower = {int(n) for line in file.read().split("# upper")[0]
                 .splitlines() if line.strip() and not line.startswith("#")
                 for n in line.split()}
    with open(os.path.join(dump, "db", "chipsets.json")) as file:
        chipset = next(c for c in json.load(file) if c["id"] == chipset_id)
    with open(os.path.join(dump, "db", "terrains.json")) as file:
        terrains = {t["id"]: t.get("background_name", "")
                    for t in json.load(file)}
    from rm2k_snes_harness import rm2k
    from types import SimpleNamespace
    of = {rm2k.terrain_of(SimpleNamespace(terrain=chipset["terrain_data"]),
                          tile) for tile in lower}
    assert len(of) == 1, "the Inn has the terrains %s" % sorted(of)
    assert terrains[of.pop()] == "Tavern"


def test_the_pest_fights_on_the_terrains_backdrop_and_the_ruins_are_drawn(core):
    sess = at_the_inn(core)
    the_pest(sess)
    assert sess.byte("SCN_BACKDROP") == backdrop_number("Tavern"), (
        "the place battle in the Inn chose backdrop %d, and its terrain's is "
        "the Tavern, number %d"
        % (sess.byte("SCN_BACKDROP"), backdrop_number("Tavern")))
    clean = buffer(sess, "SCN_CLEAN")
    assert any(clean), "without MSU-1 the Inn's battle came out black"
    golden("battle-inn-pest", sess.image(), core)
    swarm = boot(core)
    fight(swarm, SWARM)
    Fight(swarm).wait("COMMAND")
    swarm.console.run(30)
    assert swarm.byte("SCN_BACKDROP") == backdrop_number("Ruins")
    assert clean == buffer(swarm, "SCN_CLEAN"), (
        "the Inn's battle drew something other than the Ruins, the project's "
        "fallback_backdrop")


# --- GRID_TOP after a battle -------------------------------------------------

def posed_record(sess):
    """The loaded map's record in `posed_table`, read from the cartridge,
    as [(grid address, none block, [block per key])]. See `posed.rs` in
    rm2k-snes-mapdata."""
    s = Symbols(sess)
    with open(sess.cartridge.rom, "rb") as f:
        rom = f.read()
    k = in_the_rom(s["posed_table"])
    index = sess.word("map_current")
    while True:
        number = rom[k] | (rom[k + 1] << 8)
        assert number != 0xFFFF, (
            "map %d has no events drawn into its background" % sess.map_())
        if number == index:
            break
        k += 5
    record = rom[k + 2] | (rom[k + 3] << 8) | (rom[k + 4] << 16)
    r = in_the_rom(record)
    out = []
    for n in range(rom[r]):
        e = r + 1 + n * s["POSED_STRIDE"]
        grid = rom[e] | (rom[e + 1] << 8) | (rom[e + 2] << 16)
        none = rom[e + 7] | (rom[e + 8] << 8)
        start = rom[e + 9] | (rom[e + 10] << 8)
        blocks = [rom[r + start + 2 * j] | (rom[r + start + 2 * j + 1] << 8)
                  for j in range(12 * 8)]
        out.append((grid, none, blocks))
    return out


def cells_wrong(sess):
    """The events drawn into the background whose grid cell does not hold
    the block of what they show now —`POSED_LAST`—, as text."""
    events = posed_record(sess)
    s = Symbols(sess)
    keys = sess.console.ram(in_the_wram(s["POSED_LAST"]), len(events))
    narrow = sess.word("cell_bytes") == 1
    wrong = []
    for n, ((grid, none, blocks), key) in enumerate(zip(events, keys)):
        expected = none if key == 0xFF else blocks[key]
        b = sess.console.ram(in_the_wram(grid), 2)
        seen = b[0] if narrow else b[0] | (b[1] << 8)
        if narrow:
            expected &= 0xFF
        if seen != expected:
            wrong.append("event %d (key %d): the cell holds %d and not %d"
                         % (n, key, seen, expected))
    return wrong


def runs(sess):
    """How many runs each region of `POSED_REG` has waiting."""
    s = Symbols(sess)
    at = in_the_wram(s["POSED_REG"])
    b = sess.console.ram(at, 2)
    c = sess.console.ram(at + (s["POSED_T"] - s["POSED_REG"]) // 2, 2)
    return (b[0] | (b[1] << 8), c[0] | (c[1] << 8))


def test_after_a_battle_the_cupboard_is_drawn_and_its_runs_empty(core):
    """The cupboard opened, so that its cell holds a block the ROM wrote
    and not the map's own; then the pest's battle, and on the way back its
    cell holds the open cupboard and no run waits."""
    sess = at_the_inn(core)
    assert len(posed_record(sess)) == 1
    keys_before = sess.console.ram(
        in_the_wram(Symbols(sess)["POSED_LAST"]), 1)[0]
    open_the_cupboard(sess)
    opened = sess.console.ram(in_the_wram(Symbols(sess)["POSED_LAST"]), 1)[0]
    assert opened != keys_before, "the open cupboard shows the same pose"
    assert not cells_wrong(sess), "before the battle: %s" % cells_wrong(sess)
    fought(sess)
    assert sess.console.ram(
        in_the_wram(Symbols(sess)["POSED_LAST"]), 1)[0] == opened
    wrong = cells_wrong(sess)
    assert not wrong, "after the battle: %s" % "; ".join(wrong)
    assert runs(sess) == (0, 0), (
        "after the battle the runs of the events drawn into the background "
        "hold %s: the battle's scene was left in them" % (runs(sess),))
    sess.run(2)
    golden("inn-after-the-pest", sess.image(), core)


def composed(sess):
    """Until a window is up and composed, and a few ticks more for the
    objects of the frame after. A greeting is composed when its options
    are, under it: `pick_active` is `PICK_ASKING` until then."""
    asking = sess.symbol("PICK_ASKING")
    for _ in range(300):
        if (sess.byte("msg_open") and not sess.byte("MSG_TYPE")
                and sess.byte("pick_active") != asking):
            sess.run(4)
            return sess
        sess.run(1)
    raise AssertionError("the window did not open")


def the_greeting(sess):
    """Up to the innkeeper, and A: their own box, and then the inn's
    greeting with its choice and the gold window."""
    step(sess, "up", 3)
    sess.advance("up")
    sess.advance()
    press_until(sess, sess.running_a_page, "start the innkeeper's page")
    composed(sess)
    sess.press("a")
    sess.run(1)
    return composed(sess)


def test_the_greeting_with_the_gold_window(core):
    """`CommandShowInn`: the greeting with its choice under it, and RM2k's
    `Window_Gold` at the top right with the party's 0; "Stay" greyed,
    since 0 does not pay for 5."""
    sess = at_the_inn(core)
    the_greeting(sess)
    assert sess.byte("pick_active") == sess.symbol("PICK_CHOICE")
    golden("inn-greeting", sess.image(), core)


def test_after_a_battle_the_gold_window_is_whole(core):
    """The same greeting after the pest's battle, whose Wasp left 2 G: the
    gold window's rows are composed again, not the battle's scene."""
    sess = fought(at_the_inn(core))
    the_greeting(sess)
    golden("inn-greeting-after-the-pest", sess.image(), core)
