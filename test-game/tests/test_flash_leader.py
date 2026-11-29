"""A flash on the hero gives back the colours of the actor who leads.

The leaders share one sprite palette, and the cartridge's copy of it
carries the colours of the leader the converter put first; the one leading
uploads its own over them, `apply_tint` from `hero_cgram`. A character's
flash rebuilds its palette from the cartridge's copy each frame, and its
last frame, at zero strength, is the palette as it was: for the hero, until
2026-11-29, that was the first leader's colours and not the leader's, and
nothing put them back until the next tint or map. In Zounds' cave, map
114, a battle animation's flash fell on the hero's palette and Unamë kept
another actor's colours until leaving the map —the task
`a-battle-animation-on-the-map-leaves-the-hero-s-palette-wrong`, in
the-advocate-work—. Now `flash_direct` takes the hero's from `hero_cgram`.

Case `flash-leader`, from the tester's "Hero and keys": Alda leads instead
of the Hero, a second goes by, and a white `FlashSprite` on the hero of half
a second, waiting for it. The hero's cell, the 16x32 of their sprite
without the neighbours' columns, has to change during the flash and be
as before it after. Seen red before the fix: after it Alda was drawn in
the Hero's colours.
"""

from play import playing

ALDA = 2


def hero_cell(sess):
    """The hero's 16x32, at their feet's cell and the one above."""
    x = sess.word("hero_x") - sess.word("camera_x")
    y = sess.word("hero_y") - sess.word("camera_y")
    return sess.image().convert("RGB").crop((x, y - 16, x + 16, y + 16))


def test_a_flash_on_the_hero_leaves_the_leader_s_colours(core):
    sess = playing(core, "flash-leader")
    sess.until("Alda leading", lambda: sess.party()[:1] == [ALDA], 300)
    sess.run(20)                # the case's first second: no flash yet
    before = hero_cell(sess).tobytes()
    flashed = False
    for _ in range(600):
        if sess.has_control():
            break
        sess.run(1)
        flashed |= hero_cell(sess).tobytes() != before
    else:
        raise AssertionError("the case did not end")
    assert flashed, "the hero did not flash"
    sess.run(10)
    assert hero_cell(sess).tobytes() == before, (
        "after the flash the hero is not drawn as before it: the flash "
        "gave back another leader's colours")
