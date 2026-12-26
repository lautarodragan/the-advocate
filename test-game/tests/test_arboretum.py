"""Still events side by side share an object, and so a slot of the cache.

The arboretum, map 940, has six trees, each of eight events: a CharSet cut in
pieces of sixteen pixels, one per cell, as Unterwegs in Düsterburg builds
its towns' trees. Each piece is a still pose of its own, and with the door
they are forty-nine, more than the sprite bank has room for: with an object
each, the ones furthest from the hero waited for a slot —that game's map 310
lost a house's door that way, there only once he came near—.

A piece is half as wide as an object, so two that stand side by side go in one:
see `joined.rs` in Wally. What is seen has to be what each event draws where it
stands, so it is looked at against the sheet and not only against a golden:
every pixel of every piece, on both cores.

Seen red with the tools before the change: some pieces of the trees not
drawn.
"""

import json
import os
import re

from PIL import Image
from rm2k_snes_harness import cartridge, golden

from arrival import at, guided

HERE = os.path.dirname(os.path.abspath(__file__))
GAME = os.path.dirname(HERE)
ARBORETUM = 940
SETTLED = 60
FACINGS = ("up", "right", "down", "left")
COLUMNS = ("left", "middle", "right")


def events():
    with open(os.path.join(GAME, "src", "maps", "Map%04d.json" % ARBORETUM)) as file:
        return json.load(file)["events"]


def drawn(event):
    """{(x, y): colour} of what the event draws, in map pixels: its pose,
    24x32, standing on its cell."""
    page = event["pages"][0]
    sheet = Image.open(os.path.join(GAME, "CharSet", page["character_name"] + ".png"))
    colours = sheet.convert("RGB")
    index = page["character_index"]
    left = index % 4 * 72 + COLUMNS.index(page["character_pattern"]) * 24
    top = index // 4 * 128 + FACINGS.index(page["character_direction"]) * 32
    return {(event["x"] * 16 - 4 + x, event["y"] * 16 - 16 + y):
            colours.getpixel((left + x, top + y))
            for x in range(24) for y in range(32)
            if sheet.getpixel((left + x, top + y)) != 0}


def missing(sess):
    """The pieces some pixel of which is not on the screen, by name. Not the
    door, which has more colours than a palette."""
    left, top = sess.word("screen_x"), sess.word("camera_y")
    screen = sess.image().convert("RGB")
    out = []
    for event in events():
        if event["pages"][0]["character_name"] != "Arboretum":
            continue
        for (x, y), colour in drawn(event).items():
            x, y = x - left, y - top
            if not (0 <= x < 256 and 0 <= y < 224):
                continue
            # At the console's fifteen bits.
            if any(a >> 3 != b >> 3 for a, b in zip(screen.getpixel((x, y)), colour)):
                out.append(event["name"])
                break
    return out


def test_every_piece_of_every_tree_is_where_its_event_stands(core):
    sess = guided(core, "Arboretum", ARBORETUM)
    at(sess, SETTLED)
    assert not missing(sess), missing(sess)
    golden("arboretum", sess.image().convert("RGB"), core)


def test_a_piece_with_no_row_of_its_own_still_blocks(core):
    """The hero, from the top of the arboretum, walks down onto the first
    tree's trunk: the lower pieces are on his layer and stop him, the ones
    drawn by the event beside them too."""
    sess = guided(core, "Arboretum", ARBORETUM)
    at(sess, SETTLED)
    for column in (10, 9):
        while sess.cell()[0] > column:
            sess.advance("left")
        for _ in range(120):
            sess.advance("down")
        assert sess.cell() == (column, 6), "column %d" % column
        for _ in range(40):
            sess.advance("up")


def test_nobody_waits_for_a_slot():
    release = cartridge("release")
    with open(os.path.join(release.directory, "converter.log")) as file:
        said = file.read()
    objects = re.search(r"map %d: (\d+) still events side by side go in (\d+) objects"
                        % ARBORETUM, said)
    assert objects and [int(n) for n in objects.groups()] == [48, 24], objects
    with open(os.path.join(release.directory, "degradations.json")) as file:
        losses = json.load(file)["losses"]
    mine = [loss for loss in losses if loss.get("map") == ARBORETUM]
    assert not mine, mine
