"""`PlayerVisibility`: the hero hides and comes back.

Three identical cases —the yard, the hero at (50, 50), the same wait— that only
differ in the command: none, hide them, and hide them and show them. The
screen is looked at: hidden changes the hero's area and nothing else, and shown
again is the screen of the one that was never touched. That the ROM keeps
carrying it in RAM —`hero_hidden`— is looked at separately, because it is what
travels in the saved game.

Each case is looked at **before** starting the next one: the sessions share
the emulator, and an old one no longer sees its state.

They came from A Blurred Line's suite on 2026-11-29, where they ran on
its maps from test pages; here they are cases of the yard: see
`arrival.py`.
"""

from arrival import arrived


from PIL import ImageChops

# Set last by each case: a variable, since the ROM's switch table holds
# 2048 and the yard's numbers start past it.
FINAL = 2403
FRAMES = 400
# Around the hero, who is drawn in the middle of the 256x224 screen.
AREA = (96, 64, 160, 160)


def screen(core, case):
    """(the image, the `hero_hidden` byte) of the case, already finished."""
    sess = arrived(core, case)
    for _ in range(FRAMES):
        sess.run(1)
        if sess.variable(FINAL):
            break
    else:
        raise AssertionError("%s did not reach the end" % case)
    sess.run(30)      # let the hero finish coming in
    return sess.image().convert("RGB"), sess.byte("hero_hidden")


def test_hidden_changes_the_hero_and_nobody_else(core):
    shown, hidden_when_shown = screen(core, "hero-visible")
    hidden, hidden_when_hidden = screen(core, "hero-hidden")
    box = ImageChops.difference(shown, hidden).getbbox()
    assert box is not None, "hiding the hero did not change the screen"
    assert (box[0] >= AREA[0] and box[1] >= AREA[1]
            and box[2] <= AREA[2] and box[3] <= AREA[3]), \
        "something other than the hero's area changed: %s" % (box,)
    assert hidden_when_hidden == 1
    assert hidden_when_shown == 0


def test_showing_it_again_leaves_the_previous_screen(core):
    shown, _ = screen(core, "hero-visible")
    again, hidden = screen(core, "hero-reappears")
    assert ImageChops.difference(shown, again).getbbox() is None, \
        "after hiding and showing them the screen is not the same"
    assert hidden == 0
