"""The tramway, map 59: a ride that shakes the screen, turns the hero
and changes how its panorama scrolls; a translucent ghost; and two
couriers a parallel page keeps walking and two others bring back.

A platform of grass under a strip of the night sky, `Stars`, which
scrolls left on its own —looped on x, at 5— and which the camera moves
past, so the panorama goes in mode 3 and not baked. The guide's
"Tramway" lands the hero two cells below the conductor, facing him.

* **The ride**, the conductor's page, started by talking to him: a
  `ShakeScreen` that is not waited for, a `MoveEvent` on the hero —wait,
  face right, wait, face down, wait, face up—, and four `ChangePBG`s a
  second apart: looped on y and scrolling up at 3, on x and left at 5,
  on y and down at 3, and neither, which stops it. What is asked is that
  `PANO_FLAGS` and `PANO_AUTO` take the four in that order, as
  `Game_Map::Parallax` keeps `scroll_amt`, and what the start of the ride
  looks like —shaking, the hero turned—.
* **The ghost**, a page that is `translucent` and steps on the spot
  —`continuous`—: the console has no blending for an object, so the
  converter bakes the blend into its graphic. Two goldens on its two poses.
* **The couriers**: each one's parallel page is a `MoveEvent` on itself
  that repeats —walk through, step right—, issued again on every loop of
  the page; the dispatchers' parallel pages wait and send them back to the
  west edge with `ChangeEventLocation`, one at three seconds. Watched over
  four seconds; the cells say a courier walks and was sent back.

They came from A Blurred Line's `tests/rpgmaker/test_talk_golden.py`
(`tram-trip`, `fire` and `cars9`) and `test_panorama_golden.py`'s
`test_change_pbg_in_the_hover_tram`, in the ports, on 2026-11-30, where
test pages put the hero on the Hover-Tram's map 13 and the street of its
map 9.
"""

from rm2k_snes_harness import golden

from arrival import at, guided
from play import walk_and_talk

TRAMWAY = 59
CONDUCTOR, GHOST, COURIER_A, COURIER_B = 0, 1, 2, 3

# The panorama's scroll before the ride and after each `ChangePBG`: the
# loops —bit 0 on x, bit 1 on y— and what it moves a frame on each axis,
# in 1/32 of a pixel, signed: speed 5 is a pixel a frame, 3 a quarter.
BEFORE = (1, -32, 0)
RIDE = [(2, 0, -8), (1, -32, 0), (2, 0, 8), (0, 0, 0)]


def how_it_scrolls(sess):
    """`PANO_FLAGS` —the loops— and `PANO_AUTO`, a signed word per axis."""
    raw = bytes(sess.console.ram(sess.symbol("PANO_FLAGS") & 0xFFFF, 5))
    return (raw[0] & 3, int.from_bytes(raw[1:3], "little", signed=True),
            int.from_bytes(raw[3:5], "little", signed=True))


def test_the_ride_changes_how_the_panorama_scrolls(core):
    sess = guided(core, "Tramway", TRAMWAY)
    assert how_it_scrolls(sess) == BEFORE, how_it_scrolls(sess)
    walk_and_talk(sess, "up")
    seen = [how_it_scrolls(sess)]
    for _ in range(400):
        sess.run(1)
        now = how_it_scrolls(sess)
        if now != seen[-1]:
            seen.append(now)
        if sess.box_up():
            break
    assert seen == [BEFORE] + RIDE, (
        "the panorama scrolled %s and the ride asks for %s"
        % (seen, [BEFORE] + RIDE))


def signed(word):
    return word - 0x10000 if word & 0x8000 else word


def test_the_ride_shakes_and_turns_the_hero(core):
    """The screen shakes while the hero turns right, down and up again, and
    the page does not wait for either: the captures are of the first
    second."""
    sess = guided(core, "Tramway", TRAMWAY)
    walk_and_talk(sess, "up")
    sess.tick = 0
    facing, shaken = [sess.byte("hero_dir")], set()
    for tick in range(1, 121):
        at(sess, tick)
        shaken.add(signed(sess.word("shake_pos")))
        if sess.byte("hero_dir") != facing[-1]:
            facing.append(sess.byte("hero_dir"))
        if tick in (10, 30, 60):
            golden("tramway-ride-%d" % tick, sess.image(), core)
    turns = [sess.symbol(d) for d in ("DIR_UP", "DIR_RIGHT", "DIR_DOWN", "DIR_UP")]
    assert facing == turns, (
        "the hero faced %s, and the route turns them %s" % (facing, turns))
    assert len(shaken) > 2 and min(shaken) < 0 < max(shaken), (
        "the screen was at %s: the shake did not go both ways"
        % sorted(shaken))


def test_the_ghost_is_translucent(core):
    sess = guided(core, "Tramway", TRAMWAY)
    for tick in (20, 40):
        at(sess, tick)
        golden("tramway-ghost-%d" % tick, sess.image(), core)


def test_the_couriers_walk_and_are_sent_back(core):
    sess = guided(core, "Tramway", TRAMWAY)
    start = sess.event(COURIER_A)
    for tick in (2, 20, 60, 120):
        at(sess, tick)
        golden("tramway-couriers-%d" % tick, sess.image(), core)
    walked = sess.event(COURIER_A)
    assert walked[1] == start[1] and walked[0] > start[0], (
        "courier A was at %s and two seconds later at %s: its page's route "
        "does not walk it east" % (start, walked))
    at(sess, 240)
    golden("tramway-couriers-240", sess.image(), core)
    back = sess.event(COURIER_A)
    assert back[1] == 12 and back[0] < walked[0], (
        "four seconds in, the dispatcher has sent courier A back to the "
        "west edge of row 12, and it is at %s" % (back,))
