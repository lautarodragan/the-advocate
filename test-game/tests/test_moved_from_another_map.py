"""Who is moved by a page of another map, which jumped here, is drawn.

A foreground page goes on after its `Teleport`, and a `MoveEvent` by id there
is the new map's event. Until 2026-12-19 who walks on a map was asked of that
map's own pages only, so an event that only another map's page moves had the
single pose its page shows: The Longing Ribbon's Matthew, map 46, ran up past
the heroine in pieces, and the door of its map 87 stayed open behind her.

The slip, map 590. Its Ferry, on the hero's right, jumps to the jetty, 591,
where no page sends anybody, and sends four of its people on:

* *Porter* walks right. *Twin*, the same character, stays, and stays whole.
* *Gate*, whose page fixes its graphic, is turned up, and then right. *Post*,
  the same, stays.
* *Stowaway*'s page draws nothing: it is given a graphic, and walks right.
* *Mummer* is given another, and walks right.

Its Barge, on his left, jumps to the quay, 592, whose boxes fit in their cells
and nothing on it names: *Crate* would be painted into the map, as *Trunk* is,
and *Chest* and *Coffer*, which a switch opens, drawn into its cells, as *Box*
is. It walks *Crate* and *Coffer* to the right and turns *Chest* there.

His own graphic crosses too, if the jump comes right behind the route that
gives it: RPG_RT walks the route on the other side, over the leader's. The
Skiff, above him, gives him another character so, and the Raft, below, an
empty one, before the jetty. The route is numbered on the slip and read on
the jetty, whose first graphics are its own people's: until 2026-12-24 he was
Stowaway there, and in A Blurred Line a gang member stood where the hero hides.

On every tick, what is seen of each one has to be a pose of the character it
wears, and the right one. They have more colours in the CharSet than the
fifteen they are drawn with, so it is looked for by how near it is.
"""

import functools

from PIL import Image

from arrival import guided
from play import INSIST
from test_stepping_by_the_page import rows

SLIP, JETTY, QUAY = 590, 591, 592
PORTER, GATE, STOWAWAY, MUMMER, TWIN, POST = range(6)
CRATE, CHEST, COFFER, TRUNK = range(4)
FERRY_LANDED, BARGE_LANDED = 2860, 2861
UP, RIGHT, DOWN, LEFT = range(4)
MIDDLE = 1
COLUMNS = range(3)
# At fifteen bits, the mean difference of a channel: their fifteen colours stay
# under it, and another pose or somebody else's tiles do not.
NEAR = 1.5
# From the fade's end: a graphic given on the first ticks is on by then.
UNDER_WAY = 4


@functools.cache
def charset_pose(character, row, column):
    """The pose's pixels at fifteen bits, `None` for the transparent ones."""
    name, index = character
    image = Image.open("CharSet/%s.png" % name)
    x = index % 4 * 72 + column * 24
    y = index // 4 * 128 + row * 32
    box = (x, y, x + 24, y + 32)
    flat = image.convert("RGB").crop(box).tobytes()
    return [None if not number else tuple(c >> 3 for c in flat[3 * k:3 * k + 3])
            for k, number in enumerate(image.crop(box).tobytes())]


def apart(seen, pose):
    """How far what is seen is from the pose where it draws: the mean of the
    three channels' differences, at fifteen bits."""
    opaque = [(want, seen[3 * k:3 * k + 3]) for k, want in enumerate(pose) if want]
    return sum(abs(c - (s >> 3)) for want, has in opaque
               for c, s in zip(want, has)) / (3 * len(opaque))


def boxes(sess):
    """Where each event that has a row is drawn: the next tick's screen shows
    it there."""
    left, top = sess.word("screen_x") + 4, sess.word("camera_y") + 16
    places = {event: ((row[0] | row[1] << 8) - left, (row[2] | row[3] << 8) - top)
              for event, row in rows(sess).items()}
    return {event: (x, y, x + 24, y + 32) for event, (x, y) in places.items()}


def pose_seen(image, box, character):
    """The row and the column of the character's pose that is in `box`, or
    None if it is none of the twelve."""
    seen = image.crop(box).tobytes()
    far = {(row, column): apart(seen, charset_pose(character, row, column))
           for row in range(4) for column in COLUMNS}
    nearest = min(far, key=far.get)
    return nearest if far[nearest] <= NEAR else None


