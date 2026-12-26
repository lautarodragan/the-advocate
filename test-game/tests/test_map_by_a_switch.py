"""A map the cartridge carries once for each side of a switch.

The storehouse, map 930, has 162 chests, red, and brown with switch 3210 on,
which is winter's; its keeper says which it is; and a page that runs as the map
loads puts up the Winter ChipSet with the switch on. The console's RAM holds
120 events, and a chest with two pages is not a drawing alone, so none would be
painted into the map and most would be left out. The project's
`[[maps.by_switch]]` makes it two maps, and on each every chest is one drawing:
see `by_switch.rs` in rm2k-snes-convert. A `Teleport` to it, the guide's here,
goes to the one its switch says.
"""

import json
import os
import re

from rm2k_snes_harness import cartridge, golden

from arrival import at, guided
from play import step

STOREHOUSE = 930
SETTLED = 10


def the_first_side(sess):
    """Whether the storehouse the hero is on is the first the cartridge
    carries, the one with the switch off: to the game both are map 930."""
    assert sess.map_() == STOREHOUSE
    return sess.word("map_current") == sess.cartridge.maps.index(STOREHOUSE)


def test_with_the_switch_off_it_is_the_summer_s(core):
    sess = guided(core, "Storehouse", STOREHOUSE)
    assert the_first_side(sess)
    at(sess, SETTLED)
    golden("storehouse", sess.image().convert("RGB"), core)


def test_with_the_switch_on_it_is_the_winter_s(core):
    sess = guided(core, "By winter", STOREHOUSE)
    assert not the_first_side(sess)
    at(sess, SETTLED)
    golden("storehouse-winter", sess.image().convert("RGB"), core)


def test_a_painted_chest_stops_the_hero_on_both(core):
    for label in ("Storehouse", "By winter"):
        sess = guided(core, label, STOREHOUSE)
        at(sess, SETTLED)
        before = sess.cell()
        for _ in range(2 * SETTLED):
            sess.advance("down")
        assert sess.cell() == before, label
        step(sess, "up")


def test_the_cartridge_has_the_two_and_leaves_no_chest_out():
    release = cartridge("release")
    with open(os.path.join(release.directory, "converter.log")) as file:
        said = file.read()
    twice = re.search(r"map %d goes twice: .* as map (\d+) with it on" % STOREHOUSE, said)
    assert twice, "the converter does not say it goes twice"
    with open(os.path.join(release.directory, "degradations.json")) as file:
        losses = json.load(file)["losses"]
    both = (STOREHOUSE, int(twice[1]))
    mine = [loss for loss in losses if loss.get("map") in both]
    assert not mine, mine
