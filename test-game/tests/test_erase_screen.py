"""`EraseScreen` and `ShowScreen`: the screen to black, staying there while the
page goes on, and back.

A Blurred Line does not use them; they are asked for by Desert Nightmare
—with the fade, in 189 maps—, El Dorado —with the teleport one— and Vampires
Dawn, also with the mosaic. The cases, from the tester's "Commands", land on
the workshop, map 24, wait half a second and then:

* `screen-erase-and-show`: erase with the fade (0), wait a second and show
  with the fade. That the screen stays black **with the fade already
  finished** and the page running is what tells it apart from a jump: a fade
  that kept going up on its own, or a stuck page, would show.
* `screen-erased-and-jump`: erase with the teleport one (-1), jump to the
  garden, map 2, with the screen erased and show. The jump loads in the
  black and does **not** show it —`Scene_Map::FinishPendingTeleport2`—, and
  goes like the cut: there is nothing to darken.
* `screen-mosaic`: erase and show with the mosaic (17), which goes through
  `fade_mosaic` like the jump's.

What it does not look at: the menu, the shop and the save with the screen
erased —which show it again, `screen_unerase`—, nor the battle —which leaves
it black on returning—.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where the
cases started on its map 2 and jumped to its map 5.
"""

from rm2k_snes_harness import golden

from workshop import arrived

GARDEN = 2


def _ticks(core, name, until):
    """The case running `until` ticks from its arrival on the workshop: for
    each one, the map, whether there is a fade and the brightness. Returns
    the list and the session, stopped at the last one."""
    sess = arrived(core, name)
    seen = []
    for _ in range(until):
        seen.append((sess.map_(), sess.byte("fade"), sess.byte("brightness")))
        sess.advance()
    return seen, sess


def _stretches(seen):
    """The stretches of ticks with a fade, as (first, last) —the last
    included—."""
    stretches, start = [], None
    for tick, (_, fading, _) in enumerate(seen):
        if fading and start is None:
            start = tick
        if not fading and start is not None:
            stretches.append((start, tick - 1))
            start = None
    if start is not None:
        stretches.append((start, len(seen) - 1))
    return stretches


def test_erase_leaves_black_and_show_brings_it_back(core):
    """Two fades and not one: the erasing one ends in black, and between the
    two the screen stays at zero **with no fade**, for as long as the page's
    wait lasts —one second, sixty ticks—; the showing one ends with full
    brightness."""
    seen, _ = _ticks(core, "screen-erase-and-show", 160)
    stretches = _stretches(seen)
    assert len(stretches) == 2, (
        "erasing and showing should be two fades, and there were %s"
        % stretches)
    (e0, e1), (s0, s1) = stretches
    assert seen[e1 + 1][2] == 0, "the erasing fade has to end in black"
    black = seen[e1 + 1:s0]
    assert all(brightness == 0 for _, _, brightness in black), (
        "between erasing and showing the screen has to stay black: %s"
        % [brightness for _, _, brightness in black])
    assert len(black) >= 55, (
        "the black has to last the page's wait, one second, and it lasted "
        "%d ticks" % len(black))
    assert seen[s1 + 1][2] == 15, \
        "the showing fade has to end with full brightness"
    assert s1 - s0 > 10, (
        "showing with the fade should take the ramp, and it took %d"
        % (s1 - s0))


def test_erased_the_screen_looks_black(core):
    """In the middle of the black: the capture is of a single colour, black,
    even though the map is still loaded underneath."""
    sess = arrived(core, "screen-erase-and-show")
    sess.until("black", lambda: sess.byte("brightness") == 0
               and not sess.byte("fade"), 120)
    sess.run(20)
    colours = set(sess.image().convert("RGB").get_flattened_data())
    assert colours == {(0, 0, 0)}, (
        "with the screen erased something is seen: %d colours" % len(colours))


def test_a_jump_with_the_screen_erased_does_not_show_it(core):
    """The jump to the garden loads without raising the brightness: from the
    moment the map is the garden until the showing starts, everything is
    black, and the jump's fade lasts as long as the cut, two ticks. The
    golden is the garden already shown: the whole new map, without the old
    one."""
    seen, sess = _ticks(core, "screen-erased-and-jump", 160)
    stretches = _stretches(seen)
    assert len(stretches) == 3, (
        "erasing, the jump and showing should be three fades, and there were "
        "%s" % stretches)
    (_, e1), (j0, j1), (s0, s1) = stretches
    assert j1 - j0 <= 1, (
        "with the screen erased the jump goes like the cut, and it lasted %d "
        "ticks" % (j1 - j0 + 1))
    arrives = next(t for t, (map_, _, _) in enumerate(seen) if map_ == GARDEN)
    assert all(brightness == 0 for _, _, brightness in seen[e1 + 1:s0 + 1]), (
        "the jump showed the erased screen: %s"
        % [brightness for _, _, brightness in seen[e1 + 1:s0 + 1]])
    assert j0 < arrives <= j1 + 1 < s0
    assert seen[s1 + 1][2] == 15
    golden("screen-erased-and-jump", sess.image(), core)


def test_erase_and_show_with_the_mosaic(core):
    """In the middle of each ramp, the erasing one and the showing one, the
    mosaic's blocks with the brightness at half, like the jump's in
    `test_transitions.py`. The hero does not pixelate: the PPU's mosaic is
    the backgrounds'."""
    sess = arrived(core, "screen-mosaic")
    sess.until("halfway down", lambda: sess.byte("fade")
               and sess.byte("brightness") <= 8, 120, seen=True)
    golden("screen-mosaic-erasing", sess.image(), core)
    sess.until("black", lambda: not sess.byte("fade"), 120)
    sess.until("halfway up", lambda: sess.byte("fade")
               and sess.byte("brightness") >= 7, 120, seen=True)
    golden("screen-mosaic-showing", sess.image(), core)