def taken(core, side, where, done, wears):
    """The trip of who stands at `side`, to its end: the poses seen of each of
    `wears`, by event, from some ticks after the fade's end, when whoever goes
    is on the way and has its graphic, to a tick after its page's."""
    sess = guided(core, "Slip", SLIP, seen=True)
    sess.until_control()
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    sess.until("on the other side", lambda: sess.map_() == where, 600, seen=True)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600, seen=True)
    sess.run(UNDER_WAY)
    poses = {event: [] for event in wears}
    for _ in range(600):
        there, over = boxes(sess), not sess.running_a_page()
        sess.run(1)
        image = sess.image().convert("RGB")
        for event, character in wears.items():
            poses[event].append(event in there
                                and pose_seen(image, there[event], character))
        if over and sess.switch(done):
            return sess, poses
    raise AssertionError("the trip does not end")


WALK = {(RIGHT, column) for column in COLUMNS}


def test_who_another_map_s_page_moves_has_its_poses(core):
    sess, poses = taken(core, "right", JETTY, FERRY_LANDED, {
        PORTER: ("People1", 0), GATE: ("People2", 0), TWIN: ("People1", 0),
        POST: ("People2", 0), STOWAWAY: ("People2", 4), MUMMER: ("People1", 5)})
    assert {event: set(seen) for event, seen in poses.items()} == {
        PORTER: WALK, STOWAWAY: WALK, MUMMER: {(RIGHT, MIDDLE), (RIGHT, 2)},
        GATE: {(UP, MIDDLE), (RIGHT, MIDDLE)},
        TWIN: {(DOWN, MIDDLE)}, POST: {(DOWN, MIDDLE)}}
    assert {seen[-1] for event, seen in poses.items()
            if event not in (TWIN, POST)} == {(RIGHT, MIDDLE)}
    assert [sess.event(k) for k in (PORTER, STOWAWAY, MUMMER)] == [(7, 3), (6, 7), (5, 9)]


def test_who_another_map_s_page_moves_is_not_left_in_the_background(core):
    box = ("Object1", 6)
    sess, poses = taken(core, "left", QUAY, BARGE_LANDED,
                        dict.fromkeys((CRATE, CHEST, COFFER), box))
    # Its three columns are the same drawing.
    turned = {(RIGHT, column) for column in COLUMNS}
    for event, seen in poses.items():
        assert set(seen) <= turned, (event, seen)
    assert [sess.event(k) for k in (CRATE, COFFER)] == [(6, 3), (6, 9)]
    assert TRUNK not in rows(sess), "nobody moves it, and it was not painted"


def rowed(core, down):
    """The jetty with the hero on it, taken there by who is above him or,
    `down` ticks below, by who is there."""
    sess = guided(core, "Slip", SLIP, seen=True)
    sess.until_control()
    sess.run(max(down, 4), holding=("down" if down else "up",))
    sess.run(12)
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page() or sess.map_() == JETTY:
            break
    sess.until("on the jetty", lambda: sess.map_() == JETTY, 600, seen=True)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600, seen=True)
    sess.run(UNDER_WAY)
    left, top = sess.word("screen_x") + 4, sess.word("camera_y") + 16
    x, y = sess.word("hero_x") - left, sess.word("hero_y") - top
    sess.run(1)
    image = sess.image().convert("RGB")
    box = (x, y, x + 24, y + 32)
    # The floor, two cells to his right.
    floor = image.crop((x + 32, y, x + 56, y + 32)).tobytes()
    return image, box, image.crop(box).tobytes() == floor


def test_the_hero_s_graphic_given_right_before_the_jump_crosses(core):
    image, box, bare = rowed(core, 0)
    assert not bare
    seen = pose_seen(image, box, ("People2", 5))
    assert seen, "he is not the character the route gives him"
    assert seen[1] == MIDDLE


def test_the_hero_hidden_right_before_the_jump_is_not_drawn(core):
    _, _, bare = rowed(core, 8)
    assert bare, "somebody stands where the hero is hidden"
