"""The meadow's hub: that it is what `hub.toml` says, that it offers every
case and every map, and that each map is reached from it and left with the
Way Home.

Every other test of the game reaches what it tests through the hub —see
`play.py`—, so a case that the tester's menus lead to the wrong place is
red there; this is the part no other test walks: the maps nobody tests
yet, and the way back from each.
"""

import json
import os
import tomllib

import pytest

import hub
from play import MEADOW, START, boot, go_home, go_to

GAME = hub.ROOT
# Too big for the console, and left out on purpose.
KALEIDOSCOPE = 561


def test_the_meadow_has_the_hub_that_hub_toml_says():
    with open(hub.MEADOW) as file:
        text = file.read()
    assert hub.written(text) == text, (
        "src/maps/Map0001.json is not what hub.toml and tester/ make: run "
        "`python3 tests/hub.py` in test-game/")


def test_the_tester_offers_every_case_once():
    data = hub.load()
    offered = [n for g in data["tester"]["group"] for n in g["cases"]]
    assert len(offered) == len(set(offered)), "a case is offered twice"
    files = {n[:-len(".json")] for n in os.listdir(hub.TESTER)}
    used = {data["tester"].get("case", {}).get(n, {}).get("file", n) for n in offered}
    assert used == files, (
        "tester/ and the tester's menus disagree: not offered %s, no file %s"
        % (sorted(files - used), sorted(used - files)))
    paths = hub.tester_paths(data)
    assert sorted(paths) == sorted(offered)
    assert len({tuple(p) for p in paths.values()}) == len(paths), (
        "two cases share the same options")


def test_the_harness_cases_are_only_the_boot_and_the_probe():
    """What stays in `cases/` is what the harness still injects —`nothing`,
    the game as it boots, is the tools' own since 2026-12-20—: the probe
    cartridge's `terrace` and `grove`,
    each the guide's teleport to the same cell —keeping the facing the hero
    boots with, where the guide's turns them, which the scenes do not
    look at—, and its `face-sides`, three boxes on the clearing it starts
    on, which no map of the probe cartridge carries; and `storm`, the
    `test-storm` cartridge's teleport to the guide's cell, facing too;
    `carousel`, `easel` and `pier`, the probe cartridge's teleports to the guide's
    cells, and `thicket` and `cellar`, the `test-channel-7` cartridge's; and
    `nobody-dressed`, the tester's `graphic-hero-own` for the cartridge of
    that name, which `release` cannot be: led by Nobody; and `status-one`
    and `status-four`, the parties of the cartridge whose menu has Status and
    Order, which carries neither the meadow nor its tester."""
    cases = sorted(os.listdir(os.path.join(GAME, "cases")))
    assert cases == ["carousel.json", "cellar.json", "easel.json",
                     "face-sides.json",
                     "grove.json",
                     "nobody-dressed.json", "pier.json",
                     "status-four.json", "status-one.json", "storm.json",
                     "terrace.json", "thicket.json"]
    for name, label in [("terrace", "Terrace"), ("grove", "Grove"),
                        ("storm", "Storm"), ("carousel", "Carousel"),
                        ("easel", "Easel"), ("pier", "Pier"),
                        ("thicket", "Thicket"), ("cellar", "Cellar")]:
        with open(os.path.join(GAME, "cases", name + ".json")) as file:
            teleport = json.load(file)["event_commands"]
        to = next(m for m in hub.load()["guide"]["map"] if m["label"] == label)
        assert [c["code"] for c in teleport] == ["Teleport"]
        assert teleport[0]["parameters"][:3] == to["to"][:3]
    with open(os.path.join(GAME, "cases", "nobody-dressed.json")) as file:
        dressed = json.load(file)
    with open(os.path.join(GAME, "tester", "graphic-hero-own.json")) as file:
        assert dressed == json.load(file)


def test_the_guide_goes_to_every_map():
    """Every map `release` carries: those under `[maps] below`, and those
    of `added` —the gate, map 110—. A map past it and not added is on no
    cartridge or on one of its own —the study, map 100, Elsewhere, map
    101, and the labels, map 835, with windows `release` leaves out— and the guide cannot go where
    `release` has no map. Nor to the kaleidoscope, which the converter
    leaves out: see test_map_left_out.py."""
    with open(os.path.join(GAME, "advocate.toml"), "rb") as file:
        rule = tomllib.load(file)["maps"]
    with open(os.path.join(GAME, "src", "maps.json")) as file:
        maps = {m["id"] for m in json.load(file)["maps"]
                if m.get("type") == "map"
                and (m["id"] < rule["below"] or m["id"] in rule["added"])} - {KALEIDOSCOPE}
    reached = {m["to"][0] for m in hub.load()["guide"]["map"]}
    assert reached == maps - {MEADOW}, (
        "the guide does not go to %s" % sorted(maps - {MEADOW} - reached))


# Each of the guide's teleports, and where it lands: the map, or for the
# lookout sent on, the clearing its dispatcher sends the hero to.
LANDINGS = [(m["label"], m["to"]) for m in hub.load()["guide"]["map"]]
# Maps that start a scene of their own on arriving, which takes the player's
# presses: they are walked to and not left.
SCENES = {"Terrace", "Grove", "Drift", "Casement", "Scree", "Canteen",
          "Dojo"}


@pytest.mark.parametrize("label,to", LANDINGS, ids=[l for l, _ in LANDINGS])
def test_each_map_is_reached_and_left(core, label, to):
    sess = boot(core)
    go_to(sess, label)
    if to[0] == 10 and 1430 in hub.load()["guide"]["map"][
            [l for l, _ in LANDINGS].index(label)].get("on", []):
        sess.until("sent on", lambda: sess.map_() == 4, 600)
    else:
        assert sess.map_() == to[0]
        sess.until("arrived", lambda: not sess.byte("fade"), 300)
        assert sess.cell() == (to[1], to[2]), "landed at %s" % (sess.cell(),)
    if label in SCENES:
        return
    sess.until("control", sess.has_control, 600)
    go_home(sess)
    assert sess.cell() == START
