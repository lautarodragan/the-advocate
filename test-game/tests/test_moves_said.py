"""Every event page of the game says how it moves.

RM2k's default `move_type` is random —liblcf's `EventPage,move_type` is 1—
and a dump leaves the defaults out, so a page written without the key
wanders, graphic or not, and nothing says so: in the map's file it reads
like a page that stands still. The camp's save point and its barrel walked
off their cells that way, and turned a save test red; the hub's chains did
it under the hero, where nobody saw it. So here the key is always written,
`"random"` too, where an event is meant to wander.

It runs no ROM: it reads `src/maps/`.
"""

import json
import os

import hub

MAPS = os.path.join(hub.ROOT, "src", "maps")


def test_every_page_says_how_it_moves():
    silent = []
    for name in sorted(os.listdir(MAPS)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(MAPS, name)) as file:
            events = json.load(file).get("events", [])
        silent += ["%s, event %d (%s), page %d" % (name, e["id"], e["name"], p["id"])
                   for e in events for p in e["pages"] if "move_type" not in p]
    assert not silent, (
        "%d pages without a \"move_type\" take RM2k's default and wander. "
        "Write \"stationary\", or \"random\" if it is meant —map 1's Guide, "
        "Tester and Shelf are written by tests/hub.py—:\n%s"
        % (len(silent), "\n".join(silent[:20])))
