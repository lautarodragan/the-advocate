"""`FlashSprite` on an event, and two flashes that overlap.

On the console a character's flash is its sprite palette tinted, rebuilt a
frame at a time from the cartridge's copy —`paint_flash`—; in RM2k it is
over the sprite's image. They look alike as long as nobody shares the
palette of the one flashing with something that does not flash: the
workshop's Twin does, the Mover's graphic two cells from him, and flashes
with him —the divergence "A flash on someone else's palette", in the
book—. That is what the golden `flash-mover` shows, and it is asserted.

The cases, from the tester's "Commands", go to the workshop, map 24, where
its Director's page does the flashing:

    flash                 the Mover red for four tenths, waited for
    flashes-overlapping   the Still blue for a second and, two tenths
                          later, the Mover red for three seconds

The second is what A Blurred Line's Kersh on the terrace of its map 32
showed: with one flash palette for every slot, the vblank uploaded only
the last one's, and the frame that ended the first never came: it stayed
blue. Seen red there, as `flashes-overlapping`. They came from its suite,
in the ports, on 2026-11-29, where they were `flash`, `flash-shared` and
`flashes-overlapping` on its map 6.
"""

from rm2k_snes_harness import golden

from workshop import MOVER, STILL, TWIN, arrived, event_box, same, until_tick


def test_a_flash_on_an_event_fades_and_leaves_it_as_it_was(core):
    sess = arrived(core, "flash")
    box = event_box(sess, MOVER)
    before = sess.image()
    until_tick(sess, 8)
    assert not same(sess.image(), before, box), "the Mover is not flashing"
    assert not same(sess.image(), before, event_box(sess, TWIN)), (
        "the Twin, who shares the Mover's palette, does not flash with him: "
        "if that is now right, the divergence in the book goes")
    golden("flash-mover", sess.image(), core)
    sess.until("the page over", sess.has_control, 300)
    sess.run(5)
    assert same(sess.image(), before), "after the flash the screen is not as before it"


def test_a_flash_that_ends_while_another_goes_on(core):
    sess = arrived(core, "flashes-overlapping")
    still, mover = event_box(sess, STILL), event_box(sess, MOVER)
    before = sess.image()
    until_tick(sess, 30)
    assert not same(sess.image(), before, still), "the Still is not flashing"
    assert not same(sess.image(), before, mover), "the Mover is not flashing"
    golden("flashes-overlapping", sess.image(), core)
    # The Still's second is over by tick 61; the Mover's three go on.
    until_tick(sess, 75)
    assert not same(sess.image(), before, mover), "the Mover's flash ended early"
    assert same(sess.image(), before, still), (
        "the Still's flash is over and the Still is not drawn as before it")
