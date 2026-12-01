"""What a map allows: the save, escape and teleport of the map tree, each
"the parent's", "allow" or "forbid".

RM2k resolves the parents when a map is entered and **writes the result
over the same permissions** `ChangeSaveAccess` and `ChangeEscapeAccess`
set —easyrpg's `Game_Map::Setup`—: a page's `ChangeSaveAccess` lasts until
the next map, and a map that allows gives back what a page forbade. It is
not done on a jump to the same map, which is not set up again, nor on
loading a save, which carries its own. In the ROM, `map_access_enter`, in
`runtime/enter_map.s`, with the parents already resolved by the converter
into `map_access`, one byte per map.

The escape is the **Escape skill's**, the one that takes the party to the
escape point; the battle's Escape command does not look at it in RM2k
—`Scene_Battle` only asks `EnemyEncounter`'s option—.

The stage is the vault, map 25, under the workshop in the map tree: the
workshop allows saving and escaping, and the vault forbids both. The
cases, from the tester's "Maps":

* `vault`: to the vault;
* `vault-allowed-saved`: to the vault, and a page allows both again;
* `forbidden-and-teleported`: on the workshop a page forbids both, and
  teleports to the garden, map 2, which takes the root's, allowed;
* `forbidden-and-teleported-same`: the same, with the teleport to the
  workshop itself.

And a parallel common event that allows saving, 34, `Allowing`, on switch
1958, which the guide's "Vault, saving allowed" turns on before the
teleport: the vault forbids saving on entering, and the common event,
which is pure —it runs only when what it reads or writes changes, see
`test_parallel_commons.py`—, is owed a run there and allows it again on
the next frame, as RM2k's every frame does.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where it
ran on its maps 5, 6 and 105; the common event was its 8, `EnableSaving`,
on its Surl map 213, which no playthrough reaches.
"""

import json
import os

import pytest

from rm2k_snes_harness import cartridge, core_name

from battle import in_the_rom
from play import (boot, forget_saves, go_to, load, playing,
                  save_through_the_menu)

SAVE, MENU, ESCAPE, TELEPORT = 0x01, 0x02, 0x04, 0x08
WORKSHOP, VAULT, GARDEN = 24, 25, 2
FORBID = 2


def access(sess):
    return sess.byte("FAR_ACCESS")


def done(core, case):
    sess = playing(core, case)
    sess.until("the page over", lambda: sess.switch(1401), 600)
    return sess


def _resolved(nodes, map_id, field):
    """The tree's value for `field` on `map_id`, the parents climbed: 2 is
    "forbid"; reaching the root, or a value that is not "the parent's", is
    not."""
    seen = set()
    while map_id and map_id not in seen:
        seen.add(map_id)
        node = nodes.get(map_id)
        if node is None:
            return False
        value = node.get(field, 0)
        if value not in (0, "parent"):
            return value in (FORBID, "forbid")
        map_id = node.get("parent_map", 0)
    return False


def test_the_table_says_what_the_tree_says():
    """Per map of the cartridge, the bits it forbids, against the dump's
    `maps.json` climbed here; and the vault is among them."""
    cart = cartridge()
    with open(os.path.join(cart.dump, "maps.json")) as file:
        nodes = {n["id"]: n for n in json.load(file)["maps"] if "id" in n}
    with open(cart.rom, "rb") as file:
        rom = file.read()
    start = in_the_rom(cart.symbols["map_access"])
    want = {m: ((SAVE if _resolved(nodes, m, "save") else 0)
                | (ESCAPE if _resolved(nodes, m, "escape") else 0)
                | (TELEPORT if _resolved(nodes, m, "teleport") else 0))
            for m in cart.maps}
    assert want[VAULT] == SAVE | ESCAPE, "the test no longer looks at the vault"
    assert want[WORKSHOP] == 0
    wrong = [(m, rom[start + k], want[m]) for k, m in enumerate(cart.maps)
             if rom[start + k] != want[m]]
    assert not wrong, "map, carried, expected: %s" % wrong


def test_a_map_that_forbids_forbids_on_entering(core):
    sess = done(core, "vault")
    assert sess.map_() == VAULT
    assert access(sess) & ESCAPE, "the vault did not forbid escaping"
    assert access(sess) & SAVE, "the vault did not forbid saving"
    assert not access(sess) & MENU, "it took the menu permission down"


def test_entering_a_map_that_allows_gives_back_what_a_page_forbade(core):
    sess = done(core, "forbidden-and-teleported")
    assert sess.map_() == GARDEN
    assert not access(sess) & (ESCAPE | SAVE), \
        "the page's permissions crossed the map"


def test_a_jump_to_the_same_map_keeps_what_a_page_set(core):
    sess = done(core, "forbidden-and-teleported-same")
    assert sess.map_() == WORKSHOP
    assert access(sess) & ESCAPE and access(sess) & SAVE, \
        "a jump to the same map set it up again"


def test_loading_a_save_keeps_its_permissions(core):
    """On the vault, which forbids both, a page allows them and the game is
    saved: loading it comes back with both allowed, as `SetupFromSave`
    does, and not with the map's."""
    if core_name(core) == "bsnes":
        # As in `test_speed.py`: bsnes keeps the SRAM between consoles.
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = done(core, "vault-allowed-saved")
    try:
        assert not access(sess) & (ESCAPE | SAVE)
        sess.until_control()
        save_through_the_menu(sess)
        load(sess)
        assert sess.map_() == VAULT
        assert not access(sess) & (ESCAPE | SAVE), \
            "loading the save set the map up again"
    finally:
        forget_saves(sess)


def test_entering_a_map_that_forbids_wakes_the_common_that_allows(core):
    """The vault forbids saving, and with 1958 on `Allowing` gives it back
    on the first frames there: entering the map owes the pure ones a run."""
    sess = boot(core)
    go_to(sess, "Vault, saving allowed")
    sess.until("on the vault", lambda: sess.map_() == VAULT
               and sess.has_control(), 600)
    assert sess.switch(1958)
    sess.run(3)
    assert access(sess) & ESCAPE, "the vault did not forbid escaping"
    assert not access(sess) & SAVE, "common event 34 did not allow saving"
