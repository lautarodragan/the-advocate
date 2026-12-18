"""A `ChangePBG` after a `Teleport` to another map changes the panorama of the
map the page jumped to: the belvedere, map 240, and the mural, map 230.

In RM2k a page that jumps goes on on the other side, so the picture is the
destination's: Ib's doors say which of its pictures a room has by now, and
The Frozen World's encounters name the fight's backdrop. Until 2026-12-18
the console kept the picture there was: the destination did not carry the
other one, and the compiler had no list to number it in. Now the converter
gives each map the pictures the pages that jump to it name —`landed.rs` in
rm2k-snes-convert—. See
`tasks/a-changepbg-after-a-teleport-keeps-the-picture.md` in the tasks
repository.

No page of the belvedere's names another picture: what it carries is all the
tester's. The cases:

* **landed-door**, as Ib's doors: the screen erased, the jump, the picture,
  the screen shown. The player never sees the other one;
* **landed-lit**, with nothing erased: the picture right after the jump, and
  the map's own back ten tenths later, with the screen on;
* **landed-overruled**, the same on a map whose own parallel page asks for
  its own picture every tick, as The Frozen World's battle does: the one
  asked for after the jump is gone a tick later, and it is not uploaded for
  that tick, which would take the sky off and hold the game twice
  —`pano_ask` in `pano.s`—;
* **landed-mural**, the first one to a map that goes painted, whose swap is
  another —`paint_swap`—.

And a map entered again comes back with its own.

Seen red with the tools of before: the pictures stay the map's own; and the
overruled one with `pano_ask` uploading at once: the dawn comes and goes.
"""

from rm2k_snes_harness import golden

from play import playing

BELVEDERE, MURAL = 240, 230
ARRIVED, BACK = 2240, 2241
OWN, LANDED = 0, 1


def landed(core, case, at):
    sess = playing(core, case)
    seen = []

    def there():
        if sess.map_() == at and sess.byte("brightness"):
            seen.append(sess.byte("PANO_IMG"))
        return sess.switch(ARRIVED) and not sess.byte("fade")

    sess.until("on map %d with its switch" % at, there, 600)
    return sess, seen


def settled(sess):
    for _ in range(8):
        sess.advance()
    return sess


def test_behind_the_black_it_arrives_changed(core):
    sess, seen = landed(core, "landed-door", BELVEDERE)
    assert seen and set(seen) == {LANDED}, (
        "the pictures seen on the way in, by record: %s" % seen)
    golden("belvedere-dawn", settled(sess).image(), core)
    # Out and in again by a jump that names nothing.
    sess.go_to_map(10, 9, 12)
    sess.go_to_map(BELVEDERE, 9, 12)
    assert sess.byte("PANO_IMG") == OWN, "the map kept the picture of the last visit"


def test_with_the_screen_on_and_back(core):
    sess, _ = landed(core, "landed-lit", BELVEDERE)
    sess.until("the dawn", lambda: sess.byte("PANO_IMG") == LANDED, 60)
    golden("belvedere-dawn", settled(sess).image(), core)
    sess.until("the page past it", lambda: sess.switch(BACK), 200)
    # It waits for the next tick's pages too: see `pano_ask`.
    sess.until("the map's own back", lambda: sess.byte("PANO_IMG") == OWN, 2)
    golden("belvedere-stars", settled(sess).image(), core)


def test_a_page_of_the_map_s_own_overrules_it(core):
    sess, _ = landed(core, "landed-overruled", BELVEDERE)
    for _ in range(20):
        assert sess.byte("PANO_IMG") == OWN, "the dawn went up to be taken down"
        sess.advance()
    golden("belvedere-stars", sess.image(), core)


def test_a_painted_map_arrives_with_the_other_painting(core):
    sess, seen = landed(core, "landed-mural", MURAL)
    assert seen and set(seen) == {LANDED}, (
        "the paintings seen on the way in, by record: %s" % seen)
    golden("mural-landed", settled(sess).image(), core)
